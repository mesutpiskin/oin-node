use local_inference_core::{
    acquisition,
    backend::Backend,
    registry::{self, ImportError},
};
use std::{cell::Cell, fs, path::PathBuf, sync::Arc};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("oin-management-{}", rand::random::<u64>()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> Vec<u8> {
    let mut bytes = vec![0; 200_000];
    bytes[..5].copy_from_slice(b"GGUF\x03");
    bytes[8] = 1;
    bytes[16] = 1;
    bytes
}

#[test]
fn malformed_headers_never_reach_staging() {
    let root = Scratch::new();
    let source = root.0.join("fixture.gguf");
    let dir = root.0.join("managed");
    for (offset, value) in [(0, 0), (4, 2), (8, 0), (16, 0), (15, 255), (23, 255)] {
        let mut bytes = fixture();
        bytes[offset] = value;
        fs::write(&source, bytes).unwrap();
        assert!(matches!(
            registry::stage(&source, &dir, None, true, || false),
            Err(ImportError::InvalidFormat)
        ));
    }
    fs::write(&source, &fixture()[..24]).unwrap();
    assert!(matches!(
        registry::stage(&source, &dir, None, true, || false),
        Err(ImportError::InvalidFormat)
    ));
    assert!(!dir.exists());
}

#[test]
fn interrupted_import_and_changed_source_preserve_registered_copy() {
    let root = Scratch::new();
    let source = root.0.join("fixture.gguf");
    let dir = root.0.join("managed");
    let bytes = fixture();
    fs::write(&source, &bytes).unwrap();
    let registered = registry::stage(&source, &dir, None, true, || false)
        .unwrap()
        .commit(&dir)
        .unwrap();
    let stop = Cell::new(false);
    let result = registry::stage_with_progress(
        &source,
        &dir,
        None,
        true,
        || stop.get(),
        |percent| {
            assert!(percent > 0 && percent < 100);
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
            stop.set(true);
        },
    );
    assert!(matches!(result, Err(ImportError::Cancelled)));
    let result = registry::stage_with_progress(
        &source,
        &dir,
        None,
        true,
        || false,
        |_| {
            fs::write(&source, []).unwrap();
        },
    );
    assert!(matches!(result, Err(ImportError::InvalidFormat)));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(fs::read(registered).unwrap(), bytes);
}

#[test]
fn disk_and_quota_errors_are_distinct_from_other_io_failures() {
    for (errno, expected) in [
        (libc::ENOSPC, "DISK_FULL"),
        (libc::EDQUOT, "DISK_FULL"),
        (libc::EIO, "UNAVAILABLE"),
    ] {
        assert_eq!(
            ImportError::from(std::io::Error::from_raw_os_error(errno)).code(),
            expected
        );
    }
}

#[test]
#[ignore = "requires LIC_TEST_MODEL and LIC_TEST_HELPER"]
fn offline_import_reopen_load_and_remove_preserves_original() {
    use std::os::unix::fs::MetadataExt;
    let root = Scratch::new();
    let source = PathBuf::from(std::env::var_os("LIC_TEST_MODEL").unwrap());
    let helper = PathBuf::from(std::env::var_os("LIC_TEST_HELPER").unwrap());
    let start = || Backend::new(root.0.clone(), helper.clone(), Arc::new(|_, _| {}));
    let id = acquisition::SHA256;
    let managed = root.0.join(format!("{id}.gguf"));
    {
        let backend = start();
        let generation = backend.snapshot()["generation"].as_u64().unwrap();
        let selection = backend.select(generation, source.clone()).unwrap();
        let key = selection["selectionId"].as_str().unwrap();
        assert_eq!(
            backend.import(generation, key, false).unwrap_err().code,
            "PERMISSION_DENIED"
        );
        assert!(!managed.exists());
        backend.import(generation, key, true).unwrap();
        assert_ne!(
            fs::metadata(&source).unwrap().ino(),
            fs::metadata(&managed).unwrap().ino()
        );
        backend.shutdown();
    }
    let backend = start();
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    assert_eq!(backend.snapshot()["models"][0]["id"], id);
    assert_eq!(backend.snapshot()["models"][0]["bytes"], acquisition::SIZE);
    backend.load(generation, id, 2048).unwrap();
    assert_eq!(backend.snapshot()["model"]["status"], "ready");
    assert_eq!(backend.snapshot()["api"]["enabled"], false);
    assert_eq!(backend.remove(generation, id).unwrap_err().code, "BUSY");
    backend.unload(generation).unwrap();
    backend.remove(generation, id).unwrap();
    assert!(!managed.exists());
    assert!(backend.snapshot()["models"].as_array().unwrap().is_empty());
    backend.shutdown();
    registry::open_verified(&source, id, || false).unwrap();
}

#[test]
#[ignore = "requires LIC_TEST_MODEL"]
fn cancel_in_progress_backend_import() {
    use std::{sync::mpsc, time::Duration};
    let root = Scratch::new();
    let source = PathBuf::from(std::env::var_os("LIC_TEST_MODEL").unwrap());
    let (tx, rx) = mpsc::channel();
    let backend = Arc::new(Backend::new(
        root.0.clone(),
        "unused-helper".into(),
        Arc::new(move |name, event| {
            if name == "client:state"
                && event["download"]["kind"] == "import"
                && event["download"]["percent"] == 1
            {
                let _ = tx.send(());
            }
        }),
    ));
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    let selection = backend.select(generation, source).unwrap();
    let worker = backend.clone();
    let importing = std::thread::spawn(move || {
        worker.import(generation, selection["selectionId"].as_str().unwrap(), true)
    });
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    backend.cancel_download(generation).unwrap();
    importing.join().unwrap().unwrap();
    assert!(backend.snapshot()["download"].is_null());
    assert!(backend.snapshot()["models"].as_array().unwrap().is_empty());
    assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
    backend.shutdown();
}

#[test]
#[ignore = "starts a live transfer from the pinned publisher"]
fn cancel_in_progress_publisher_download() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let root = Scratch::new();
    let cancel = AtomicBool::new(false);
    let result = acquisition::download(&root.0, &cancel, |percent| {
        if percent >= 1 {
            cancel.store(true, Ordering::SeqCst);
        }
    });
    assert!(cancel.load(Ordering::SeqCst));
    assert!(matches!(result, Err("CANCELLED")));
    assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
}
