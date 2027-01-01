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

use serde::{Deserialize, Serialize};
use std::os::unix::net::UnixDatagram;

pub const MAX_CONTEXT: u32 = 8192;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct LoadSettings {
    pub backend: String,
    pub context: u32,
    pub threads: u32,
    pub gpu_layers: Option<u32>,
}

impl Default for LoadSettings {
    fn default() -> Self {
        Self {
            backend: "CPU".into(),
            context: 2048,
            threads: 4,
            gpu_layers: None,
        }
    }
}

impl LoadSettings {
    pub fn validate(&self) -> Result<(), EngineError> {
        let valid_target = match self.backend.as_str() {
            "CPU" => self.gpu_layers.is_none_or(|n| n == 0),
            "Metal" => self.gpu_layers.is_none_or(|n| (1..=256).contains(&n)),
            _ => false,
        };
        if valid_target
            && (128..=MAX_CONTEXT).contains(&self.context)
            && (1..=64).contains(&self.threads)
        {
            Ok(())
        } else {
            Err(EngineError::Rejected("INVALID_SETTINGS"))
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Sampling {
    pub max_tokens: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub min_p: f32,
    pub json_object: bool,
    pub top_k: u32,
    pub seed: u32,
    pub repeat_penalty: f32,
    pub stop: Vec<String>,
}

impl Default for Sampling {
    fn default() -> Self {
        Self {
            max_tokens: 64,
            temperature: 0.,
            top_p: 0.95,
            min_p: 0.,
            json_object: false,
            top_k: 40,
            seed: 42,
            repeat_penalty: 1.,
            stop: Vec::new(),
        }
    }
}

impl Sampling {
    pub fn validate(&self) -> Result<(), EngineError> {
        if (1..=2048).contains(&self.max_tokens)
            && (0.0..=2.0).contains(&self.temperature)
            && self.top_p > 0.0
            && self.top_p <= 1.0
            && (0.0..=1.0).contains(&self.min_p)
            && (!self.json_object || self.stop.is_empty())
            && self.top_k <= 200
            && self.seed != u32::MAX
            && (0.1..=2.0).contains(&self.repeat_penalty)
            && self.stop.len() <= 4
            && self.stop.iter().all(|s| (1..=128).contains(&s.len()))
        {
            Ok(())
        } else {
            Err(EngineError::Rejected("INVALID_SETTINGS"))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loaded {
    pub backend: String,
    pub context: u32,
    pub threads: u32,
    pub gpu_layers: u32,
    pub max_gpu_layers: u32,
    pub device: String,
}

pub const MAX_PAYLOAD: usize = 65536;
#[derive(Debug)]
pub enum EngineError {
    Unavailable,
    InvalidFrame,
    Timeout,
    Crashed,
    Rejected(&'static str),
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
    pub loaded: Loaded,
    pub peak_memory_bytes: Option<u64>,
    pub(crate) prompt_tokens: Option<u32>,
    pub(crate) stop_index: Option<usize>,
    input: ChildStdin,
    output: Receiver<Result<Frame, EngineError>>,
    generation: u64,
    terminated: Arc<AtomicBool>,
    control: Arc<UnixDatagram>,
}
#[derive(Clone)]
pub struct Cancellation {
    child: Arc<Mutex<Child>>,
    terminated: Arc<AtomicBool>,
    control: Arc<UnixDatagram>,
}
impl EngineError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Rejected(code) => code,
            Self::Unavailable => "UNAVAILABLE",
            Self::Timeout => "TIMEOUT",
            _ => "ENGINE_CRASH",
        }
    }
}

impl Frame {
    pub fn error(&self) -> EngineError {
        match self.payload.as_slice() {
            b"INVALID_SETTINGS" => EngineError::Rejected("INVALID_SETTINGS"),
            b"INVALID_FORMAT" => EngineError::Rejected("INVALID_FORMAT"),
            b"METAL_UNAVAILABLE" => EngineError::Rejected("METAL_UNAVAILABLE"),
            b"OUT_OF_MEMORY" => EngineError::Rejected("OUT_OF_MEMORY"),
            b"CONTEXT_LIMIT" => EngineError::Rejected("CONTEXT_LIMIT"),
            b"UNSUPPORTED_MODEL" => EngineError::Rejected("UNSUPPORTED_MODEL"),
            _ => EngineError::Crashed,
        }
    }
}

impl Cancellation {
    pub fn interrupt(&self, request: u64) {
        if self.control.send(&request.to_le_bytes()).is_err() {
            self.cancel();
        }
    }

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
        Self::load_with(
            executable,
            model,
            generation,
            &LoadSettings {
                context,
                ..Default::default()
            },
        )
    }
    pub fn load_with(
        executable: &Path,
        model: File,
        generation: u64,
        settings: &LoadSettings,
    ) -> Result<Self, EngineError> {
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        settings.validate()?;
        let (control, child_control) =
            UnixDatagram::pair().map_err(|_| EngineError::Unavailable)?;
        control
            .set_nonblocking(true)
            .map_err(|_| EngineError::Unavailable)?;
        // Model was opened first. If stdin/out were closed, fd 3 can be the socket.
        let child_control = if child_control.as_raw_fd() == 3 {
            child_control
                .try_clone()
                .map_err(|_| EngineError::Unavailable)?
        } else {
            child_control
        };
        let sock = child_control.as_raw_fd();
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
                if (sock != 4 && libc::dup2(sock, 4) == -1)
                    || libc::fcntl(4, libc::F_SETFD, 0) == -1
                {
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
            peak_memory_bytes: None,
            prompt_tokens: None,
            stop_index: None,
            loaded: Loaded {
                backend: String::new(),
                device: String::new(),
                context: 0,
                threads: 0,
                gpu_layers: 0,
                max_gpu_layers: 0,
            },
            control: Arc::new(control),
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
            payload: [
                settings.context,
                settings.threads,
                if settings.backend == "CPU" {
                    0
                } else {
                    settings.gpu_layers.unwrap_or(u32::MAX)
                },
            ]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect(),
        }
        .write(&mut engine.input)?;
        let ready = engine.next(Duration::from_secs(60))?;
        if ready.op == 6 {
            return Err(ready.error());
        }
        if ready.op != 2 || ready.request != 0 || ready.sequence != 0 {
            return Err(EngineError::InvalidFrame);
        }
        engine.loaded =
            serde_json::from_slice(&ready.payload).map_err(|_| EngineError::InvalidFrame)?;
        let active = &engine.loaded;
        if active.context != settings.context
            || active.threads != settings.threads
            || active.backend != settings.backend
            || settings.gpu_layers.is_some_and(|n| n != active.gpu_layers)
            || (active.gpu_layers == 0) != (settings.backend == "CPU")
        {
            return Err(EngineError::InvalidFrame);
        }
        Ok(engine)
    }
    pub fn generate(&mut self, request: u64, prompt: &str) -> Result<(), EngineError> {
        self.generate_with(request, prompt, &Sampling::default())
    }
    pub fn generate_with(
        &mut self,
        request: u64,
        prompt: &str,
        sampling: &Sampling,
    ) -> Result<(), EngineError> {
        sampling.validate()?;
        if prompt.len() > 60000 {
            return Err(EngineError::Rejected("CONTEXT_LIMIT"));
        }
        let mut payload: Vec<u8> = [
            sampling.max_tokens,
            sampling.temperature.to_bits(),
            sampling.top_p.to_bits(),
            sampling.top_k,
            sampling.seed,
            sampling.repeat_penalty.to_bits(),
            sampling.stop.len() as u32,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        // Separate opcode keeps an old helper from interpreting flags as prompt bytes.
        let extended = sampling.min_p != 0. || sampling.json_object;
        if extended {
            payload.extend(sampling.min_p.to_le_bytes());
            payload.extend(u32::from(sampling.json_object).to_le_bytes());
        }
        self.prompt_tokens = None;
        self.stop_index = None;
        for marker in &sampling.stop {
            payload.extend((marker.len() as u32).to_le_bytes());
            payload.extend(marker.as_bytes());
        }
        payload.extend(prompt.as_bytes());
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        if request == 0 {
            return Err(EngineError::InvalidFrame);
        }
        // Pipe writes run on this owner thread; UI must use a worker and enforce
        // its command deadline by terminating the helper, never block WebView.
        Frame {
            op: if extended { 9 } else { 3 },
            generation: self.generation,
            request,
            sequence: 0,
            payload,
        }
        .write(&mut self.input)
    }
    pub fn next(&mut self, timeout: Duration) -> Result<Frame, EngineError> {
        let start = std::time::Instant::now();
        let mut report = self.receive(timeout)?;
        if report.op == 8 {
            let count = u32::from_le_bytes(
                report
                    .payload
                    .try_into()
                    .map_err(|_| EngineError::InvalidFrame)?,
            );
            if report.request == 0
                || report.sequence != 0
                || self.prompt_tokens.is_some()
                || !(1..=self.loaded.context).contains(&count)
            {
                return Err(EngineError::InvalidFrame);
            }
            self.prompt_tokens = Some(count);
            let request = report.request;
            report = self.receive(timeout.saturating_sub(start.elapsed()))?;
            if report.request != request || report.op == 8 {
                return Err(EngineError::InvalidFrame);
            }
        }
        if report.op != 7 {
            return Ok(report);
        }
        // One optional peak RSS report immediately precedes a terminal frame.
        let bytes = u64::from_le_bytes(
            report
                .payload
                .try_into()
                .map_err(|_| EngineError::InvalidFrame)?,
        );
        let terminal = self.receive(timeout.saturating_sub(start.elapsed()))?;
        if !matches!(terminal.op, 2 | 5 | 6)
            || report.request != terminal.request
            || report.sequence != terminal.sequence
            || bytes == 0
            || self.peak_memory_bytes.is_some_and(|old| bytes < old)
        {
            return Err(EngineError::InvalidFrame);
        }
        self.peak_memory_bytes = Some(bytes);
        Ok(terminal)
    }
    fn receive(&mut self, timeout: Duration) -> Result<Frame, EngineError> {
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        let mut f = self
            .output
            .recv_timeout(timeout)
            .map_err(|_| EngineError::Timeout)??;
        if self.terminated.load(Ordering::SeqCst) {
            return Err(EngineError::Crashed);
        }
        if f.generation != self.generation {
            return Err(EngineError::InvalidFrame);
        }
        // Normalize a matched stop marker to the existing public "stop" reason.
        if f.op == 5 && f.payload.len() >= 5 && (3..=6).contains(&f.payload[4]) {
            self.stop_index = Some(usize::from(f.payload[4] - 3));
            f.payload[4] = 1;
        }
        Ok(f)
    }
    pub fn process_id(&self) -> u32 {
        self.child.lock().unwrap().id()
    }
    pub fn terminate(&mut self) {
        self.cancellation().cancel();
    }
    pub fn cancellation(&self) -> Cancellation {
        Cancellation {
            control: self.control.clone(),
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
    fn validate_settings_before_sending_to_helper() {
        use serde_json::json;
        for invalid in [
            json!({"threads":0}),
            json!({"threads":65}),
            json!({"context":127}),
            json!({"context":8193}),
            json!({"backend":"Metal","gpuLayers":0}),
            json!({"backend":"CPU","gpuLayers":1}),
            json!({"backend":"other"}),
        ] {
            assert!(serde_json::from_value::<LoadSettings>(invalid)
                .unwrap()
                .validate()
                .is_err());
        }
        for invalid in [
            json!({"maxTokens":0}),
            json!({"maxTokens":2049}),
            json!({"topK":201}),
            json!({"topP":0.0}),
            json!({"minP":-0.1}),
            json!({"minP":1.1}),
            json!({"jsonObject":true,"stop":["}"]}),
            json!({"temperature":2.1}),
            json!({"repeatPenalty":0.0}),
            json!({"seed":u32::MAX}),
            json!({"stop":[""]}),
            json!({"stop":["a","b","c","d","e"]}),
            json!({"stop":["é".repeat(65)]}),
        ] {
            assert!(serde_json::from_value::<Sampling>(invalid)
                .unwrap()
                .validate()
                .is_err());
        }
        assert!(serde_json::from_value::<Sampling>(json!({"max_tokens":42})).is_err());
        assert!(Sampling {
            temperature: f32::NAN,
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Sampling::default().validate().is_ok());
        assert!(LoadSettings::default().validate().is_ok());
    }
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
