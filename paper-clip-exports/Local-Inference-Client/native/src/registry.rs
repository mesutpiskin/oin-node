use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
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

impl ImportError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(e) if matches!(e.raw_os_error(), Some(libc::ENOSPC | libc::EDQUOT)) => {
                "DISK_FULL"
            }
            Self::Io(_) => "UNAVAILABLE",
            Self::InvalidFormat => "INVALID_FORMAT",
            Self::HashMismatch => "HASH_MISMATCH",
            Self::ConsentRequired => "PERMISSION_DENIED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

pub(crate) struct Temporary(PathBuf);
impl Temporary {
    pub(crate) fn create(directory: &Path) -> Result<(Self, File), ImportError> {
        fs::create_dir_all(directory)?;
        for nonce in 0u64.. {
            let path = directory.join(format!(".model-{}-{nonce}.partial", std::process::id()));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(file) => return Ok((Self(path), file)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        unreachable!()
    }

    // Verify the persisted download in place, avoiding a second full-size copy.
    pub(crate) fn verify(
        self,
        expected: &str,
        cancelled: impl Fn() -> bool,
    ) -> Result<StagedModel, ImportError> {
        let file = open_verified(&self.0, expected, cancelled)?;
        Ok(StagedModel {
            temporary: self,
            sha256: expected.to_owned(),
            bytes: file.metadata()?.len(),
        })
    }
}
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
    stage_with_progress(source, directory, trusted, consent, cancelled, |_| {})
}

fn regular_file(path: &Path) -> Result<File, ImportError> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ImportError::InvalidFormat);
    }
    Ok(file)
}

// Each tensor descriptor needs at least 24 bytes, each metadata entry at
// least 13. This is a lower bound only. The engine parses the actual contents.
fn validate_header(header: &[u8], size: u64) -> Result<(), ImportError> {
    if header.len() < 24 || &header[..8] != b"GGUF\x03\x00\x00\x00" {
        return Err(ImportError::InvalidFormat);
    }
    let tensors = u64::from_le_bytes(header[8..16].try_into().unwrap());
    let metadata = u64::from_le_bytes(header[16..24].try_into().unwrap());
    let minimum = tensors
        .checked_mul(24)
        .and_then(|n| n.checked_add(24))
        .and_then(|n| n.checked_add(metadata.checked_mul(13)?));
    if tensors == 0 || metadata == 0 || minimum.is_none_or(|n| n >= size) {
        return Err(ImportError::InvalidFormat);
    }
    Ok(())
}

pub fn stage_with_progress(
    source: &Path,
    directory: &Path,
    trusted: Option<&str>,
    consent: bool,
    cancelled: impl Fn() -> bool,
    mut progress: impl FnMut(u64),
) -> Result<StagedModel, ImportError> {
    if trusted.is_none() && !consent {
        return Err(ImportError::ConsentRequired);
    }
    if cancelled() {
        return Err(ImportError::Cancelled);
    }
    let mut input = regular_file(source)?;
    let size = input.metadata()?.len();
    let mut header = [0u8; 24];
    if size < 24 {
        return Err(ImportError::InvalidFormat);
    }
    input.read_exact(&mut header)?;
    validate_header(&header, size)?;
    let (temporary, mut output) = Temporary::create(directory)?;
    output.write_all(&header)?;
    let mut hash = Sha256::new();
    hash.update(header);
    let mut bytes = 24u64;
    let mut last = None;
    let mut buffer = [0u8; 65536];
    loop {
        if cancelled() {
            return Err(ImportError::Cancelled);
        }
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > size {
            return Err(ImportError::InvalidFormat);
        }
        hash.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
        let percent = (bytes as u128 * 100 / size as u128) as u64;
        if last != Some(percent) {
            progress(percent);
            last = Some(percent);
        }
    }
    if bytes != size {
        return Err(ImportError::InvalidFormat);
    }
    let sha256 = format!("{:x}", hash.finalize());
    if trusted.is_some_and(|digest| digest != sha256) {
        return Err(ImportError::HashMismatch);
    }
    output.sync_all()?;
    if cancelled() {
        return Err(ImportError::Cancelled);
    }
    Ok(StagedModel {
        temporary,
        sha256,
        bytes,
    })
}

impl StagedModel {
    pub fn open_verified(&self) -> Result<File, ImportError> {
        open_verified(&self.temporary.0, &self.sha256, || false)
    }
    pub fn commit(self, directory: &Path) -> Result<PathBuf, ImportError> {
        let destination = directory.join(format!("{}.gguf", self.sha256));
        // Hard link is atomic and refuses replacement of a known-good entry.
        match fs::hard_link(&self.temporary.0, &destination) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                open_verified(&destination, &self.sha256, || false)?;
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
    let mut file = regular_file(path)?;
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
