//! Local acceptance driver. Credentials go only to the parent process over stdout.
use local_inference_core::{
    acquisition::SHA256,
    api::Sharing,
    backend::{Backend, Message},
    engine::{LoadSettings, Sampling},
};
use serde_json::json;
use std::{
    io::BufRead,
    sync::{mpsc, Arc},
    time::Duration,
};
fn main() {
    let dir = std::env::temp_dir().join(format!("oin-pilot-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join(format!("{SHA256}.gguf"));
    std::fs::hard_link(std::env::var_os("LIC_TEST_MODEL").unwrap(), &path).unwrap();
    let (tx, rx) = mpsc::channel();
    let b = Backend::new(
        dir.clone(),
        std::env::var_os("LIC_TEST_HELPER").unwrap().into(),
        Arc::new(move |n, v| {
            if n == "chat:token" || n == "chat:done" {
                let _ = tx.send((n == "chat:done", v));
            }
        }),
    );
    let g = b.snapshot()["generation"].as_u64().unwrap();
    let settings = LoadSettings {
        backend: std::env::var("OIN_DEVICE").unwrap_or_else(|_| "CPU".into()),
        ..Default::default()
    };
    b.load_configured(g, SHA256, settings).unwrap();
    let api = Sharing::default();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let result = match line.as_str() {
            cmd if cmd.starts_with("bind ") => {
                let port = cmd[5..].parse().unwrap();
                let error = api
                    .start(b.clone(), g, std::net::Ipv4Addr::LOCALHOST, port)
                    .err();
                json!({"error":error.map(|e|e.code),"listener":api.info()["enabled"],
                       "sharing":b.snapshot()["api"]["enabled"]})
            }
            "begin" => {
                match b.chat_configured(
                    g,
                    "overlap".into(),
                    SHA256,
                    vec![Message {
                        role: "user".into(),
                        content:
                            "Write a detailed story with twenty paragraphs about a lighthouse."
                                .into(),
                    }],
                    2048,
                    Sampling {
                        max_tokens: 16,
                        ..Default::default()
                    },
                    None,
                ) {
                    Err(e) => json!({"error":e.code}),
                    Ok(()) => {
                        let (done, v) = rx.recv_timeout(Duration::from_secs(60)).unwrap();
                        json!({"started":!done && v["requestId"]=="overlap"})
                    }
                }
            }
            "isolated" => json!({"ok":matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty))}),
            "closeDuringLocal" => {
                let active = b.snapshot()["requestId"] == "overlap";
                api.close(&b, g).unwrap();
                let mut tokens = 0;
                loop {
                    let (done, v) = rx.recv_timeout(Duration::from_secs(60)).unwrap();
                    assert_eq!(v["requestId"], "overlap");
                    if done {
                        break json!({"ok":active && tokens>0 && v["error"].is_null() &&
                            b.snapshot()["api"]["enabled"]==false});
                    }
                    tokens += 1;
                }
            }
            "tls" => api.local_tls(b.clone(), g).unwrap(),
            "start" => api
                .start(b.clone(), g, std::net::Ipv4Addr::LOCALHOST, 0)
                .unwrap(),
            "stop" => json!({"ok":api.close(&b,g).is_ok()}),
            "local" => {
                b.chat(
                    g,
                    "local".into(),
                    SHA256,
                    vec![Message {
                        role: "user".into(),
                        content: "Say hello.".into(),
                    }],
                    2048,
                )
                .unwrap();
                let mut text = String::new();
                loop {
                    let (done, v) = rx.recv_timeout(Duration::from_secs(60)).unwrap();
                    if done {
                        break json!({"ok":!text.trim().is_empty()&&v["error"].is_null(),"metrics":b.snapshot()["metrics"]});
                    }
                    text.push_str(v["text"].as_str().unwrap())
                }
            }
            "quit" => break,
            _ => json!({"ok":false}),
        };
        println!("{result}");
    }
    let _ = api.close(&b, g);
    b.shutdown();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
