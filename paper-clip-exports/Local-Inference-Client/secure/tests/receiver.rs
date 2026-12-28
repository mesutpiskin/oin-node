//! Synthetic receivers count decrypted application bytes, never print payloads.
use local_secure_session::*;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

struct Receiver {
    grant: Grant,
    bytes: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Receiver {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Receiver {
    async fn open(port: u16, redirect: Option<u16>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let der = cert.cert.der().clone();
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
        // Match the experiment's ring backend; PQ migration is outside this test.
        #[allow(deprecated)]
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![der.clone()], key.into())
        .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let bytes = Arc::new(AtomicUsize::new(0));
        let count = bytes.clone();
        let task = tokio::spawn(async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    return;
                };
                let work = async {
                    let Ok(mut tls) = acceptor.accept(tcp).await else {
                        return;
                    };
                    let mut buffer = [0; 8192];
                    let mut header = Vec::new();
                    loop {
                        let Ok(n) = tls.read(&mut buffer).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        count.fetch_add(n, Ordering::SeqCst);
                        header.extend_from_slice(&buffer[..n]);
                        if header.windows(4).any(|v| v == b"\r\n\r\n") {
                            break;
                        }
                        if header.len() >= 8192 {
                            return;
                        }
                    }
                    if let Some(target) = redirect {
                        let response = format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: https://127.0.0.1:{target}/v1/chat/completions\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        let _ = tls.write_all(response.as_bytes()).await;
                    }
                    let _ = tls.shutdown().await;
                };
                let _ = tokio::time::timeout(std::time::Duration::from_secs(4), work).await;
            }
        });
        Self {
            grant: Grant {
                port,
                certificate: der.to_vec(),
                bearer: "synthetic-only".into(),
            },
            bytes,
            task,
        }
    }
}

#[tokio::test]
async fn ten_cycles_zero_http_to_wrong_receiver() {
    for cycle in 0..10 {
        let legitimate = Session::open(0).await.unwrap();
        assert_eq!(call(&legitimate.grant, false).await.unwrap().status(), 200);
        let old = Grant {
            port: legitimate.grant.port,
            certificate: legitimate.grant.certificate.clone(),
            bearer: legitimate.grant.bearer.clone(),
        };
        legitimate.close().await;
        // GET succeeded; another process now owns the same port with another identity.
        let changed = Receiver::open(old.port, None).await;
        for post in [false, true] {
            assert!(call(&old, post).await.is_err(), "cycle {cycle}");
        }
        assert_eq!(
            changed.bytes.load(Ordering::SeqCst),
            0,
            "replacement HTTP bytes"
        );
        // Wrong certificate from the first request, on a different bound target.
        let wrong = Grant {
            port: changed.grant.port,
            certificate: old.certificate,
            bearer: old.bearer,
        };
        assert!(call(&wrong, true).await.is_err());
        assert_eq!(changed.bytes.load(Ordering::SeqCst), 0);
        // Even a trusted sender's 307 cannot cause a request to another receiver.
        let destination = Receiver::open(0, None).await;
        let redirector = Receiver::open(0, Some(destination.grant.port)).await;
        for post in [false, true] {
            assert_eq!(call(&redirector.grant, post).await.unwrap().status(), 307);
        }
        assert!(redirector.bytes.load(Ordering::SeqCst) > 0);
        assert_eq!(
            destination.bytes.load(Ordering::SeqCst),
            0,
            "redirect destination HTTP bytes"
        );
    }
}
