use local_inference_core::engine::{Engine, LoadSettings, Sampling};
use std::{
    fs::File,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PROMPT: &str =
    "<|im_start|>user\nCount from one to one hundred.<|im_end|>\n<|im_start|>assistant\n";
const TIMEOUT: Duration = Duration::from_secs(60);

fn load(settings: LoadSettings) -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let asset = |key: &str, default: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join(default))
    };
    let helper = asset("LIC_TEST_HELPER", "dist/engine/inference-helper");
    let model = File::open(asset("LIC_TEST_MODEL", "models/qwen.gguf")).unwrap();
    Engine::load_with(&helper, model, 17, &settings).unwrap()
}

fn reap(mut engine: Engine) {
    let pid = engine.process_id();
    engine.terminate();
    assert!(engine.next(Duration::from_secs(2)).is_err());
    // Signal zero only checks existence. This also catches zombie children.
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

struct Reply {
    bytes: Vec<u8>,
    reason: u8,
    tokens: u32,
    first_ms: u128,
    speed: f64,
}
fn run(engine: &mut Engine, request: u64, sampling: Sampling) -> Reply {
    let start = Instant::now();
    engine.generate_with(request, PROMPT, &sampling).unwrap();
    let mut sequence = 0;
    let mut text = Vec::new();
    let mut first = None;
    let mut last = Duration::ZERO;
    loop {
        let frame = engine.next(TIMEOUT).unwrap();
        assert_eq!(frame.request, request);
        match frame.op {
            4 => {
                sequence += 1;
                assert_eq!(frame.sequence, sequence);
                last = start.elapsed();
                first.get_or_insert(last);
                text.extend(frame.payload);
            }
            5 => {
                assert_eq!(frame.sequence, sequence);
                let prompt_count = u32::from_le_bytes(frame.payload[..4].try_into().unwrap());
                assert!(prompt_count > 0);
                assert!(prompt_count + sequence <= engine.loaded.context);
                text.extend(&frame.payload[5..]);
                let first = first.unwrap();
                let speed = if sequence > 1 {
                    (sequence - 1) as f64 / (last - first).as_secs_f64()
                } else {
                    0.
                };
                return Reply {
                    bytes: text,
                    reason: frame.payload[4],
                    tokens: sequence,
                    first_ms: first.as_millis(),
                    speed,
                };
            }
            _ => panic!("unexpected result: {:?}", frame.error()),
        }
    }
}

#[test]
#[ignore = "requires pinned real GGUF and compiled helper"]
fn real_cpu_stream_and_reap() {
    let mut engine = load(LoadSettings::default());
    assert_eq!(engine.loaded.backend, "CPU");
    let baseline = run(
        &mut engine,
        1,
        Sampling {
            max_tokens: 16,
            ..Default::default()
        },
    );
    assert_eq!((baseline.tokens, baseline.reason), (16, 0));
    let text = String::from_utf8(baseline.bytes).unwrap();
    // Use the deterministic output as a stop marker spanning several tokens.
    let marker: String = text.chars().take(9).collect();
    assert!(marker.len() > 5);
    let stopped = run(
        &mut engine,
        2,
        Sampling {
            stop: vec![marker.clone()],
            ..Default::default()
        },
    );
    assert!(stopped.bytes.is_empty());
    assert!(stopped.tokens > 1);
    assert_eq!(stopped.reason, 1);
    let partial = run(
        &mut engine,
        3,
        Sampling {
            max_tokens: 1,
            stop: vec![marker],
            ..Default::default()
        },
    );
    assert!(!partial.bytes.is_empty());
    assert!(text.as_bytes().starts_with(&partial.bytes));
    assert_eq!(partial.reason, 0);
    let random = Sampling {
        max_tokens: 12,
        temperature: 0.6,
        top_k: 20,
        repeat_penalty: 1.1,
        seed: 71,
        ..Default::default()
    };
    let a = run(&mut engine, 4, random.clone());
    let b = run(&mut engine, 5, random);
    assert_eq!(a.bytes, b.bytes);
    reap(engine);
}

#[test]
#[ignore = "requires pinned real GGUF and compiled helper"]
fn ten_real_load_generate_cancel_unload_cycles() {
    for cycle in 0..10 {
        let mut engine = load(LoadSettings::default());
        engine.generate(1, PROMPT).unwrap();
        let frame = engine.next(TIMEOUT).unwrap();
        assert_eq!((frame.op, frame.sequence), (4, 1));
        engine.cancellation().interrupt(1);
        loop {
            let frame = engine.next(TIMEOUT).unwrap();
            if frame.op == 5 {
                assert_eq!(frame.payload[4], 2);
                break;
            }
            assert_eq!(frame.op, 4);
        }
        let resumed = run(
            &mut engine,
            2,
            Sampling {
                max_tokens: 2,
                ..Default::default()
            },
        );
        assert_eq!(resumed.tokens, 2);
        reap(engine);
        println!("cycle={} resumed=true reaped=true", cycle + 1);
    }
}

#[test]
#[ignore = "requires Apple Silicon with Metal, pinned GGUF and compiled helper"]
fn compare_cpu_and_metal() {
    for backend in ["CPU", "Metal"] {
        for cycle in 1..=3 {
            let start = Instant::now();
            let mut engine = load(LoadSettings {
                backend: backend.into(),
                ..Default::default()
            });
            assert_eq!(engine.loaded.backend, backend);
            let active = &engine.loaded;
            assert_eq!(active.gpu_layers, if backend == "Metal" { 29 } else { 0 });
            println!(
                "device={} layers={} load_ms={}",
                active.device,
                active.gpu_layers,
                start.elapsed().as_millis()
            );
            // Prime the context after a fresh helper load before warm samples.
            for iteration in 0..=if cycle == 3 { 5 } else { 0 } {
                let r = run(
                    &mut engine,
                    iteration + 1,
                    Sampling {
                        max_tokens: 16,
                        ..Default::default()
                    },
                );
                assert_eq!((r.tokens, r.reason), (16, 0));
                assert!(!r.bytes.is_empty());
                if iteration > 0 {
                    println!(
                        "device={backend} warm={iteration} first_ms={} tokens_s={:.2}",
                        r.first_ms, r.speed
                    );
                }
            }
            reap(engine);
        }
    }
    let engine = load(LoadSettings {
        backend: "Metal".into(),
        gpu_layers: Some(5),
        threads: 2,
        context: 512,
    });
    assert_eq!(engine.loaded.gpu_layers, 5);
    assert_eq!(engine.loaded.threads, 2);
    reap(engine);
}
