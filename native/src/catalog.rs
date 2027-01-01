//! Only pinned publisher files can become download targets. Live search adds
//! repository availability and download counts, never a URL or a digest.
use crate::acquisition;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};

pub struct Model {
    pub id: &'static str,
    name: &'static str,
    repository: &'static str,
    revision: &'static str,
    license: &'static str,
    filename: &'static str,
    quantization: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

impl Model {
    pub(crate) fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repository, self.revision, self.filename
        )
    }
    fn metadata(&self) -> Value {
        json!({
            "id":self.id, "name":self.name, "source":"Hugging Face",
            "publisher":self.repository.split('/').next(), "repository":self.repository,
            "revision":self.revision, "license":self.license, "size":self.size,
            "quantization":self.quantization, "sha256":self.sha256,
        })
    }
    fn matches(&self, query: &str) -> bool {
        let text = format!(
            "{} {} {} {}",
            self.name, self.repository, self.id, self.quantization
        )
        .to_ascii_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }
}

const QWEN: Model = Model {
    id: acquisition::ID,
    name: "Qwen2.5 1.5B Instruct",
    repository: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
    revision: acquisition::REVISION,
    license: "Apache-2.0",
    filename: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
    quantization: "Q4_K_M",
    sha256: acquisition::SHA256,
    size: acquisition::SIZE,
};
static MODELS: &[Model] = &[
    QWEN,
    Model {
        id: "qwen2.5-1.5b-instruct-q5-k-m",
        filename: "qwen2.5-1.5b-instruct-q5_k_m.gguf",
        quantization: "Q5_K_M",
        sha256: "b46661073c18e5b56a41fa320975f866a00def1ff08feef4718e013258896f8c",
        size: 1285494304,
        ..QWEN
    },
    Model {
        id: "qwen2.5-1.5b-instruct-q6-k",
        filename: "qwen2.5-1.5b-instruct-q6_k.gguf",
        quantization: "Q6_K",
        sha256: "e16d94f3b1eb243f6f6be9eee51090ef5dfd741324394fd5b6e0e425c33df5c7",
        size: 1464178720,
        ..QWEN
    },
    Model {
        id: "qwen2.5-1.5b-instruct-q8-0",
        filename: "qwen2.5-1.5b-instruct-q8_0.gguf",
        quantization: "Q8_0",
        sha256: "d7efb072e7724d25048a4fda0a3e10b04bdef5d06b1403a1c93bd9f1240a63c8",
        size: 1894532128,
        ..QWEN
    },
    Model {
        id: "smollm2-360m-instruct-q8-0",
        name: "SmolLM2 360M Instruct",
        repository: "HuggingFaceTB/SmolLM2-360M-Instruct-GGUF",
        license: "Apache-2.0",
        revision: "593b5a2e04c8f3e4ee880263f93e0bd2901ad47f",
        filename: "smollm2-360m-instruct-q8_0.gguf",
        quantization: "Q8_0",
        sha256: "48ab3034d0dd401fbc721eb1df3217902fee7dab9078992d66431f09b7750201",
        size: 386404992,
    },
    Model {
        id: "qwen2.5-0.5b-instruct-q4-k-m",
        name: "Qwen2.5 0.5B Instruct",
        repository: "Qwen/Qwen2.5-0.5B-Instruct-GGUF",
        revision: "9217f5db79a29953eb74d5343926648285ec7e67",
        license: "Apache-2.0",
        filename: "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        quantization: "Q4_K_M",
        sha256: "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db",
        size: 491400032,
    },
    Model {
        id: "smollm2-1.7b-instruct-q4-k-m",
        name: "SmolLM2 1.7B Instruct",
        repository: "HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF",
        revision: "2d4a76a30b4af41ecd395c35725ac11688d4cfe4",
        license: "Apache-2.0",
        filename: "smollm2-1.7b-instruct-q4_k_m.gguf",
        quantization: "Q4_K_M",
        sha256: "decd2598bc2c8ed08c19adc3c8fdd461ee19ed5708679d1c54ef54a5a30d4f33",
        size: 1055609536,
    },
];
pub fn find(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

pub fn label(digest: &str) -> Option<String> {
    MODELS
        .iter()
        .find(|model| model.sha256 == digest)
        .map(|model| format!("{} · {}", model.name, model.quantization))
}

pub(crate) fn offline() -> Value {
    Value::Array(MODELS.iter().map(Model::metadata).collect())
}

#[derive(Deserialize)]
struct Hit {
    id: String,
    downloads: u64,
}

async fn lookup(client: &reqwest::Client, repository: &str) -> Result<Option<u64>, &'static str> {
    let mut response = client
        .get("https://huggingface.co/api/models")
        .query(&[
            ("search", repository),
            ("limit", "10"),
            ("expand[]", "downloads"),
        ])
        .send()
        .await
        .map_err(|_| "UNAVAILABLE")?;
    if !response.status().is_success() {
        return Err("UNAVAILABLE");
    }
    let mut data = Vec::new();
    while let Some(bytes) = response.chunk().await.map_err(|_| "UNAVAILABLE")? {
        if data.len() + bytes.len() > 65536 {
            return Err("UNAVAILABLE");
        }
        data.extend_from_slice(&bytes);
    }
    let hits: Vec<Hit> = serde_json::from_slice(&data).map_err(|_| "UNAVAILABLE")?;
    Ok(hits
        .into_iter()
        .find(|hit| hit.id == repository)
        .map(|hit| hit.downloads))
}

/// Only send a curated repository name to Hugging Face, not free-form search text.
pub async fn search(query: &str) -> Result<Value, &'static str> {
    let query = query.trim();
    if query.is_empty() || query.chars().count() > 80 {
        return Err("INVALID_SETTINGS");
    }
    let query = query.to_ascii_lowercase();
    let client = reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "UNAVAILABLE")?;
    let mut counts = HashMap::new();
    let mut results = Vec::new();
    for model in MODELS.iter().filter(|model| model.matches(&query)) {
        let count = match counts.get(model.repository) {
            Some(count) => *count,
            None => {
                let count = lookup(&client, model.repository).await?;
                counts.insert(model.repository, count);
                count
            }
        };
        if let Some(count) = count {
            let mut data = model.metadata();
            data["downloads"] = json!(count);
            results.push(data);
        }
    }
    Ok(Value::Array(results))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_ids_quantizations_and_digests_are_distinct() {
        assert_eq!(QWEN.url(), acquisition::URL);
        for item in MODELS {
            assert_eq!(find(item.id).unwrap().sha256, item.sha256);
            assert_eq!(
                label(item.sha256).unwrap(),
                format!("{} · {}", item.name, item.quantization)
            );
            assert_eq!(item.sha256.len(), 64);
            assert_eq!(item.revision.len(), 40);
            assert!(item
                .sha256
                .bytes()
                .chain(item.revision.bytes())
                .all(|b| b.is_ascii_hexdigit()));
            assert!(item.size > 0);
        }
        assert_eq!(MODELS.iter().filter(|m| m.matches("qwen q8")).count(), 1);
        assert_eq!(MODELS.iter().filter(|m| m.matches("q8_0")).count(), 2);
        assert!(find("https://example.org/other.gguf").is_none());
        assert!(label("unknown digest").is_none());
    }

    #[tokio::test]
    async fn bad_queries_never_trigger_remote_search() {
        assert_eq!(search("   ").await, Err("INVALID_SETTINGS"));
        assert_eq!(search(&"x".repeat(81)).await, Err("INVALID_SETTINGS"));
        assert_eq!(search("untrusted.example").await, Ok(json!([])));
    }
}
