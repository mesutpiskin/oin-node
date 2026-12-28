use local_secure_session::*;
#[tokio::test]
async fn ten_cycles_and_negative_cases() {
    for _ in 0..10 {
        let session = Session::open(0).await.unwrap();
        let grant = &session.grant;
        for post in [false, true] {
            assert_eq!(call(grant, post).await.unwrap().status(), 200);
            let mut wrong = Grant {
                port: grant.port,
                certificate: grant.certificate.clone(),
                bearer: "wrong".into(),
            };
            assert_eq!(call(&wrong, post).await.unwrap().status(), 401);
            wrong.bearer = String::new();
            assert_eq!(call(&wrong, post).await.unwrap().status(), 401);
        }
        let url = format!("https://127.0.0.1:{}/v1/models", grant.port);
        assert_eq!(
            client(grant)
                .unwrap()
                .get(&url)
                .send()
                .await
                .unwrap()
                .status(),
            401
        );
        assert_eq!(
            client(grant)
                .unwrap()
                .get(&url)
                .bearer_auth(&grant.bearer)
                .header("Origin", "https://untrusted.invalid")
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        assert!(Session::open(grant.port).await.is_err());
        let old = Grant {
            port: grant.port,
            certificate: grant.certificate.clone(),
            bearer: grant.bearer.clone(),
        };
        session.close().await;
        let replacement = Session::open(old.port).await.unwrap();
        // Certificate rotation prevents any HTTP request on the new listener.
        assert!(call(&old, false).await.is_err());
        assert!(call(&old, true).await.is_err());
        let stale = Grant {
            port: replacement.grant.port,
            certificate: replacement.grant.certificate.clone(),
            bearer: old.bearer,
        };
        assert_eq!(call(&stale, false).await.unwrap().status(), 401);
        replacement.close().await;
    }
}
#[tokio::test]
async fn separate_client_pipe() {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    let session = Session::open(0).await.unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_client"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(&serde_json::to_vec(&session.grant).unwrap())
        .await
        .unwrap();
    drop(input);
    let result = child.wait_with_output().await.unwrap();
    assert!(result.status.success());
    assert_eq!(String::from_utf8(result.stdout).unwrap(), "200\n200\n");
    session.close().await;
}

#[tokio::test]
async fn close_and_drop_invalidate_listener() {
    for crash in [false, true] {
        let session = Session::open(0).await.unwrap();
        let old = Grant {
            port: session.grant.port,
            certificate: session.grant.certificate.clone(),
            bearer: session.grant.bearer.clone(),
        };
        if crash {
            drop(session);
            tokio::task::yield_now().await;
        } else {
            session.close().await;
        }
        assert!(call(&old, false).await.is_err());
        assert!(call(&old, true).await.is_err());
    }
}

#[tokio::test]
async fn invalid_pipe_input_has_generic_error() {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    for payload in [b"synthetic-secret-invalid-json".to_vec(), vec![b'x'; 16385]] {
        let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_client"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(&payload).await.unwrap();
        drop(input);
        let result = child.wait_with_output().await.unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert_eq!(result.stderr, b"secure session rejected\n");
    }
}
