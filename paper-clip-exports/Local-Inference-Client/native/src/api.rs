//! One listener per sharing session. Dropping a connection drops its generation lease.
use crate::{
    backend::{Backend, Failure, Message},
    engine::Sampling,
};
use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{sse::Event, IntoResponse, Response, Sse},
    routing::{get, post},
    Json, Router,
};
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::{
    rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig},
    TlsAcceptor,
};

fn random_id() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
struct Session {
    stop: oneshot::Sender<()>,
    worker: std::thread::JoinHandle<()>,
    info: Value,
}
#[derive(Default)]
pub struct Sharing(Mutex<Option<Session>>);
#[derive(Clone)]
struct App {
    backend: Backend,
    generation: u64,
    auth: String,
}
fn fail(code: &'static str) -> Failure {
    Failure { code }
}
impl Sharing {
    pub fn info(&self) -> Value {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.info.clone())
            .unwrap_or(json!({"enabled":false}))
    }
    pub fn start(
        &self,
        backend: Backend,
        generation: u64,
        ip: Ipv4Addr,
        port: u16,
    ) -> Result<Value, Failure> {
        self.listen(backend, generation, ip, port, ip.is_private())
    }
    pub fn local_tls(&self, backend: Backend, generation: u64) -> Result<Value, Failure> {
        self.listen(backend, generation, Ipv4Addr::LOCALHOST, 0, true)
    }
    fn listen(
        &self,
        backend: Backend,
        generation: u64,
        ip: Ipv4Addr,
        port: u16,
        tls_required: bool,
    ) -> Result<Value, Failure> {
        let mut slot = self.0.lock().unwrap();
        if slot.is_some() {
            return Err(fail("BUSY"));
        }
        if !ip.is_private() && ip != Ipv4Addr::LOCALHOST {
            return Err(fail("PRIVATE_ADDRESS_REQUIRED"));
        }
        let mut pem = None;
        let tls = if tls_required {
            let cert = rcgen::generate_simple_self_signed(vec![ip.to_string()])
                .map_err(|_| fail("TLS"))?;
            pem = Some(cert.cert.pem());
            let key = PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
            #[allow(deprecated)] // Use the ring provider shared with the HTTP client.
            let cfg = ServerConfig::builder_with_provider(Arc::new(
                tokio_rustls::rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .map_err(|_| fail("TLS"))?
            .with_no_client_auth()
            .with_single_cert(vec![cert.cert.der().clone()], key.into())
            .map_err(|_| fail("TLS"))?;
            Some(TlsAcceptor::from(Arc::new(cfg)))
        } else {
            None
        };
        let socket = TcpListener::bind((ip, port)).map_err(|_| fail("BIND_FAILED"))?;
        socket
            .set_nonblocking(true)
            .map_err(|_| fail("BIND_FAILED"))?;
        let addr = socket.local_addr().map_err(|_| fail("BIND_FAILED"))?;
        let endpoint = format!("{}://{addr}", if tls.is_some() { "https" } else { "http" });
        let token = random_id();
        let app = App {
            backend: backend.clone(),
            generation,
            auth: format!("Bearer {token}"),
        };
        let router = Router::new()
            .route("/v1/models", get(models))
            .route("/v1/chat/completions", post(chat))
            .layer(DefaultBodyLimit::max(131072))
            .layer(middleware::from_fn_with_state(app.clone(), authorize))
            .with_state(app);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| fail("UNAVAILABLE"))?;
        let (stop, mut rx) = oneshot::channel();
        backend.set_sharing(generation, true)?;
        let worker = std::thread::spawn(move || {
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(socket).unwrap();
                let mut tasks = JoinSet::new();
                loop {
                    let accepted = tokio::select! {
                        biased;
                        _ = &mut rx => break,
                        Some(_) = tasks.join_next() => continue,
                        result = listener.accept() => result,
                    };
                    let Ok((stream, peer)) = accepted else {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    };
                    let private_peer =
                        matches!(peer.ip(), std::net::IpAddr::V4(v) if v.is_private());
                    if tasks.len() >= 32 || (ip.is_private() && !private_peer) {
                        continue;
                    }
                    let tls = tls.clone();
                    let svc = TowerToHyperService::new(router.clone());
                    tasks.spawn(async move {
                        let connection = async move {
                            let mut http = hyper::server::conn::http1::Builder::new();
                            http.keep_alive(false).max_buf_size(32768);
                            if let Some(tls) = tls {
                                if let Ok(Ok(s)) =
                                    timeout(Duration::from_secs(5), tls.accept(stream)).await
                                {
                                    let _ = http.serve_connection(TokioIo::new(s), svc).await;
                                }
                            } else {
                                let _ = http.serve_connection(TokioIo::new(stream), svc).await;
                            }
                        };
                        let _ = timeout(Duration::from_secs(180), connection).await;
                    });
                }
                tasks.shutdown().await;
            })
        });
        *slot = Some(Session {
            stop,
            worker,
            info: json!({"enabled":true,"endpoint":endpoint,"certificate":pem}),
        });
        Ok(json!({"endpoint":endpoint,"token":token,"certificate":pem}))
    }
    pub fn close(&self, backend: &Backend, generation: u64) -> Result<(), Failure> {
        let mut slot = self.0.lock().unwrap();
        backend.check_generation(generation)?;
        if let Some(s) = slot.take() {
            let _ = s.stop.send(());
            let _ = s.worker.join();
            backend.set_sharing(generation, false)?;
        }
        Ok(())
    }
}
fn error(status: u16, code: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap(),
        Json(json!({"error":{"message":code,"code":code,"type":"request_error"}})),
    )
        .into_response()
}
async fn authorize(State(app): State<App>, req: Request, next: Next) -> Response {
    use subtle::ConstantTimeEq;
    let mut values = req.headers().get_all("authorization").iter();
    if !values
        .next()
        .is_some_and(|v| bool::from(v.as_bytes().ct_eq(app.auth.as_bytes())))
        || values.next().is_some()
    {
        return error(401, "unauthorized");
    }
    next.run(req).await
}
async fn models(State(app): State<App>) -> Json<Value> {
    let s = app.backend.snapshot();
    let mut data = vec![];
    if s["model"]["status"] == "ready" {
        data.push(json!({"id":s["model"]["id"],"object":"model","owned_by":"local"}))
    }
    Json(json!({"object":"list","data":data}))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chat {
    model: String,
    messages: Vec<Message>,
    #[serde(default)]
    stream: bool,
    temperature: Option<f32>,
    top_p: Option<f32>,
    max_tokens: Option<u32>,
    stop: Option<Value>,
}
struct Lease(App, String);
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.0.backend.cancel(self.0.generation, &self.1);
    }
}
fn event(id: &str, model: &str, delta: Value, reason: Value) -> Event {
    Event::default().data(json!({"id":id,"model":model,"object":"chat.completion.chunk","choices":[{"index":0,"delta":delta,"finish_reason":reason}]}).to_string())
}
async fn chat(
    State(app): State<App>,
    body: Result<Json<Chat>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Ok(Json(c)) = body else {
        return error(400, "invalid_request");
    };
    let s = app.backend.snapshot();
    if s["model"]["status"] != "ready" {
        return error(503, "unavailable");
    }
    if s["model"]["id"] != c.model {
        return error(404, "model_not_found");
    }
    let mut sampling = Sampling::default();
    if let Some(n) = c.temperature {
        sampling.temperature = n
    }
    if let Some(n) = c.top_p {
        sampling.top_p = n
    }
    if let Some(n) = c.max_tokens {
        sampling.max_tokens = n
    }
    if let Some(v) = c.stop {
        sampling.stop = match v {
            Value::String(t) => vec![t],
            v => match serde_json::from_value(v) {
                Ok(list) => list,
                Err(_) => return error(400, "invalid_stop"),
            },
        }
    }
    if c.messages.iter().any(|m| m.content.trim().is_empty()) {
        return error(400, "empty_message");
    }
    let id = format!("chatcmpl-{}", random_id());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let callback = Arc::new(move |name: &str, v: Value| {
        if matches!(name, "chat:token" | "chat:done") {
            let _ = tx.send((name == "chat:done", v));
        }
    });
    if let Err(e) = app.backend.chat_configured(
        app.generation,
        id.clone(),
        &c.model,
        c.messages,
        s["hardware"]["context"].as_u64().unwrap_or(0) as u32,
        sampling,
        Some(callback),
    ) {
        return error(
            match e.code {
                "BUSY" => 429,
                "ENGINE_CRASH" => 503,
                _ => 400,
            },
            e.code,
        );
    }
    let lease = Lease(app, id.clone());
    let mut content = String::new();
    while let Some((done, v)) = rx.recv().await {
        if done && !v["error"].is_null() {
            return error(
                if v["error"] == "CONTEXT_LIMIT" {
                    400
                } else {
                    503
                },
                "generation_failed",
            );
        }
        if c.stream {
            return Sse::new(async_stream::stream!{
 let _lease=lease;
 let mut current=Some((done,v));
 while let Some((finished,part))=current{
 if finished{
 if part["error"].is_null(){
 yield Ok::<_,std::convert::Infallible>(event(&id,&c.model,json!({}),part["finishReason"].clone()));
 yield Ok(Event::default().data("[DONE]"));
 }
 break
 }
 if part["text"]!=""{yield Ok(event(&id,&c.model,json!({"content":part["text"]}),Value::Null));}
 current=rx.recv().await;
 }
 }).into_response();
        }
        if done {
            let total = v["promptTokens"]
                .as_u64()
                .zip(v["completionTokens"].as_u64())
                .map(|(a, b)| a + b);
            return Json(json!({"id":id,"object":"chat.completion","model":c.model,"choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":v["finishReason"]}],"usage":{"prompt_tokens":v["promptTokens"],"completion_tokens":v["completionTokens"],"total_tokens":total}})).into_response();
        }
        content.push_str(v["text"].as_str().unwrap_or(""));
    }
    error(503, "disconnected")
}
