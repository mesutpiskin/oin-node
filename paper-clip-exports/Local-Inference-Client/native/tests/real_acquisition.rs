use local_inference_core::{acquisition, backend::Backend};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};
#[test]
fn pre_cancelled_download_cleans_staging_without_network() {
    let dir = std::env::temp_dir().join(format!("lic-cancel-download-{}", std::process::id()));
    let flag = AtomicBool::new(true);
    assert!(matches!(
        acquisition::download(&dir, &flag, |_| {}),
        Err("CANCELLED")
    ));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
#[ignore = "downloads 1.1 GB from the pinned publisher URL"]
fn real_pinned_download_commits_only_verified_model() {
    let dir = std::env::temp_dir().join(format!("lic-real-download-{}", std::process::id()));
    let backend = Backend::new(
        dir.clone(),
        PathBuf::from("unused-helper"),
        Arc::new(|_, _| {}),
    );
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    backend.download(generation, acquisition::ID).unwrap();
    let path = dir.join(format!("{}.gguf", acquisition::SHA256));
    assert_eq!(std::fs::metadata(path).unwrap().len(), acquisition::SIZE);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(backend.snapshot()["models"][0]["id"], acquisition::SHA256);
    assert_eq!(backend.snapshot()["api"]["enabled"], false);
    std::fs::remove_dir_all(dir).unwrap();
}
