use crate::{
    engine::{Cancellation, Engine, LoadSettings, Sampling, MAX_CONTEXT},
    registry,
    session::Session,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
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
pub type Event = Arc<dyn Fn(&str, Value) + Send + Sync>;
struct State {
    session: Session,
    models: HashMap<String, (PathBuf, u64)>,
    selections: HashMap<String, PathBuf>,
    nonce: u64,
    model: Option<Model>,
    engine: Option<Engine>,
    cancellation: Option<Cancellation>,
    current_number: u64,
    cancelled: bool,
    sharing: bool,
    remote: bool,
    loading: bool,
    metrics: Value,
    context: u32,
    download: Option<Arc<AtomicBool>>,
    download_percent: u64,
    importing: bool,
    hardware: Value,
}
#[derive(Clone)]
pub struct Backend {
    state: Arc<Mutex<State>>,
    directory: PathBuf,
    helper: PathBuf,
    emit: Event,
    idle: Arc<Condvar>,
}
fn model_name(id: &str) -> String {
    crate::catalog::label(id).unwrap_or_else(|| "Local GGUF".into())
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
                        if let Ok(meta) = entry.metadata() {
                            if meta.is_file() {
                                models.insert(id.to_owned(), (path.clone(), meta.len()));
                            }
                        }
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
                current_number: 0,
                cancelled: false,
                sharing: false,
                remote: false,
                loading: false,
                metrics: json!({}),
                context: 2048,
                download: None,
                download_percent: 0,
                importing: false,
                hardware: json!({"maxContext":MAX_CONTEXT}),
            })),
            directory,
            helper,
            emit,
            idle: Arc::new(Condvar::new()),
        }
    }
    fn check(s: &State, expected: u64) -> Result<()> {
        s.session
            .check(expected)
            .map_err(|_| failure("STALE_SESSION"))
    }
    fn snapshot_locked(s: &State) -> Value {
        json!({"generation":s.session.generation(),"revision":s.session.revision(),
          "model":s.model,"models":s.models.iter().map(|(id,(_,bytes))|json!({"id":id,"bytes":bytes,"name":model_name(id),"status":"registered"})).collect::<Vec<_>>(),
          "catalog":crate::acquisition::catalog(),"hardware":s.hardware,
          "api":{"enabled":s.sharing},"source":s.session.active().map(|_|if s.remote {"remote"} else {"local"}),"download":s.download.as_ref().map(|flag|json!({"kind":if s.importing {"import"}else{"download"},"status":if flag.load(Ordering::SeqCst){"cancelling"}else if s.importing {"importing"}else{"downloading"},"percent":s.download_percent})),"metrics":s.metrics,"busy":s.session.active().is_some(),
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
        if s.loading || s.session.active().is_some() {
            return Err(failure("BUSY"));
        }
        Self::estimate_locked(&mut s, id, context)?;
        s.session.touch();
        self.publish(&s);
        Ok(())
    }
    fn estimate_locked(s: &mut State, id: &str, context: u32) -> Result<()> {
        let (path, _) = s.models.get(id).ok_or(failure("UNAVAILABLE"))?;
        if !(128..=MAX_CONTEXT).contains(&context) {
            return Err(failure("OUT_OF_MEMORY"));
        }
        let size = std::fs::metadata(path)
            .map_err(|_| failure("UNAVAILABLE"))?
            .len();
        // Conservative initial estimate, not a measured peak or speed promise.
        let estimate = size
            .saturating_add(context as u64 * 32768)
            .saturating_add(512 * 1024 * 1024);
        s.hardware["availableMemory"] = json!(crate::capacity::available_bytes());
        s.hardware["estimatedMemory"] = json!(estimate);
        Ok(())
    }
    pub fn download(&self, expected: u64, id: &str) -> Result<()> {
        let cancel = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if crate::catalog::find(id).is_none() {
                return Err(failure("UNAVAILABLE"));
            }
            if s.download.is_some() {
                return Err(failure("BUSY"));
            }
            let flag = Arc::new(AtomicBool::new(false));
            s.importing = false;
            s.download = Some(flag.clone());
            s.download_percent = 0;
            s.session.touch();
            self.publish(&s);
            flag
        };
        let result = crate::acquisition::download_by_id(id, &self.directory, &cancel, |percent| {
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
                let bytes = staged.bytes;
                staged
                    .commit(&self.directory)
                    .map(|path| {
                        s.models.insert(id, (path, bytes));
                    })
                    .map_err(|e| failure(e.code()))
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
        s.selections.clear();
        s.selections.insert(id.clone(), path);
        Ok(json!({"selectionId":id,"trustedDigest":false}))
    }
    pub fn import(&self, expected: u64, selection: &str, consent: bool) -> Result<()> {
        let (source, cancel) = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if s.download.is_some() || s.loading || s.session.active().is_some() {
                return Err(failure("BUSY"));
            }
            let source = s
                .selections
                .get(selection)
                .cloned()
                .ok_or(failure("UNAVAILABLE"))?;
            if !consent {
                return Err(failure("PERMISSION_DENIED"));
            }
            let flag = Arc::new(AtomicBool::new(false));
            s.importing = true;
            s.download = Some(flag.clone());
            s.download_percent = 0;
            s.session.touch();
            self.publish(&s);
            (source, flag)
        };
        let staged = registry::stage_with_progress(
            &source,
            &self.directory,
            None,
            consent,
            || cancel.load(Ordering::SeqCst),
            |percent| {
                let mut s = self.state.lock().unwrap();
                if Self::check(&s, expected).is_ok()
                    && !cancel.load(Ordering::SeqCst)
                    && s.download_percent != percent
                {
                    s.download_percent = percent;
                    s.session.touch();
                    self.publish(&s);
                }
            },
        );
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        // Import only changes the registry. It must not change the running model or its ticket.
        let result = if cancel.load(Ordering::SeqCst) {
            Ok(())
        } else {
            staged
                .and_then(|file| {
                    let id = file.sha256.clone();
                    let bytes = file.bytes;
                    let path = file.commit(&self.directory)?;
                    s.models.insert(id, (path, bytes));
                    Ok(())
                })
                .map_err(|e| failure(e.code()))
        };
        s.download = None;
        s.importing = false;
        s.selections.remove(selection);
        s.session.touch();
        self.publish(&s);
        result
    }
    pub fn load(&self, expected: u64, id: &str, context: u32) -> Result<()> {
        self.load_configured(
            expected,
            id,
            LoadSettings {
                context,
                ..Default::default()
            },
        )
    }
    pub fn set_sharing(&self, expected: u64, enabled: bool) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if enabled && s.model.as_ref().is_none_or(|m| m.status != "ready") {
            return Err(failure("UNAVAILABLE"));
        }
        s.sharing = enabled;
        s.session.touch();
        self.publish(&s);
        Ok(())
    }
    pub fn load_configured(&self, expected: u64, id: &str, settings: LoadSettings) -> Result<()> {
        self.check_generation(expected)?;
        settings.validate().map_err(|e| failure(e.code()))?;
        let context = settings.context;
        let (path, digest) = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if s.sharing || s.loading || s.session.active().is_some() {
                return Err(failure("BUSY"));
            }
            Self::estimate_locked(&mut s, id, context)?;
            // Free/inactive memory alone undercounts reclaimable pages on macOS.
            // Reject impossible allocations, leave transient pressure to the OS.
            if crate::capacity::physical_bytes()
                .is_some_and(|n| n < s.hardware["estimatedMemory"].as_u64().unwrap_or(0))
            {
                return Err(failure("OUT_OF_MEMORY"));
            }
            let (p, _) = s.models.get(id).cloned().ok_or(failure("UNAVAILABLE"))?;
            s.session
                .set_ready(expected, false)
                .map_err(|_| failure("BUSY"))?;
            s.engine.take();
            s.loading = true;
            s.metrics = json!({});
            s.hardware = json!({"requested":settings,"maxContext":MAX_CONTEXT,
                "availableMemory":s.hardware["availableMemory"],"estimatedMemory":s.hardware["estimatedMemory"]});
            s.model = Some(Model {
                id: id.into(),
                name: model_name(id),
                status: "loading",
            });
            self.publish(&s);
            (p, id.to_owned())
        };
        let start = Instant::now();
        let result = (|| {
            let file = registry::open_verified(&path, &digest, || {
                self.check_generation(expected).is_err()
            })
            .map_err(|e| {
                failure(match e {
                    registry::ImportError::Cancelled => "STALE_SESSION",
                    _ => e.code(),
                })
            })?;
            Engine::load_with(&self.helper, file, expected, &settings)
                .map_err(|e| failure(e.code()))
        })();
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        s.loading = false;
        match result {
            Ok(engine) => {
                let loaded = json!(&engine.loaded);
                for (key, value) in loaded.as_object().unwrap() {
                    s.hardware[key] = value.clone();
                }
                let peak = engine.peak_memory_bytes;
                s.engine = Some(engine);
                s.context = context;
                s.model.as_mut().unwrap().status = "ready";
                s.metrics = json!({"loadMs":start.elapsed().as_millis(),"peakMemoryBytes":peak});
                s.session
                    .set_ready(expected, true)
                    .map_err(|_| failure("BUSY"))?;
                self.publish(&s);
                Ok(())
            }
            Err(e) => {
                s.model.as_mut().unwrap().status = "error";
                s.session.touch();
                self.publish(&s);
                Err(e)
            }
        }
    }
    pub fn unload(&self, expected: u64) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if s.sharing || s.loading || s.session.active().is_some() {
            return Err(failure("BUSY"));
        }
        s.engine.take();
        s.model = None;
        s.metrics = json!({});
        s.hardware = json!({"maxContext":MAX_CONTEXT});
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
        let (path, _) = s.models.get(id).ok_or(failure("UNAVAILABLE"))?;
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
        self.chat_configured(
            expected,
            request,
            id,
            messages,
            context,
            Sampling::default(),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn chat_configured(
        &self,
        expected: u64,
        request: String,
        id: &str,
        messages: Vec<Message>,
        context: u32,
        sampling: Sampling,
        remote: Option<Event>,
    ) -> Result<()> {
        self.check_generation(expected)?;
        sampling.validate().map_err(|e| failure(e.code()))?;
        let mut prompt = String::new();
        if messages.is_empty() || messages.len() > 256 || !(128..=MAX_CONTEXT).contains(&context) {
            return Err(failure("INVALID_MESSAGES"));
        }
        for m in messages {
            if !["system", "user", "assistant"].contains(&m.role.as_str())
                || m.content.contains("<|")
                || m.content.trim().is_empty()
            {
                return Err(failure("INVALID_MESSAGES"));
            }
            prompt.push_str(&format!(
                "<|im_start|>{}\n{}<|im_end|>\n",
                m.role, m.content
            ));
            if prompt.len() > 59970 {
                return Err(failure("CONTEXT_LIMIT"));
            }
        }
        prompt.push_str("<|im_start|>assistant\n");
        let (mut engine, ticket, number) = {
            let mut s = self.state.lock().unwrap();
            Self::check(&s, expected)?;
            if s.session.active().is_some() {
                return Err(failure("BUSY"));
            }
            if s.context != context
                || s.engine.is_none()
                || s.model.as_ref().is_none_or(|m| m.id != id)
                || (remote.is_some() && !s.sharing)
            {
                return Err(failure("UNAVAILABLE"));
            }
            let ticket = s
                .session
                .start(expected, request)
                .map_err(|_| failure("UNAVAILABLE"))?;
            let engine = s.engine.take().unwrap();
            s.nonce += 1;
            s.current_number = s.nonce;
            s.cancellation = Some(engine.cancellation());
            s.cancelled = false;
            s.remote = remote.is_some();
            self.publish(&s);
            (engine, ticket, s.current_number)
        };
        let backend = self.clone();
        let emit = remote.unwrap_or_else(|| self.emit.clone());
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut first_content = None;
            let mut first_token = None;
            let mut last_token = None;
            let mut count = 0u32;
            let mut prompt_tokens = None;
            let mut pending = Vec::new();
            let result = (|| {
                engine
                    .generate_with(number, &prompt, &sampling)
                    .map_err(|e| failure(e.code()))?;
                loop {
                    let f = engine
                        .next(Duration::from_secs(60))
                        .map_err(|e| failure(e.code()))?;
                    if f.request != number {
                        return Err(failure("ENGINE_CRASH"));
                    }
                    let reason = match f.op {
                        4 if count < sampling.max_tokens && f.sequence == count + 1 => {
                            count += 1;
                            let now = start.elapsed();
                            first_token.get_or_insert(now);
                            last_token = Some(now);
                            pending.extend(f.payload);
                            None
                        }
                        5 if f.sequence == count && f.payload.len() >= 5 => {
                            prompt_tokens =
                                Some(u32::from_le_bytes(f.payload[..4].try_into().unwrap()));
                            pending.extend(&f.payload[5..]);
                            Some(match f.payload[4] {
                                0 => "length",
                                1 => "stop",
                                2 => "cancelled",
                                _ => return Err(failure("ENGINE_CRASH")),
                            })
                        }
                        6 => return Err(failure(f.error().code())),
                        _ => return Err(failure("ENGINE_CRASH")),
                    };
                    // A grammar guarantees valid prefixes, not completion within the budget.
                    // Release only a whole validated object, including for streaming callers.
                    if sampling.json_object {
                        match reason {
                            None => continue,
                            Some("cancelled") => pending.clear(),
                            Some(_) => {
                                if !matches!(
                                    serde_json::from_slice::<Value>(&pending),
                                    Ok(Value::Object(_))
                                ) {
                                    return Err(failure("INCOMPLETE_JSON"));
                                }
                            }
                        }
                    }
                    // Token boundaries are not necessarily UTF-8 boundaries.
                    let size = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(e) if e.error_len().is_none() => e.valid_up_to(),
                        Err(_) => pending.len(),
                    };
                    let text = String::from_utf8_lossy(&pending[..size]).into_owned();
                    pending.drain(..size);
                    let mut s = backend.state.lock().unwrap();
                    if s.session.active() != Some(&ticket) || s.current_number != number {
                        return Err(failure("STALE_SESSION"));
                    }
                    if !s.cancelled && (reason.is_none() || !text.is_empty()) {
                        let sequence = if sampling.json_object {
                            1
                        } else {
                            count + u32::from(reason.is_some())
                        };
                        s.session
                            .token(&ticket, sequence as u64)
                            .map_err(|_| failure("STALE_SESSION"))?;
                        if !text.is_empty() {
                            first_content.get_or_insert_with(|| start.elapsed());
                        }
                        emit(
                            "chat:token",
                            json!({"generation":expected,"requestId":ticket.request_id,"sequence":sequence,"text":text,"promptTokens":engine.prompt_tokens}),
                        );
                    }
                    if let Some(reason) = reason {
                        return Ok(reason);
                    }
                }
            })();
            let mut s = backend.state.lock().unwrap();
            if s.session.active() != Some(&ticket) || s.current_number != number {
                return;
            }
            let _ = s.session.finish(&ticket);
            s.cancellation = None;
            let recoverable = matches!(
                result,
                Ok(_)
                    | Err(Failure {
                        code: "CONTEXT_LIMIT" | "INVALID_SETTINGS" | "INCOMPLETE_JSON"
                    })
            );
            let stop_sequence = engine.stop_index.and_then(|i| sampling.stop.get(i));
            let peak = engine.peak_memory_bytes;
            if recoverable {
                s.engine = Some(engine);
            } else {
                let _ = s.session.set_ready(expected, false);
                if let Some(m) = s.model.as_mut() {
                    m.status = "error";
                }
                s.hardware["backend"] = Value::Null;
            }
            let error = if s.cancelled {
                Some("CANCELLED")
            } else {
                result.err().map(|e| e.code)
            };
            let finish = if s.cancelled {
                "cancelled"
            } else {
                result.unwrap_or("error")
            };
            let speed = first_token.zip(last_token).and_then(|(a, b)| {
                (count > 1 && b > a).then(|| (count - 1) as f64 / (b - a).as_secs_f64())
            });
            s.metrics = json!({
                "peakMemoryBytes":peak,"loadMs":s.metrics["loadMs"],"firstTokenMs":first_content.map(|v|v.as_millis()),
                "tokensPerSecond":speed,"durationMs":start.elapsed().as_millis(),
                "promptTokens":prompt_tokens,"completionTokens":count,"finishReason":finish,
                "source":if s.remote {"remote"} else {"local"},"backend":s.hardware["backend"],
                "sampling":if s.remote {Value::Null} else {json!(sampling)}
            });
            if let Some(code) = error.filter(|_| !s.cancelled) {
                emit(
                    "client:error",
                    json!({"generation":expected,"requestId":ticket.request_id,"code":code}),
                );
            }
            backend.publish(&s);
            emit(
                "chat:done",
                json!({"generation":expected,"requestId":ticket.request_id,"finishReason":finish,"stopSequence":stop_sequence,"error":error,"metrics":s.metrics,"promptTokens":prompt_tokens,"completionTokens":count}),
            );
            backend.idle.notify_all();
        });
        Ok(())
    }

    pub fn cancel(&self, expected: u64, request: &str) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        Self::check(&s, expected)?;
        if s.session.active().is_none_or(|t| t.request_id != request) {
            return Err(failure("UNAVAILABLE"));
        }
        let number = s.current_number;
        s.cancelled = true;
        if let Some(control) = &s.cancellation {
            control.interrupt(number);
        }
        let still_active =
            |s: &mut State| s.current_number == number && s.session.active().is_some();
        let (s, timeout) = self
            .idle
            .wait_timeout_while(s, Duration::from_secs(5), still_active)
            .unwrap();
        if timeout.timed_out() && s.current_number == number && s.session.active().is_some() {
            if let Some(control) = &s.cancellation {
                control.cancel();
            }
            return Err(failure("TIMEOUT"));
        }
        Self::check(&s, expected)
    }
    pub fn shutdown(&self) {
        let mut s = self.state.lock().unwrap();
        s.session.reset();
        s.sharing = false;
        self.idle.notify_all();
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
        s.hardware = json!({"maxContext":MAX_CONTEXT});
        self.publish(&s);
    }
}

