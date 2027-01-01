//! One listener per sharing session. Dropping a connection drops its generation lease.
mod messages;
mod queue;

use crate::{
    backend::{Backend, Failure, Message},
    engine::Sampling,
};
use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode},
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
    queue: Arc<queue::Queue>,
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
            queue: Arc::default(),
            auth: format!("Bearer {token}"),
        };
        let router = Router::new()
            .route("/v1/models", get(models))
            .route("/v1/chat/completions", post(chat))
            .route("/v1/messages", post(messages::handler))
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
    let messages = req.uri().path() == "/v1/messages";
    if !authorized(req.headers(), &app.auth, messages) {
        return if messages {
            messages::error(401, "unauthorized")
        } else {
            error(401, "unauthorized")
        };
    }
    next.run(req).await
}

fn authorized(headers: &HeaderMap, bearer: &str, messages: bool) -> bool {
    use subtle::ConstantTimeEq;
    let mut auth = headers.get_all("authorization").iter();
    let mut keys = headers.get_all("x-api-key").iter();
    let credential = match (auth.next(), keys.next()) {
        (Some(value), None) => (value, bearer),
        (None, Some(value)) if messages => (value, &bearer["Bearer ".len()..]),
        _ => return false,
    };
    auth.next().is_none()
        && keys.next().is_none()
        && bool::from(credential.0.as_bytes().ct_eq(credential.1.as_bytes()))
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
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: Format,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Format {
    Text,
    JsonObject,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chat {
    model: String,
    messages: Vec<Message>,
    #[serde(default)]
    stream: bool,
    temperature: Option<f32>,
    top_p: Option<f32>,
    top_k: Option<u32>,
    min_p: Option<f32>,
    seed: Option<u32>,
    repeat_penalty: Option<f32>,
    response_format: Option<ResponseFormat>,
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
    headers: HeaderMap,
    body: Result<Json<Chat>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Ok(Json(c)) = body else {
        return error(400, "invalid_request");
    };
    generate(app, headers, c, false).await
}

impl Chat {
    fn sampling(&self) -> Result<Sampling, &'static str> {
        let mut sampling = Sampling::default();
        if let Some(n) = self.temperature {
            sampling.temperature = n;
        }
        if let Some(n) = self.top_p {
            sampling.top_p = n;
        }
        if let Some(n) = self.top_k {
            sampling.top_k = n;
        }
        if let Some(n) = self.min_p {
            sampling.min_p = n;
        }
        if let Some(n) = self.seed {
            sampling.seed = n;
        }
        if let Some(n) = self.repeat_penalty {
            sampling.repeat_penalty = n;
        }
        if let Some(n) = self.max_tokens {
            sampling.max_tokens = n;
        }
        sampling.json_object = self
            .response_format
            .as_ref()
            .is_some_and(|f| matches!(f.kind, Format::JsonObject));
        if let Some(v) = &self.stop {
            sampling.stop = match v {
                Value::String(t) => vec![t.clone()],
                v => serde_json::from_value(v.clone()).map_err(|_| "invalid_stop")?,
            };
        }
        if sampling.json_object && !sampling.stop.is_empty() {
            return Err("invalid_stop");
        }
        sampling.validate().map_err(|e| e.code())?;
        Ok(sampling)
    }
}

async fn generate(app: App, headers: HeaderMap, c: Chat, anthropic: bool) -> Response {
    let error = if anthropic { messages::error } else { error };
    let budget = match queue::budget(&headers) {
        Ok(value) => value,
        Err(code) => return error(400, code),
    };
    let s = app.backend.snapshot();
    if s["model"]["status"] != "ready" {
        return error(503, "unavailable");
    }
    if s["model"]["id"] != c.model {
        return error(404, "model_not_found");
    }
    let sampling = match c.sampling() {
        Ok(sampling) => sampling,
        Err(code) => return error(400, code),
    };
    if c.messages.is_empty()
        || c.messages.len() > 256
        || c.messages.iter().any(|m| m.content.trim().is_empty())
    {
        return error(400, "invalid_request");
    }
    let id = format!(
        "{}{}",
        if anthropic { "msg_" } else { "chatcmpl-" },
        random_id()
    );
    let (tx, mut rx) = mpsc::unbounded_channel();
    let callback = Arc::new(move |name: &str, v: Value| {
        if matches!(name, "chat:token" | "chat:done") {
            let _ = tx.send((name == "chat:done", v));
        }
    });
    let head = match app
        .queue
        .admit(budget, || app.backend.snapshot()["busy"] == true)
        .await
    {
        Ok(guard) => guard,
        Err(code) => return error(429, code),
    };
    let result = app.backend.chat_configured(
        app.generation,
        id.clone(),
        &c.model,
        c.messages,
        s["hardware"]["context"].as_u64().unwrap_or(0) as u32,
        sampling,
        Some(callback),
    );
    drop(head);
    if let Err(e) = result {
        return error(
            match e.code {
                "BUSY" => 429,
                "ENGINE_CRASH" | "UNAVAILABLE" => 503,
                _ => 400,
            },
            e.code,
        );
    }
    let lease = Lease(app, id.clone());
    let mut content = String::new();
    while let Some((done, v)) = rx.recv().await {
        if done && !v["error"].is_null() {
            return match v["error"].as_str() {
                Some("CONTEXT_LIMIT" | "INVALID_SETTINGS") => error(400, "generation_failed"),
                Some("INCOMPLETE_JSON") => error(422, "INCOMPLETE_JSON"),
                _ => error(503, "generation_failed"),
            };
        }
        if c.stream {
            return Sse::new(async_stream::stream! {
                let _lease = lease;
                if anthropic {
                    for e in messages::start(&id, &c.model, &v) {
                        yield Ok::<_, std::convert::Infallible>(e);
                    }
                }
                let mut current = Some((done, v));
                while let Some((finished, part)) = current {
                    if finished {
                        if anthropic {
                            if part["error"].is_null() {
                                for e in messages::finish(&part) { yield Ok(e); }
                            } else {
                                yield Ok(messages::failure());
                            }
                        } else if part["error"].is_null() {
                            yield Ok(event(&id, &c.model, json!({}), part["finishReason"].clone()));
                            yield Ok(Event::default().data("[DONE]"));
                        }
                        break;
                    }
                    if part["text"] != "" {
                        yield Ok(if anthropic {
                            messages::delta(&part)
                        } else {
                            event(&id, &c.model, json!({"content":part["text"]}), Value::Null)
                        });
                    }
                    current = rx.recv().await;
                }
            })
            .into_response();
        }
        if done {
            if anthropic {
                return messages::response(&id, &c.model, content, &v);
            }
            let total = v["promptTokens"]
                .as_u64()
                .zip(v["completionTokens"].as_u64())
                .map(|(a, b)| a + b);
            return Json(json!({"id":id,"object":"chat.completion","model":c.model,
                "choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":v["finishReason"]}],
                "usage":{"prompt_tokens":v["promptTokens"],"completion_tokens":v["completionTokens"],"total_tokens":total}
            })).into_response();
        }
        content.push_str(v["text"].as_str().unwrap_or(""));
    }
    error(503, "disconnected")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_unambiguous_and_scoped() {
        let mut headers = HeaderMap::new();
        let bearer = "Bearer abc";
        headers.insert("x-api-key", "abc".parse().unwrap());
        assert!(!authorized(&headers, bearer, false));
        assert!(authorized(&headers, bearer, true));
        headers.append("x-api-key", "abc".parse().unwrap());
        assert!(!authorized(&headers, bearer, true));
        headers.insert("authorization", bearer.parse().unwrap());
        assert!(!authorized(&headers, bearer, true));
        headers.remove("x-api-key");
        assert!(authorized(&headers, bearer, true));
        assert!(authorized(&headers, bearer, false));
        headers.append("authorization", bearer.parse().unwrap());
        assert!(!authorized(&headers, bearer, true));
    }

    #[test]
    fn sampling_overrides_are_strict() {
        let mut input = json!({"model":"m","messages":[],"min_p":0.05,"top_k":10,"seed":7,
            "repeat_penalty":1.2,"response_format":{"type":"json_object"}});
        let s = serde_json::from_value::<Chat>(input.clone())
            .unwrap()
            .sampling()
            .unwrap();
        assert_eq!(
            (s.min_p, s.top_k, s.seed, s.repeat_penalty, s.json_object),
            (0.05, 10, 7, 1.2, true)
        );
        input["stop"] = json!("}");
        assert!(serde_json::from_value::<Chat>(input.clone())
            .unwrap()
            .sampling()
            .is_err());
        input["response_format"]["type"] = json!("json_schema");
        assert!(serde_json::from_value::<Chat>(input).is_err());
    }
}
