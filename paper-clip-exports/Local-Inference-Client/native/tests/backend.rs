use local_inference_core::backend::Backend;
use std::{path::PathBuf, sync::Arc};
#[test]
fn reset_invalidates_picker_and_all_command_generations() {
    let dir = std::env::temp_dir().join(format!("lic-backend-{}", std::process::id()));
    let backend = Backend::new(dir, PathBuf::from("unused-helper"), Arc::new(|_, _| {}));
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    let pick = backend
        .select(generation, PathBuf::from("unopened.gguf"))
        .unwrap();
    backend.shutdown();
    assert_eq!(
        backend
            .import(generation, pick["selectionId"].as_str().unwrap(), true)
            .unwrap_err()
            .code,
        "STALE_SESSION"
    );
    assert_eq!(
        backend.load(generation, "missing", 2048).unwrap_err().code,
        "STALE_SESSION"
    );
    assert_eq!(
        backend.cancel(generation, "missing").unwrap_err().code,
        "STALE_SESSION"
    );
    assert_eq!(backend.snapshot()["api"]["enabled"], false);
    let current = backend.snapshot()["generation"].as_u64().unwrap();
    assert_eq!(
        backend
            .import(current, pick["selectionId"].as_str().unwrap(), true)
            .unwrap_err()
            .code,
        "UNAVAILABLE"
    );
}
