# OIN inference helper


The application uses the llama.cpp C ABI from commit `7b923e60af99239b876f33c192b736623ab573cf` (b13368). The build script verifies the source archive and Apple Silicon release archive. This helper uses the Qwen2 architecture and a ChatML prompt assembled by the native backend. The reference model is Qwen2.5 1.5B Instruct Q4_K_M. Other local GGUF files require compatible metadata and tokenization. Architecture alone does not establish instruction-following quality.

## Process boundary

The native backend hashes an open read-only descriptor and passes it as fd 3. The helper uses stdin/stdout for requests and responses, plus one private Unix datagram socket at fd 4 for cancellation. It receives no model path, credentials, URL or listening port. Process separation limits the impact of a helper crash. It does not impose a filesystem or network sandbox.

CPU selection gives llama.cpp an empty GPU device list and disables operation and KV offload. Metal selection supplies only `MTL0`. A Metal load must produce a matching layer allocation report from the pinned runtime. CPU fallback requires an explicit new load. The reported count includes the output layer when offloaded. It describes placement and does not quantify GPU utilization. Other llama.cpp logs are discarded.

## Framing

Each stdin/stdout frame starts with a 32-byte little-endian header. Fields are version u32 (1), opcode u32, generation u64, request u64, sequence u32 and payload length u32. Payloads are bounded to 65,536 bytes. A parent and helper from the same build must be used together.

| Opcode | Payload |
| --- | --- |
| 1 Init | Context budget (128–8192), threads (1–64) and GPU layers as u32. Zero selects CPU and u32::MAX selects full Metal offload. |
| 2 Ready | JSON with the backend, device, context budget, CPU threads, allocated GPU layers and available layers. The context budget is enforced even if the runtime rounds its internal allocation upward. |
| 3 Generate | Output limit u32, temperature f32, top-p f32, top-k u32, seed u32, repeat penalty f32, marker count u32, length-prefixed markers (u32 byte lengths), then the rendered UTF-8 prompt. |
| 4 Token | Raw token bytes with sequence starting at one. May be empty while a stop marker could still match. The parent joins split UTF-8 before delivering text. |
| 5 Done | Prompt token count u32, finish reason u8 (0 length, 1 stop, 2 cancelled), then any pending unmatched stop prefix. The frame sequence is the sampled output count excluding end-of-generation tokens. |
| 6 Error | Fixed error code, never the raw prompt or library diagnostic. A context overflow leaves the loaded model available. |

Each generation resets the KV cache and sampler. A zero temperature selects greedy sampling. A nonzero temperature enables top-k, top-p, temperature and seeded distribution sampling. The repetition penalty covers up to 64 recently generated tokens. Context validation counts the full formatted prompt plus the requested output budget before decoding.

Cancellation immediately suppresses further native token events. The parent sends the internal request number as a little-endian u64 on fd 4. The helper checks it between prompt batches and generated tokens. A late datagram for another request is ignored. After a five-second cancellation timeout the parent terminates the process and the model must be reloaded.

## Local experiments

From the client directory, run `bash scripts/prepare-helper-macos.sh`. Set `LIC_TEST_MODEL` to the pinned model and optionally set `LIC_TEST_HELPER` to an extracted package helper. Then run

```sh
cargo test --locked --manifest-path native/Cargo.toml --test real_engine -- --ignored --nocapture --test-threads=1
cargo test --locked --manifest-path native/Cargo.toml --test real_backend -- --ignored --test-threads=1
```

The comparison test creates three fresh helpers per backend, primes each with one request, and measures five more requests on the third helper. Load timing starts when opening the already acquired model and excludes the application's separate integrity check. Operating system caches remain enabled. The test reports first-token delay in milliseconds and tokens per second after the first token. The lifecycle test checks for process disappearance using signal zero after each of ten cancellation, reuse and unload cycles. These tests require local model weights and a Metal-capable Mac for the GPU comparison.
