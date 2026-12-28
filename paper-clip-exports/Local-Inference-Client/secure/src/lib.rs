//! Loopback-only synthetic HTTPS session. No product inference API.
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::oneshot,
};
#[derive(Serialize, Deserialize)]
pub struct Grant {
    pub port: u16,
    pub certificate: Vec<u8>,
    pub bearer: String,
}
pub struct Session {
    pub grant: Grant,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
}
impl Session {
    pub async fn open(port: u16) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        // Bind before minting credentials. A busy port never creates a session.
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let port = listener.local_addr()?.port();
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])?;
        let der = cert.cert.der().clone();
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
        // This bounded experiment deliberately uses the existing ring backend.
        #[allow(deprecated)]
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![der.clone()], key.into())?;
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let bearer: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let expected = bearer.clone();
        let (tx, mut rx) = oneshot::channel();
        let task = tokio::spawn(async move {
            // Serial handling deliberately bounds work for this experiment.
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        let Ok((tcp, _)) = accepted else { break };
                        let work = async {
                            let Ok(mut tls) = acceptor.accept(tcp).await else { return };
                            let mut data = Vec::new(); let mut byte = [0u8;1];
                            while data.len() < 8192 {
                                if tls.read_exact(&mut byte).await.is_err() { return; }
                                data.push(byte[0]);
                                if data.ends_with(b"\r\n\r\n") { break; }
                            }
                            if !data.ends_with(b"\r\n\r\n") { return; }
                            let Ok(head) = std::str::from_utf8(&data) else { return };
                            let lines: Vec<_> = head.split("\r\n").collect();
                            let auth = format!("Authorization: Bearer {expected}");
                            let valid = lines.iter().filter(|l| l.to_ascii_lowercase().starts_with("authorization:")).count() == 1
                                && lines.iter().any(|l| l.split_once(':').is_some_and(|(name,value)| name.eq_ignore_ascii_case("authorization") && value == &auth[14..]));
                            let origin = lines.iter().any(|l| l.to_ascii_lowercase().starts_with("origin:"));
                            let host = format!("Host: 127.0.0.1:{port}");
                            let host_ok = lines.iter().filter(|l| l.to_ascii_lowercase().starts_with("host:")).count()==1
                                && lines.iter().any(|l| l.eq_ignore_ascii_case(&host));
                            let (code, body) = if !host_ok || origin { ("403 Forbidden", "{}") }
                            else if !valid { ("401 Unauthorized", "{}") }
                            else if lines[0] == "GET /v1/models HTTP/1.1" {
                                ("200 OK", r#"{"data":[{"id":"synthetic"}]}"#)
                            } else if lines[0] == "POST /v1/chat/completions HTTP/1.1" {
                                ("200 OK", r#"{"choices":[{"message":{"content":"synthetic response"}}]}"#)
                            } else { ("404 Not Found", "{}") };
                            let response = format!("HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
                            let _ = tls.write_all(response.as_bytes()).await;
                            let _ = tls.shutdown().await;
                        };
                        tokio::select! { _ = &mut rx => break, _ = tokio::time::timeout(Duration::from_secs(3), work) => {} }
                    }
                }
            }
        });
        Ok(Self {
            grant: Grant {
                port,
                certificate: der.to_vec(),
                bearer,
            },
            stop: Some(tx),
            task,
        })
    }
    pub async fn close(mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        let _ = (&mut self.task).await;
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        self.task.abort();
    }
}
pub fn client(grant: &Grant) -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .retry(reqwest::retry::never())
        // HTTP/3 is disabled; reqwest rustls defaults to no early data.
        .redirect(reqwest::redirect::Policy::none())
        .tls_built_in_root_certs(false)
        .add_root_certificate(reqwest::Certificate::from_der(&grant.certificate)?)
        .pool_max_idle_per_host(0)
        .timeout(Duration::from_secs(3))
        .build()
}
pub async fn call(grant: &Grant, post: bool) -> Result<reqwest::Response, reqwest::Error> {
    let client = client(grant)?;
    let path = if post { "chat/completions" } else { "models" };
    let url = format!("https://127.0.0.1:{}/v1/{path}", grant.port);
    let request = if post {
        client.post(url).json(&serde_json::json!({"model":"synthetic","messages":[{"role":"user","content":"synthetic input"}]}))
    } else {
        client.get(url)
    };
    request.bearer_auth(&grant.bearer).send().await
}
