//! Explicit network checks. Run a single quantization at a time on low disk space.
use local_inference_core::{
    backend::Backend,
    catalog,
    engine::{Engine, LoadSettings, Sampling},
};
use std::{fs, path::PathBuf, sync::Arc, time::Duration};

#[tokio::test]
#[ignore = "queries Hugging Face for both pinned repositories"]
async fn publisher_search() {
    let hits = catalog::search("Q8_0").await.unwrap();
    let hits = hits.as_array().unwrap();
    assert_eq!(hits.len(), 2);
    for hit in hits {
        let entry = catalog::find(hit["id"].as_str().unwrap()).unwrap();
        assert_eq!(hit["sha256"], entry.sha256);
        assert_eq!(hit["quantization"], "Q8_0");
        assert!(hit["downloads"].is_u64());
    }
}

struct TemporaryDirectory(PathBuf);
impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn download_and_run(id: &str) {
    let entry = catalog::find(id).unwrap();
    let dir = TemporaryDirectory(
        std::env::temp_dir().join(format!("oin-catalog-{}", rand::random::<u64>())),
    );
    fs::create_dir(&dir.0).unwrap();
    let helper = std::env::var_os("LIC_TEST_HELPER")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/engine/inference-helper")
        });
    assert!(helper.is_file());
    let backend = Backend::new(dir.0.clone(), helper.clone(), Arc::new(|_, _| {}));
    let generation = backend.snapshot()["generation"].as_u64().unwrap();
    backend.download(generation, id).unwrap();
    let state = backend.snapshot();
    assert_eq!(state["models"][0]["id"], entry.sha256);
    assert_eq!(
        state["models"][0]["name"],
        catalog::label(entry.sha256).unwrap()
    );
    let file = dir.0.join(format!("{}.gguf", entry.sha256));
    assert_eq!(fs::metadata(&file).unwrap().len(), entry.size);
    let target = std::env::var("OIN_DEVICE").unwrap_or_else(|_| "CPU".to_owned());
    let settings = LoadSettings {
        backend: target.clone(),
        ..Default::default()
    };
    let mut engine = Engine::load_with(
        &helper,
        fs::File::open(file).unwrap(),
        generation,
        &settings,
    )
    .unwrap();
    assert_eq!(engine.loaded.backend, target);
    let prompt = "<|im_start|>user\nCount from one to five.<|im_end|>\n<|im_start|>assistant\n";
    engine
        .generate_with(
            1,
            prompt,
            &Sampling {
                max_tokens: 16,
                ..Default::default()
            },
        )
        .unwrap();
    let mut output = Vec::new();
    loop {
        let frame = engine.next(Duration::from_secs(60)).unwrap();
        assert_eq!(frame.request, 1);
        match frame.op {
            4 => output.extend(frame.payload),
            5 => {
                assert!(frame.payload[4] <= 1);
                output.extend(&frame.payload[5..]);
                break;
            }
            _ => panic!("unexpected result: {:?}", frame.error()),
        }
    }
    let text = String::from_utf8_lossy(&output);
    assert!(!text.trim().is_empty());
    assert!(!text.contains("<|im_end|>"));
    engine.terminate();
}

#[test]
#[ignore = "downloads 386 MB and runs SmolLM2 with the prepared helper"]
fn smollm2_q8() {
    download_and_run("smollm2-360m-instruct-q8-0");
}

#[test]
#[ignore = "downloads 1.90 GB and runs Qwen with the prepared helper"]
fn qwen_q8() {
    download_and_run("qwen2.5-1.5b-instruct-q8-0");
}

#[test]
fn blocked_ids_cannot_stage_a_download() {
    use std::sync::atomic::AtomicBool;
    let path = std::env::temp_dir().join(format!("oin-catalog-reject-{}", rand::random::<u64>()));
    for id in [
        "",
        "../unlisted",
        "https://huggingface.co/unlisted/model.gguf",
    ] {
        let result = local_inference_core::acquisition::download_by_id(
            id,
            &path,
            &AtomicBool::new(false),
            |_| panic!("unexpected transfer"),
        );
        assert!(matches!(result, Err("UNAVAILABLE")));
        assert!(!path.exists());
    }
}

#[test]
#[ignore = "downloads and verifies the publisher file before real inference"]
fn expanded_qwen2_5_0_5b_instruct_q4_k_m() {
    download_and_run("qwen2.5-0.5b-instruct-q4-k-m");
}

#[test]
#[ignore = "downloads and verifies the publisher file before real inference"]
fn expanded_smollm2_1_7b_instruct_q4_k_m() {
    download_and_run("smollm2-1.7b-instruct-q4-k-m");
}

#[test]
#[ignore = "downloads and verifies the publisher file before real inference"]
fn expanded_qwen2_5_1_5b_instruct_q5_k_m() {
    download_and_run("qwen2.5-1.5b-instruct-q5-k-m");
}

#[test]
#[ignore = "downloads and verifies the publisher file before real inference"]
fn expanded_qwen2_5_1_5b_instruct_q6_k() {
    download_and_run("qwen2.5-1.5b-instruct-q6-k");
}
