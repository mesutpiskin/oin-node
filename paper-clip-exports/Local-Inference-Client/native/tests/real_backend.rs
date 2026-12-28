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
        std::env::var_os("LIC_TEST_MODEL").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("models/qwen.gguf")).canonicalize().unwrap(),
        dir.join(format!("{id}.gguf")),
    )
    .unwrap();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let captured = events.clone();
    let (tx, rx) = mpsc::channel();
    let backend = Backend::new(
        dir.clone(),
        std::env::var_os("LIC_TEST_HELPER").map(std::path::PathBuf::from).unwrap_or_else(||root.join("dist/engine/inference-helper")),
        Arc::new(move |name, value| {
            if name == "chat:token" {
                captured
                    .lock()
                    .unwrap()
                    .push(value["text"].as_str().unwrap().into());
                let _ = tx.send(());
            }
        }),
    );
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    backend.load(generation, id, 2048).unwrap();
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
    backend.shutdown();
    std::fs::remove_dir_all(dir).unwrap();
}
