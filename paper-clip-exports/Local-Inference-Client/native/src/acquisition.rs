use crate::registry::{self, StagedModel};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
pub const ID: &str = "qwen2.5-1.5b-instruct-q4-k-m";
pub const SHA256: &str = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e";
pub const SIZE: u64 = 1117320736;
pub const REVISION: &str = "91cad51170dc346986eccefdc2dd33a9da36ead9";
pub const URL:&str="https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf";
pub fn catalog() -> serde_json::Value {
    serde_json::json!([{"id":ID,"name":"Qwen2.5 1.5B Instruct","source":"Hugging Face","publisher":"Qwen","revision":REVISION,"license":"Apache-2.0","size":SIZE,"quantization":"Q4_K_M","sha256":SHA256}])
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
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
    mut progress: impl FnMut(u64),
) -> Result<StagedModel, &'static str> {
    fs::create_dir_all(directory).map_err(|_| "UNAVAILABLE")?;
    let mut nonce = 0u64;
    let (temporary, mut file) = loop {
        let path = directory.join(format!(".download-{}-{nonce}.partial", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => break (Temporary(path), f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => nonce += 1,
            Err(_) => return Err("UNAVAILABLE"),
        }
    };
    if cancel.load(Ordering::SeqCst) {
        return Err("CANCELLED");
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "UNAVAILABLE")?;
    runtime.block_on(async {
    let transfer=async {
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
    let mut response = client.get(URL).send().await.map_err(|_| "UNAVAILABLE")?;
    if response.status() != reqwest::StatusCode::OK
        || !permitted(response.url())
        || response.content_length().is_some_and(|n| n != SIZE)
    {
        return Err("UNAVAILABLE");
    }

    let mut total = 0u64;
    let mut last_percent = 101;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("CANCELLED");
        }
        let Some(buffer)=response.chunk().await.map_err(|_|"UNAVAILABLE")? else{break};
        let n=buffer.len();
        total += n as u64;
        if total > SIZE {
            return Err("HASH_MISMATCH");
        }
        file.write_all(&buffer[..n]).map_err(|e| {
            if e.raw_os_error() == Some(libc::ENOSPC) {
                "DISK_FULL"
            } else {
                "UNAVAILABLE"
            }
        })?;
        let percent = total * 100 / SIZE;
        if percent != last_percent {
            progress(percent);
            last_percent = percent;
        }
    }
    if total != SIZE {
        return Err("HASH_MISMATCH");
    }
    Ok(())
    };
    tokio::select!{
        result=transfer=>result,
        _=async{while !cancel.load(Ordering::SeqCst){tokio::time::sleep(Duration::from_millis(100)).await;}}=>Err("CANCELLED")
    }
    })?;
    file.sync_all().map_err(|_| "DISK_FULL")?;
    drop(file);
    registry::stage(&temporary.0, directory, Some(SHA256), false, || {
        cancel.load(Ordering::SeqCst)
    })
    .map_err(|e| match e {
        registry::ImportError::HashMismatch => "HASH_MISMATCH",
        registry::ImportError::Cancelled => "CANCELLED",
        registry::ImportError::InvalidFormat => "INVALID_FORMAT",
        _ => "UNAVAILABLE",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
