use local_inference_core::{
    registry,
    session::{Error, Session},
};
use std::{
    fs,
    sync::{Arc, Mutex},
};

#[test]
fn queued_work_cannot_commit_after_reset() {
    let session = Arc::new(Mutex::new(Session::default()));
    let expected = session.lock().unwrap().generation();
    // Represents work dispatched before an await or queue boundary.
    session.lock().unwrap().reset();
    let mut locked = session.lock().unwrap();
    assert_eq!(locked.set_ready(expected, true), Err(Error::StaleSession));
    let current = locked.generation();
    assert_eq!(locked.start(current, "new".into()), Err(Error::Unavailable));
}

#[test]
fn cancellation_cuts_output_and_releases_global_slot() {
    let mut s = Session::default();
    let g = s.generation();
    s.set_ready(g, true).unwrap();
    let old = s.start(g, "old".into()).unwrap();
    assert_eq!(s.start(g, "other".into()), Err(Error::Busy));
    s.token(&old, 1).unwrap();
    assert_eq!(s.token(&old, 3), Err(Error::InvalidRequest));
    s.finish(&old).unwrap();
    assert_eq!(s.token(&old, 2), Err(Error::InvalidRequest));
    let next = s.start(g, "new".into()).unwrap();
    assert_eq!(s.finish(&old), Err(Error::InvalidRequest));
    assert_eq!(s.active(), Some(&next));
    s.reset();
    assert_eq!(s.token(&next, 1), Err(Error::StaleSession));
}

#[test]
fn failed_acquisition_preserves_original_and_registered_copy() {
    let dir = std::env::temp_dir().join(format!("lic-registry-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let original = dir.join("original.gguf");
    let mut bytes = vec![0u8; 128];
    bytes[..4].copy_from_slice(b"GGUF");
    bytes[4..8].copy_from_slice(&3u32.to_le_bytes());
    bytes[8] = 1; // Tensor count
    bytes[16] = 1; // Metadata count
    fs::write(&original, &bytes).unwrap();
    let managed = dir.join("managed");
    assert!(matches!(
        registry::stage(&original, &managed, None, false, || false),
        Err(registry::ImportError::ConsentRequired)
    ));
    let staged = registry::stage(&original, &managed, None, true, || false).unwrap();
    let digest = staged.sha256.clone();
    let registered = staged.commit(&managed).unwrap();
    assert!(matches!(
        registry::stage(&original, &managed, Some("wrong"), false, || false),
        Err(registry::ImportError::HashMismatch)
    ));
    assert!(matches!(
        registry::stage(&original, &managed, Some(&digest), false, || true),
        Err(registry::ImportError::Cancelled)
    ));
    assert_eq!(fs::read(&registered).unwrap(), bytes);
    assert_eq!(fs::read(&original).unwrap(), bytes);
    assert_eq!(fs::read_dir(&managed).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}
