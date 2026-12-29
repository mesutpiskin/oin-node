use local_inference_core::backend::{Backend, Message};
use std::{
    path::Path,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};
#[test]
#[ignore = "requires pinned real GGUF and compiled helper"]
fn local_chat_then_cancel_has_no_late_events_and_api_stays_closed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = std::env::temp_dir().join(format!("lic-real-backend-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let id = local_inference_core::acquisition::SHA256;
    std::fs::hard_link(
        std::env::var_os("LIC_TEST_MODEL")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("models/qwen.gguf"))
            .canonicalize()
            .unwrap(),
        dir.join(format!("{id}.gguf")),
    )
    .unwrap();
    let damaged = "0".repeat(64);
    std::fs::write(dir.join(format!("{damaged}.gguf")), b"GGUF damaged").unwrap();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let captured = events.clone();
    let (tx, rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let backend = Backend::new(
        dir.clone(),
        std::env::var_os("LIC_TEST_HELPER")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("dist/engine/inference-helper")),
        Arc::new(move |name, value| {
            if name == "chat:done" {
                let _ = done_tx.send(value);
            } else if name == "chat:token" {
                captured
                    .lock()
                    .unwrap()
                    .push(value["text"].as_str().unwrap().into());
                let _ = tx.send(());
            }
        }),
    );
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    assert_eq!(
        backend.load(generation, &damaged, 2048).unwrap_err().code,
        "HASH_MISMATCH"
    );
    assert_eq!(backend.snapshot()["model"]["status"], "error");
    assert!(backend.snapshot()["metrics"]["peakMemoryBytes"].is_null());
    backend.load(generation, id, 2048).unwrap();
    let load_peak = backend.snapshot()["metrics"]["peakMemoryBytes"]
        .as_u64()
        .unwrap();
    assert!(load_peak > 0);
    backend
        .chat(
            generation,
            "request-1".into(),
            id,
            vec![Message {
                role: "user".into(),
                content: "Count from one to one hundred.".into(),
            }],
            2048,
        )
        .unwrap();
    rx.recv_timeout(Duration::from_secs(30)).unwrap();
    backend.cancel(generation, "request-1").unwrap();
    let after_cancel = events.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(events.lock().unwrap().len(), after_cancel);
    assert_eq!(backend.snapshot()["busy"], false);
    assert_eq!(backend.snapshot()["api"]["enabled"], false);
    assert!(!events.lock().unwrap().join("").is_empty());
    let done = || done_rx.recv_timeout(Duration::from_secs(60)).unwrap();
    assert_eq!(done()["error"], "CANCELLED");
    assert_eq!(backend.snapshot()["model"]["status"], "ready");
    let ask = |request: &str, content: String| {
        backend
            .chat(
                generation,
                request.into(),
                id,
                vec![Message {
                    role: "user".into(),
                    content,
                }],
                2048,
            )
            .unwrap()
    };
    ask("oversized", "word ".repeat(4096));
    assert_eq!(done()["error"], "CONTEXT_LIMIT");
    assert_eq!(backend.snapshot()["model"]["status"], "ready");
    ask("retry", "What is two plus two?".into());
    let answer = done();
    assert!(answer["error"].is_null());
    assert!(answer["promptTokens"].as_u64().unwrap() > 0);
    assert!(answer["completionTokens"].as_u64().unwrap() > 0);
    let peak = answer["metrics"]["peakMemoryBytes"].as_u64().unwrap();
    assert!(peak >= load_peak);
    assert_eq!(answer["metrics"], backend.snapshot()["metrics"]);
    println!("CPU helper peak RSS bytes at load {load_peak}, after generation {peak}");
    backend.set_sharing(generation, true).unwrap();
    assert_eq!(backend.unload(generation).unwrap_err().code, "BUSY");
    assert_eq!(backend.load(generation, id, 2048).unwrap_err().code, "BUSY");
    backend.set_sharing(generation, false).unwrap();
    backend.unload(generation).unwrap();
    assert!(backend.snapshot()["hardware"]["backend"].is_null());
    assert!(backend.snapshot()["metrics"]["loadMs"].is_null());
    assert!(backend.snapshot()["metrics"]["peakMemoryBytes"].is_null());
    backend
        .load_configured(
            generation,
            id,
            local_inference_core::engine::LoadSettings {
                backend: "Metal".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(backend.snapshot()["hardware"]["backend"], "Metal");
    let load_peak = backend.snapshot()["metrics"]["peakMemoryBytes"]
        .as_u64()
        .unwrap();
    assert!(load_peak > 0);
    ask("metal", "What is two plus two?".into());
    let answer = done();
    assert!(answer["error"].is_null());
    assert!(answer["completionTokens"].as_u64().unwrap() > 0);
    let peak = answer["metrics"]["peakMemoryBytes"].as_u64().unwrap();
    assert!(peak >= load_peak);
    println!("Metal helper peak RSS bytes at load {load_peak}, after generation {peak}");
    backend.unload(generation).unwrap();
    assert!(backend.snapshot()["metrics"]["peakMemoryBytes"].is_null());
    backend.shutdown();
    std::fs::remove_dir_all(dir).unwrap();
}
