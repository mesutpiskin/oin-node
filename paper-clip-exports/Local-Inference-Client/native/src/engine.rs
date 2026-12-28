use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc, Mutex,
    },
    time::Duration,
};

pub const MAX_PAYLOAD: usize = 65536;
#[derive(Debug)]
pub enum EngineError {
    Unavailable,
    InvalidFrame,
    Timeout,
    Crashed,
}
#[derive(Debug)]
pub struct Frame {
    pub op: u32,
    pub generation: u64,
    pub request: u64,
    pub sequence: u32,
    pub payload: Vec<u8>,
}
impl Frame {
    pub fn read(reader: &mut impl Read) -> Result<Self, EngineError> {
        let mut h = [0u8; 32];
        reader
            .read_exact(&mut h)
            .map_err(|_| EngineError::Crashed)?;
        let u32at = |i| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
        let u64at = |i| u64::from_le_bytes(h[i..i + 8].try_into().unwrap());
        let n = u32at(28) as usize;
        if u32at(0) != 1 || n > MAX_PAYLOAD {
            return Err(EngineError::InvalidFrame);
        }
        let mut payload = vec![0; n];
        reader
            .read_exact(&mut payload)
            .map_err(|_| EngineError::Crashed)?;
        Ok(Self {
            op: u32at(4),
            generation: u64at(8),
            request: u64at(16),
            sequence: u32at(24),
            payload,
        })
    }
    pub fn write(&self, writer: &mut impl Write) -> Result<(), EngineError> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err(EngineError::InvalidFrame);
        }
        let mut h = Vec::with_capacity(32 + self.payload.len());
        h.extend(1u32.to_le_bytes());
        h.extend(self.op.to_le_bytes());
        h.extend(self.generation.to_le_bytes());
        h.extend(self.request.to_le_bytes());
        h.extend(self.sequence.to_le_bytes());
        h.extend((self.payload.len() as u32).to_le_bytes());
        h.extend(&self.payload);
        writer
            .write_all(&h)
            .and_then(|_| writer.flush())
            .map_err(|_| EngineError::Crashed)
    }
}

/// Lifecycle owner. Drop always terminates and reaps the helper.
pub struct Engine {
    child: Arc<Mutex<Child>>,
    input: ChildStdin,
    output: Receiver<Result<Frame, EngineError>>,
    generation: u64,
    terminated: Arc<AtomicBool>,
}
#[derive(Clone)]
pub struct Cancellation {
    child: Arc<Mutex<Child>>,
    terminated: Arc<AtomicBool>,
}
impl Cancellation {
    pub fn cancel(&self) {
        self.terminated.store(true, Ordering::SeqCst);
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}
impl Engine {
    #[cfg(unix)]
    pub fn load(
        executable: &Path,
        model: File,
        generation: u64,
        context: u32,
    ) -> Result<Self, EngineError> {
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        if !(128..=2048).contains(&context) {
            return Err(EngineError::InvalidFrame);
        }
        let fd = model.as_raw_fd();
        let mut command = Command::new(executable);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env_clear();
        // Only async-signal-safe descriptor operations in the child before exec.
        unsafe {
            command.pre_exec(move || {
                if fd != 3 && libc::dup2(fd, 3) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::fcntl(3, libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(|_| EngineError::Unavailable)?;
        let input = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(16);
        std::thread::spawn(move || loop {
            let result = Frame::read(&mut stdout);
            let failed = result.is_err();
            if tx.send(result).is_err() || failed {
                break;
            }
        });
        let mut engine = Self {
            child: Arc::new(Mutex::new(child)),
            input,
            output: rx,
            generation,
            terminated: Arc::new(AtomicBool::new(false)),
        };
        Frame {
            op: 1,
            generation,
            request: 0,
            sequence: 0,
            payload: context.to_le_bytes().to_vec(),
        }
        .write(&mut engine.input)?;
        let ready = engine.next(Duration::from_secs(60))?;
        if ready.op != 2 || ready.request != 0 || ready.sequence != 0 || !ready.payload.is_empty() {
            return Err(EngineError::InvalidFrame);
        }
        Ok(engine)
    }
    pub fn generate(&mut self, request: u64, prompt: &str) -> Result<(), EngineError> {
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        if request == 0 {
            return Err(EngineError::InvalidFrame);
        }
        // Pipe writes run on this owner thread; UI must use a worker and enforce
        // its command deadline by terminating the helper, never block WebView.
        Frame {
            op: 3,
            generation: self.generation,
            request,
            sequence: 0,
            payload: prompt.as_bytes().to_vec(),
        }
        .write(&mut self.input)
    }
    pub fn next(&mut self, timeout: Duration) -> Result<Frame, EngineError> {
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        let f = self
            .output
            .recv_timeout(timeout)
            .map_err(|_| EngineError::Timeout)??;
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        if f.generation != self.generation {
            return Err(EngineError::InvalidFrame);
        }
        Ok(f)
    }
    pub fn terminate(&mut self) {
        self.cancellation().cancel();
    }
    pub fn cancellation(&self) -> Cancellation {
        Cancellation {
            child: self.child.clone(),
            terminated: self.terminated.clone(),
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_or_truncated_frames_never_allocate_payload() {
        let mut h = [0u8; 32];
        h[..4].copy_from_slice(&1u32.to_le_bytes());
        h[28..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            Frame::read(&mut &h[..]),
            Err(EngineError::InvalidFrame)
        ));
        assert!(matches!(
            Frame::read(&mut &h[..8]),
            Err(EngineError::Crashed)
        ));
    }
    #[test]
    fn roundtrip_preserves_session_identity() {
        let f = Frame {
            op: 4,
            generation: 123,
            request: 456,
            sequence: 7,
            payload: vec![0, 255],
        };
        let mut b = Vec::new();
        f.write(&mut b).unwrap();
        let parsed = Frame::read(&mut &b[..]).unwrap();
        assert_eq!(
            (parsed.generation, parsed.request, parsed.sequence),
            (123, 456, 7)
        );
        assert_eq!(parsed.payload, f.payload);
    }
}