#[cfg(test)]
mod structured_output {
    use super::*;

    #[test]
    #[ignore = "requires LIC_TEST_MODEL (pinned Qwen GGUF) and LIC_TEST_HELPER"]
    fn constrained_json_is_atomic_and_a_short_budget_is_recoverable() {
        let id = crate::acquisition::SHA256;
        let dir = std::env::temp_dir().join(format!("oin-json-{}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::hard_link(
            std::env::var_os("LIC_TEST_MODEL").unwrap(),
            dir.join(format!("{id}.gguf")),
        )
        .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let backend = Backend::new(
            dir.clone(),
            std::env::var_os("LIC_TEST_HELPER").unwrap().into(),
            Arc::new(move |name, value| {
                if matches!(name, "chat:token" | "chat:done") {
                    tx.send((name == "chat:done", value)).unwrap();
                }
            }),
        );
        let generation = backend.snapshot()["generation"].as_u64().unwrap();
        let settings = LoadSettings {
            backend: std::env::var("OIN_DEVICE").unwrap_or_else(|_| "CPU".into()),
            ..Default::default()
        };
        backend.load_configured(generation, id, settings).unwrap();
        let ask = |max_tokens| {
            backend
                .chat_configured(
                    generation,
                    format!("json-{max_tokens}"),
                    id,
                    vec![Message {
                        role: "user".into(),
                        content: r#"Reply with the JSON object {"answer":42}."#.into(),
                    }],
                    2048,
                    Sampling {
                        max_tokens,
                        json_object: true,
                        min_p: 0.1,
                        temperature: 0.3,
                        ..Default::default()
                    },
                    None,
                )
                .unwrap();
        };
        let receive = || rx.recv_timeout(Duration::from_secs(180)).unwrap();
        ask(1);
        let (done, event) = receive();
        assert!(done);
        assert_eq!(event["error"], "INCOMPLETE_JSON");
        assert_eq!(backend.snapshot()["model"]["status"], "ready");
        ask(64);
        let (done, event) = receive();
        assert!(!done, "{event}");
        assert_eq!(event["sequence"], 1);
        assert!(event["promptTokens"].as_u64().unwrap() > 0);
        let value: Value = serde_json::from_str(event["text"].as_str().unwrap()).unwrap();
        assert!(value.is_object());
        let (done, result) = receive();
        assert!(done);
        assert_eq!(event["promptTokens"], result["promptTokens"]);
        assert_eq!(result["metrics"]["sampling"]["jsonObject"], true);
        assert!(result["error"].is_null());
        backend.shutdown();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
