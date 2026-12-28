use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum ImportError {
    Io(std::io::Error),
    InvalidFormat,
    HashMismatch,
    ConsentRequired,
    Cancelled,
}
impl From<std::io::Error> for ImportError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Stage without touching any registered copy. Call commit under the session lock
/// after rechecking generation; cancellation/reset drops and removes this file.
pub struct StagedModel {
    temporary: Temporary,
    pub sha256: String,
    pub bytes: u64,
}

pub fn stage(
    source: &Path,
    directory: &Path,
    trusted: Option<&str>,
    consent: bool,
    cancelled: impl Fn() -> bool,
) -> Result<StagedModel, ImportError> {
    if trusted.is_none() && !consent {
        return Err(ImportError::ConsentRequired);
    }
    fs::create_dir_all(directory)?;
    let mut input = File::open(source)?;
    let mut nonce = 0u64;
    let (temporary, mut output) = loop {
        let path = directory.join(format!(".import-{}-{nonce}.partial", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => break (Temporary(path), file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => nonce += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let mut hash = Sha256::new();
    let mut bytes = 0u64;
    let mut header = Vec::new();
    let mut buffer = [0u8; 65536];
    loop {
        if cancelled() {
            return Err(ImportError::Cancelled);
        }
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        if header.len() < 24 {
            header.extend_from_slice(&buffer[..n.min(24 - header.len())]);
        }
        hash.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
        bytes += n as u64;
    }
    // The engine must additionally parse tensor/metadata offsets before activation.
    if header.len() < 24
        || &header[..4] != b"GGUF"
        || u32::from_le_bytes(header[4..8].try_into().unwrap()) != 3
    {
        return Err(ImportError::InvalidFormat);
    }
    let sha256 = format!("{:x}", hash.finalize());
    if trusted.is_some_and(|digest| digest != sha256) {
        return Err(ImportError::HashMismatch);
    }
    output.sync_all()?;
    Ok(StagedModel {
        temporary,
        sha256,
        bytes,
    })
}

impl StagedModel {
    pub fn open_verified(&self) -> Result<File, ImportError> {
        Ok(File::open(&self.temporary.0)?)
    }
    pub fn commit(self, directory: &Path) -> Result<PathBuf, ImportError> {
        let destination = directory.join(format!("{}.gguf", self.sha256));
        // Hard link is atomic and refuses replacement of a known-good entry.
        match fs::hard_link(&self.temporary.0, &destination) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let mut file = File::open(&destination)?;
                let mut hash = Sha256::new();
                let mut buffer = [0u8; 65536];
                loop {
                    let n = file.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buffer[..n]);
                }
                if format!("{:x}", hash.finalize()) != self.sha256 {
                    return Err(ImportError::HashMismatch);
                }
            }
            Err(e) => return Err(e.into()),
        }
        Ok(destination)
    }
}

/// Hash the very descriptor that will be passed to the helper. Replacing the
/// path during this check cannot substitute a different file on load.
pub fn open_verified(
    path: &Path,
    expected: &str,
    cancelled: impl Fn() -> bool,
) -> Result<File, ImportError> {
    use std::io::Seek;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ImportError::InvalidFormat);
    }
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        if cancelled() {
            return Err(ImportError::Cancelled);
        }
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if format!("{:x}", hash.finalize()) != expected {
        return Err(ImportError::HashMismatch);
    }
    file.rewind()?;
    Ok(file)
}
