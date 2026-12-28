use crate::{
    engine::{Cancellation, Engine},
    registry,
    session::{Session, Ticket},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Failure {
    pub code: &'static str,
}
type Result<T> = std::result::Result<T, Failure>;
fn failure(code: &'static str) -> Failure {
    Failure { code }
}
#[derive(Clone, Serialize)]
struct Model {
    id: String,
    name: String,
    status: &'static str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub role: String,
    pub content: String,
}
type Event = Arc<dyn Fn(&str, Value) + Send + Sync>;
struct State {
    session: Session,
    models: HashMap<String, PathBuf>,
    selections: HashMap<String, PathBuf>,
    nonce: u64,
    model: Option<Model>,
    engine: Option<Engine>,
    cancellation: Option<Cancellation>,
    loading: bool,
    metrics: Value,
    context: u32,
    download: Option<Arc<AtomicBool>>,
    download_percent: u64,
    hardware: Value,
}
#[derive(Clone)]
pub struct Backend {
    state: Arc<Mutex<State>>,
    directory: PathBuf,
    helper: PathBuf,
    emit: Event,
}
impl Backend {
    pub fn new(directory: PathBuf, helper: PathBuf, emit: Event) -> Self {
        let mut models = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(id) = path.file_stem().and_then(|s| s.to_str()) {
                    if id.len() == 64
                        && id.bytes().all(|b| b.is_ascii_hexdigit())
                        && path.extension().is_some_and(|s| s == "gguf")
                    {
                        models.insert(id.to_owned(), path.clone());
                    }
                }
            }
        }
        Self {
            state: Arc::new(Mutex::new(State {
                session: Session::default(),
                models,
                selections: HashMap::new(),
                nonce: 0,
                model: None,
                engine: None,
                cancellation: None,
                loading: false,
                metrics: json!({}),
                context: 2048,
                download: None,
                download_percent: 0,
                hardware: json!({"maxContext":2048}),
            })),
            directory,
            helper,
            emit,
        }
    }
    fn check(s: &State, expected: u64) -> Result<()> {
        s.session
            .check(expected)
            .map_err(|_| failure("STALE_SESSION"))
    }
    fn snapshot_locked(s: &State) -> Value {
        json!({"generation":s.session.generation(),"revision":s.session.revision(),
          "model":s.model,"models":s.models.keys().map(|id|json!({"id":id,"name":"Yerel GGUF","status":"registered"})).collect::<Vec<_>>(),
          "catalog":crate::acquisition::catalog(),"hardware":s.hardware,
          "api":{"enabled":false},"download":s.download.as_ref().map(|flag|json!({"status":if flag.load(Ordering::SeqCst){"cancelling"}else{"downloading"},"percent":s.download_percent})),"metrics":s.metrics,"busy":s.session.active().is_some(),
          "requestId":s.session.active().map(|t|&t.request_id)})
    }
    fn publish(&self, s: &State) {
        (self.emit)("client:state", Self::snapshot_locked(s));
    }
    pub fn snapshot(&self) -> Value {
        Self::snapshot_locked(&self.state.lock().unwrap())
    }
    pub fn check_generation(&self, expected: u64) -> Result<()> {
        Self::check(&self.state.lock().unwrap(), expected)
    }
    pub fn estimate(&self, expected: u64, id: &str, context: u32) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        let path = s.models.get(id).ok_or(failure("UNAVAILABLE"))?;
        if !(128..=2048).contains(&context) {
            return Err(failure("OUT_OF_MEMORY"));
        }
        let size = std::fs::metadata(path)
            .map_err(|_| failure("UNAVAILABLE"))?
            .len();
        // Conservative initial estimate, not a measured peak or speed promise.
        let estimate = size
            .saturating_add(context as u64 * 32768)
            .saturating_add(512 * 1024 * 1024);
        s.hardware = json!({"maxContext":2048,"device":format!("{} {}",std::env::consts::OS,std::env::consts::ARCH),"availableMemory":crate::capacity::available_bytes(),"estimatedMemory":estimate,"backend":if s.engine.is_some(){Some("CPU")}else{None}});
        s.session.touch();
        self.publish(&s);
        Ok(())
    }
    pub fn download(&self, expected: u64, id: &str) -> Result<()> {
        let cancel = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if id != crate::acquisition::ID {
                return Err(failure("UNAVAILABLE"));
            }
            if s.download.is_some() {
                return Err(failure("BUSY"));
            }
            let flag = Arc::new(AtomicBool::new(false));
            s.download = Some(flag.clone());
            s.download_percent = 0;
            s.session.touch();
            self.publish(&s);
            flag
        };
        let result = crate::acquisition::download(&self.directory, &cancel, |percent| {
            let mut s = self.state.lock().unwrap();
            if Self::check(&s, expected).is_err() {
                cancel.store(true, Ordering::SeqCst);
                return;
            }
            s.download_percent = percent;
            s.session.touch();
            self.publish(&s);
        });
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        let result = if cancel.load(Ordering::SeqCst) {
            Err("CANCELLED")
        } else {
            result
        };
        let committed = match result {
            Ok(staged) => {
                let id = staged.sha256.clone();
                staged
                    .commit(&self.directory)
                    .map(|path| {
                        s.models.insert(id, path);
                    })
                    .map_err(|_| failure("UNAVAILABLE"))
            }
            Err("CANCELLED") => Ok(()),
            Err(code) => Err(failure(code)),
        };
        s.download = None;
        s.session.touch();
        self.publish(&s);
        committed
    }
    pub fn cancel_download(&self, expected: u64) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if let Some(flag) = s.download.as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
        s.session.touch();
        self.publish(&s);
        Ok(())
    }
    // Only the native picker calls this with a path. WebView receives opaque IDs.
    pub fn select(&self, expected: u64, path: PathBuf) -> Result<Value> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        s.nonce += 1;
        let id = format!("selection-{}-{}", expected, s.nonce);
        s.selections.insert(id.clone(), path);
        Ok(json!({"selectionId":id,"trustedDigest":false}))
    }
    pub fn import(&self, expected: u64, selection: &str, consent: bool) -> Result<()> {
        let source = {
            let s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            s.selections
                .get(selection)
                .cloned()
                .ok_or(failure("UNAVAILABLE"))?
        };
        let staged = registry::stage(&source, &self.directory, None, consent, || {
            self.check_generation(expected).is_err()
        });
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if s.loading || s.session.active().is_some() {
            return Err(failure("BUSY"));
        }
        let staged = staged.map_err(|e| match e {
            registry::ImportError::ConsentRequired => failure("PERMISSION_DENIED"),
            registry::ImportError::InvalidFormat => failure("INVALID_FORMAT"),
            registry::ImportError::HashMismatch => failure("HASH_MISMATCH"),
            _ => failure("UNAVAILABLE"),
        })?;
        let id = staged.sha256.clone();
        let path = staged
            .commit(&self.directory)
            .map_err(|_| failure("UNAVAILABLE"))?;
        s.models.insert(id, path);
        s.selections.remove(selection);
        let ready = s.engine.is_some();
        s.session
            .set_ready(expected, ready)
            .map_err(|_| failure("BUSY"))?;
        self.publish(&s);
        Ok(())
    }
    pub fn load(&self, expected: u64, id: &str, context: u32) -> Result<()> {
        self.estimate(expected, id, context)?;
        let (path, digest) = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if s.loading || s.session.active().is_some() {
                return Err(failure("BUSY"));
            }
            if s.hardware["availableMemory"]
                .as_u64()
                .is_some_and(|n| n < s.hardware["estimatedMemory"].as_u64().unwrap_or(u64::MAX))
            {
                return Err(failure("OUT_OF_MEMORY"));
            }
            let p = s.models.get(id).cloned().ok_or(failure("UNAVAILABLE"))?;
            if !(128..=2048).contains(&context) {
                return Err(failure("OUT_OF_MEMORY"));
            }
            s.session
                .set_ready(expected, false)
                .map_err(|_| failure("BUSY"))?;
            s.engine.take();
            s.loading = true;
            s.model = Some(Model {
                id: id.into(),
                name: "Yerel GGUF".into(),
                status: "loading",
            });
            self.publish(&s);
            (p, id.to_owned())
        };
        let start = Instant::now();
        let result = (|| {
            // Rehash the actual file before engine parsing; registry is not trust.
            let staged = registry::stage(&path, &self.directory, Some(&digest), false, || {
                self.check_generation(expected).is_err()
            })
            .map_err(|_| failure("HASH_MISMATCH"))?;
            let file = staged.open_verified().map_err(|_| failure("UNAVAILABLE"))?;
            Engine::load(&self.helper, file, expected, context).map_err(|_| failure("ENGINE_CRASH"))
        })();
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        s.loading = false;
        match result {
            Ok(engine) => {
                s.engine = Some(engine);
                s.hardware["backend"] = json!("CPU");
                s.context = context;
                s.model.as_mut().unwrap().status = "ready";
                s.metrics = json!({"loadMs":start.elapsed().as_millis()});
                s.session
                    .set_ready(expected, true)
                    .map_err(|_| failure("BUSY"))?;
                self.publish(&s);
                Ok(())
            }
            Err(e) => {
                s.model.as_mut().unwrap().status = "error";
                self.publish(&s);
                Err(e)
            }
        }
    }
    pub fn unload(&self, expected: u64) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if s.loading || s.session.active().is_some() {
            return Err(failure("BUSY"));
        }
        s.engine.take();
        s.model = None;
        s.session
            .set_ready(expected, false)
            .map_err(|_| failure("BUSY"))?;
        self.publish(&s);
        Ok(())
    }
    pub fn remove(&self, expected: u64, id: &str) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if s.model.as_ref().is_some_and(|m| m.id == id) || s.loading || s.session.active().is_some()
        {
            return Err(failure("BUSY"));
        }
        let path = s.models.get(id).ok_or(failure("UNAVAILABLE"))?;
        std::fs::remove_file(path).map_err(|_| failure("UNAVAILABLE"))?;
        s.models.remove(id);
        let ready = s.engine.is_some();
        s.session
            .set_ready(expected, ready)
            .map_err(|_| failure("BUSY"))?;
        self.publish(&s);
        Ok(())
    }
    pub fn chat(
        &self,
        expected: u64,
        request: String,
        id: &str,
        messages: Vec<Message>,
        context: u32,
    ) -> Result<()> {
        self.check_generation(expected)?;
        let mut prompt = String::new();
        if messages.is_empty() || messages.len() > 256 || !(128..=2048).contains(&context) {
            return Err(failure("UNAVAILABLE"));
        }
        for m in messages {
            if !["system", "user", "assistant"].contains(&m.role.as_str())
                || m.content.contains("<|")
            {
                return Err(failure("UNAVAILABLE"));
            }
            prompt.push_str(&format!(
                "<|im_start|>{}\n{}<|im_end|>\n",
                m.role, m.content
            ));
            if prompt.len() > 60000 {
                return Err(failure("UNAVAILABLE"));
            }
        }
        prompt.push_str("<|im_start|>assistant\n");
        let (mut engine, ticket, number) = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if s.session.active().is_some() {
                return Err(failure("BUSY"));
            }
            if s.context != context || s.engine.is_none() {
                return Err(failure("UNAVAILABLE"));
            }
            if s.model.as_ref().is_none_or(|m| m.id != id) {
                return Err(failure("UNAVAILABLE"));
            }
            let ticket = s.session.start(expected, request).map_err(|e| match e {
                crate::session::Error::Busy => failure("BUSY"),
                _ => failure("UNAVAILABLE"),
            })?;
            let engine = s.engine.take().ok_or(failure("UNAVAILABLE"))?;
            s.nonce += 1;
            let number = s.nonce;
            s.cancellation = Some(engine.cancellation());
            self.publish(&s);
            (engine, ticket, number)
        };
        let backend = self.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut first = None;
            let mut count = 0;
            let mut pending = Vec::new();
            let result = (|| {
                engine
                    .generate(number, &prompt)
                    .map_err(|_| failure("ENGINE_CRASH"))?;
                loop {
                    let f = engine
                        .next(Duration::from_secs(30))
                        .map_err(|_| failure("ENGINE_CRASH"))?;
                    if f.request != number {
                        return Err(failure("ENGINE_CRASH"));
                    }
                    match f.op {
                        4 => {
                            if count >= 64 {
                                return Err(failure("ENGINE_CRASH"));
                            }
                            pending.extend(f.payload);
                            let text = match std::str::from_utf8(&pending) {
                                Ok(t) => t.to_owned(),
                                Err(e) if e.error_len().is_none() => String::new(),
                                Err(_) => return Err(failure("ENGINE_CRASH")),
                            };
                            if !text.is_empty() {
                                pending.clear();
                            }
                            let mut s = backend.state.lock().unwrap();
                            s.session
                                .token(&ticket, f.sequence as u64)
                                .map_err(|_| failure("STALE_SESSION"))?;
                            count += 1;
                            if !text.is_empty() {
                                first.get_or_insert_with(|| start.elapsed());
                            }
                            (backend.emit)(
                                "chat:token",
                                json!({"generation":expected,"requestId":ticket.request_id,"sequence":f.sequence,"text":text}),
                            );
                        }
                        5 => {
                            if f.sequence as u64 != count || !pending.is_empty() {
                                return Err(failure("ENGINE_CRASH"));
                            }
                            return Ok(());
                        }
                        6 => return Err(failure("UNAVAILABLE")),
                        _ => return Err(failure("ENGINE_CRASH")),
                    }
                }
            })();
            let mut s = backend.state.lock().unwrap();
            if s.session.active() != Some(&ticket) {
                return;
            }
            let _ = s.session.finish(&ticket);
            s.cancellation = None;
            if result.is_ok() {
                s.engine = Some(engine);
                if let Some(first) = first {
                    s.metrics["firstTokenMs"] = json!(first.as_millis());
                    s.metrics["tokensPerSecond"] = json!(
                        (count.saturating_sub(1) as f64)
                            / (start.elapsed() - first).as_secs_f64().max(0.000001)
                    );
                }
            } else {
                let _ = s.session.set_ready(expected, false);
                if let Some(m) = s.model.as_mut() {
                    m.status = "error";
                }
                if let Err(error) = result {
                    (backend.emit)("client:error", json!(error));
                }
            }
            backend.publish(&s);
            (backend.emit)(
                "chat:done",
                json!({"generation":expected,"requestId":ticket.request_id}),
            );
        });
        Ok(())
    }
    pub fn cancel(&self, expected: u64, request: &str) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        let ticket: Ticket = s
            .session
            .active()
            .filter(|t| t.request_id == request)
            .cloned()
            .ok_or(failure("UNAVAILABLE"))?;
        // Suppress under the same lock used by token delivery, then kill/reap.
        s.session
            .finish(&ticket)
            .map_err(|_| failure("UNAVAILABLE"))?;
        if let Some(cancel) = s.cancellation.take() {
            cancel.cancel();
        }
        let _ = s.session.set_ready(expected, false);
        if let Some(m) = s.model.as_mut() {
            m.status = "error";
        }
        self.publish(&s);
        (self.emit)(
            "chat:done",
            json!({"generation":expected,"requestId":request}),
        );
        Ok(())
    }
    pub fn shutdown(&self) {
        let mut s = self.state.lock().unwrap();
        s.session.reset();
        s.selections.clear();
        s.loading = false;
        if let Some(flag) = s.download.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(cancel) = s.cancellation.take() {
            cancel.cancel();
        }
        s.engine.take();
        s.model = None;
        s.metrics = json!({});
        s.hardware = json!({"maxContext":2048});
        self.publish(&s);
    }
}
