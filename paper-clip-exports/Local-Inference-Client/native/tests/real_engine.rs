use local_inference_core::engine::Engine;
use std::{fs::File, path::Path, time::Duration};

#[test]
#[ignore = "requires pinned real GGUF and compiled helper"]
fn real_cpu_stream_and_reap() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let helper = std::env::var_os("LIC_TEST_HELPER")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("dist/engine/inference-helper"));
    let mut engine = Engine::load(
        &helper,
        File::open(std::env::var_os("LIC_TEST_MODEL").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("models/qwen.gguf")).canonicalize().unwrap()).unwrap(),
        17,
        2048,
    )
    .unwrap();
    engine
        .generate(
            1,
            "<|im_start|>user\nWhat is two plus two?<|im_end|>\n<|im_start|>assistant\n",
        )
        .unwrap();
    let mut sequence = 0;
    let mut text = Vec::new();
    loop {
        let frame = engine.next(Duration::from_secs(30)).unwrap();
        assert_eq!(frame.request, 1);
        match frame.op {
            4 => {
                sequence += 1;
                assert_eq!(frame.sequence, sequence);
                text.extend(frame.payload);
            }
            5 => {
                assert_eq!(frame.sequence, sequence);
                break;
            }
            _ => panic!("unexpected safe protocol result"),
        }
    }
    assert!(!String::from_utf8(text).unwrap().trim().is_empty());
    engine.terminate();
}

#[test]
#[ignore = "requires pinned real GGUF and compiled helper"]
fn ten_real_load_generate_cancel_unload_cycles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for cycle in 0..10 {
        let start = std::time::Instant::now();
        let mut engine = Engine::load(
            &std::env::var_os("LIC_TEST_HELPER").map(std::path::PathBuf::from).unwrap_or_else(||root.join("dist/engine/inference-helper")),
            File::open(std::env::var_os("LIC_TEST_MODEL").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("models/qwen.gguf")).canonicalize().unwrap()).unwrap(),
            cycle + 1,
            2048,
        )
        .unwrap();
        let load_ms = start.elapsed().as_millis();
        engine.generate(1,"<|im_start|>user\nCount from one to one hundred.<|im_end|>\n<|im_start|>assistant\n").unwrap();
        let frame = engine.next(Duration::from_secs(30)).unwrap();
        assert_eq!((frame.op, frame.sequence), (4, 1));
        engine.terminate(); // waits for OS process termination before next cycle
        assert!(engine.next(Duration::from_secs(2)).is_err());
        println!("cycle={} load_ms={} cancel_reaped=true", cycle + 1, load_ms);
    }
}
