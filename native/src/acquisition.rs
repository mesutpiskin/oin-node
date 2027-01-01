use crate::registry::{self, StagedModel};
use std::{
    io::Write,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
pub const ID: &str = "qwen2.5-1.5b-instruct-q4-k-m";
pub const SHA256: &str = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e";
pub const SIZE: u64 = 1117320736;
pub const REVISION: &str = "91cad51170dc346986eccefdc2dd33a9da36ead9";
pub const URL:&str="https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf";
pub fn catalog() -> serde_json::Value {
    crate::catalog::offline()
}
fn permitted(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some(
                "huggingface.co"
                    | "cas-bridge.xethub.hf.co"
                    | "cdn-lfs.huggingface.co"
                    | "cdn-lfs-us-1.hf.co"
                    | "cdn-lfs-eu-1.hf.co"
                    | "us.aws.cdn.hf.co"
            )
        )
}
/// Acquires bytes only. Native session owner must recheck generation and commit
/// under its own lock. No caller-controlled URL or remote code is accepted.
pub fn download(
    directory: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(u64),
) -> Result<StagedModel, &'static str> {
    download_by_id(ID, directory, cancel, progress)
}

pub fn download_by_id(
    id: &str,
    directory: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<StagedModel, &'static str> {
    let model = crate::catalog::find(id).ok_or("UNAVAILABLE")?;
    let (temporary, mut file) = registry::Temporary::create(directory).map_err(|e| e.code())?;
    if cancel.load(Ordering::SeqCst) {
        return Err("CANCELLED");
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "UNAVAILABLE")?;
    runtime.block_on(async {
        tokio::select! {
            result = transfer(model, &mut file, cancel, &mut progress) => result,
            _ = async {
                while !cancel.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            } => Err("CANCELLED")
        }
    })?;
    file.sync_all()
        .map_err(|e| registry::ImportError::from(e).code())?;
    drop(file);
    temporary
        .verify(model.sha256, || cancel.load(Ordering::SeqCst))
        .map_err(|e| e.code())
}

async fn transfer(
    model: &crate::catalog::Model,
    file: &mut impl Write,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64),
) -> Result<(), &'static str> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && permitted(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| "UNAVAILABLE")?;
    if cancel.load(Ordering::SeqCst) {
        return Err("CANCELLED");
    }
    let mut response = client
        .get(model.url())
        .send()
        .await
        .map_err(|_| "UNAVAILABLE")?;
    if response.status() != reqwest::StatusCode::OK || !permitted(response.url()) {
        return Err("UNAVAILABLE");
    }

    if response.content_length().is_some_and(|n| n != model.size) {
        return Err("HASH_MISMATCH");
    }
    let mut total = 0u64;
    let mut last_percent = 101;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("CANCELLED");
        }
        let Some(buffer) = response.chunk().await.map_err(|_| "UNAVAILABLE")? else {
            break;
        };
        let n = buffer.len();
        total += n as u64;
        if total > model.size {
            return Err("HASH_MISMATCH");
        }
        write_chunk(file, &buffer)?;
        let percent = total * 100 / model.size;
        if percent != last_percent {
            progress(percent);
            last_percent = percent;
        }
    }
    if total != model.size {
        return Err("HASH_MISMATCH");
    }
    Ok(())
}

fn write_chunk(file: &mut impl Write, data: &[u8]) -> Result<(), &'static str> {
    file.write_all(data)
        .map_err(|e| registry::ImportError::from(e).code())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_download_never_replaces_previous_copy() {
        use std::{fs, io};
        struct FullDisk(fs::File);
        impl Write for FullDisk {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                if self.0.metadata()?.len() > 0 {
                    return Err(io::Error::from_raw_os_error(libc::ENOSPC));
                }
                self.0.write(&data[..1])
            }
            fn flush(&mut self) -> io::Result<()> {
                self.0.flush()
            }
        }
        let dir = std::env::temp_dir().join(format!("oin-disk-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let original = dir.join(format!("{SHA256}.gguf"));
        fs::write(&original, b"existing").unwrap();
        {
            let (_temporary, file) = registry::Temporary::create(&dir).unwrap();
            assert_eq!(
                write_chunk(&mut FullDisk(file), b"download"),
                Err("DISK_FULL")
            );
        }
        let (temporary, mut file) = registry::Temporary::create(&dir).unwrap();
        write_chunk(&mut file, b"invalid").unwrap();
        drop(file);
        assert!(matches!(
            temporary.verify(SHA256, || false),
            Err(registry::ImportError::HashMismatch)
        ));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(fs::read(original).unwrap(), b"existing");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn redirect_policy_rejects_external_cleartext_and_credentials() {
        for url in [
            "http://huggingface.co/",
            "https://huggingface.co.evil.test/",
            "https://evil.test/",
            "https://user@huggingface.co/",
            "https://huggingface.co:444/",
        ] {
            assert!(!permitted(&url.parse().unwrap()));
        }
        assert!(permitted(&URL.parse().unwrap()));
    }
}
