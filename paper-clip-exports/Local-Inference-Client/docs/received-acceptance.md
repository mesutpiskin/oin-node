# Historical model source and distribution review

27 December 2026. Based on the TES-19 contract. The review did not authorize publication.

| Field | Verified publisher metadata |
|---|---|
| Official publisher/repository | Qwen/Qwen2.5-1.5B-Instruct-GGUF |
| Pinned revision | 91cad51170dc346986eccefdc2dd33a9da36ead9 |
| File and quantization | qwen2.5-1.5b-instruct-q4_k_m.gguf / Q4_K_M |
| Size | 1,117,320,736 bytes |
| LFS SHA-256 | 6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e |
| License | Apache-2.0. The LICENSE at the pinned revision returned HTTP 200. |
| Notice | Copyright 2024 Alibaba Cloud. The repository listing had no separate NOTICE. |

The reference file was identified by its [pinned download URL](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf). The original evidence used evidence/qwen-source.json from the [official API](https://huggingface.co/api/models/Qwen/Qwen2.5-1.5B-Instruct-GGUF?blobs=true), evidence/LICENSE and evidence/README.md at the same revision. This review did not download weights. Local file integrity and real inference still needed testing.

| Check | Acceptance or evidence | Status or owner at handoff |
|---|---|---|
| Source card | Publisher, revision, license, size, quantization, SHA and pinned URL | Metadata verified by TES-22 |
| File integrity | Match bytes and SHA after full download, check GGUF format | Untested, TES-23 and TES-24 |
| Acquisition safety | Temporary file and atomic registration. Wrong digest/format, interruption and full disk cause zero invalid activations and preserve a valid copy. | Untested, TES-23 and TES-24 |
| Local file | Warn and request explicit consent without reference digest. Never execute repository code. | Untested, TES-23 and TES-24 |
| Model license package | Preserve Apache 2.0 text, copyrights and notices. Describe modifications and whether weights ship with the app or are acquired by the user. | Source reviewed, package unchecked |
| Other components | Inventory Tauri, llama.cpp, WebView and dependency versions, licenses and third-party notices. | Architect and QA after package creation |
| Windows | Offline WebView2/MSI, package integrity and clean install | Untested |
| macOS | Signing, notarization, WKWebView and package integrity | Untested |
| Ubuntu | WebKitGTK/deb dependencies, integrity and offline installation | Untested |
| Publication | No authorization for this task | Unpublished |

Minimum memory and speed thresholds required the first real device data. Untested rows established no support claims. Distribution review required a complete package license inventory.

## Historical device acceptance matrix

TES-19 contract, 27 December 2026. All physical device rows remained untested at this review.

| ID | System | Memory | Processor path | Installation or check | Original result |
|---|---|---|---|---|---|
| W8 | Windows 11 x64 | 8 GB | CPU | Offline WebView2 / MSI | Untested |
| W16 | Windows 11 x64 | 16 GB | CPU | Offline WebView2 / MSI | Untested |
| MC8 | macOS arm64 | 8 GB unified | CPU | WKWebView / signed and notarized package | Untested |
| MC16 | macOS arm64 | 16 GB unified | CPU | WKWebView / signed and notarized package | Untested |
| MM8 | macOS arm64 | 8 GB unified | Metal | Visible CPU recovery on Metal error | Untested |
| MM16 | macOS arm64 | 16 GB unified | Metal | Visible CPU recovery on Metal error | Untested |
| U8 | Ubuntu 24.04 x64 | 8 GB | CPU | WebKitGTK / deb | Untested |
| U16 | Ubuntu 24.04 x64 | 16 GB | CPU | WebKitGTK / deb | Untested |

### Evidence originally requested for each row

- Clean offline install and reopen. Select a model, load, stream chat, stop, regenerate and unload while preserving the file. Sharing starts off and local chat uses zero listeners.
- Ten load/generate/cancel/unload cycles with zero late chunks and orphan processes. The app survives helper crash. Retry after low memory with shorter context or a smaller model.
- Zero outbound DNS/connection attempts outside acquisition. Across success, failure, cancellation and reopening, zero matches for synthetic content or secrets in logs, diagnostics, history and persistent caches.
- The API experiment depended on TES-20. A panel and separate client should receive verified GET 200 and POST 200 with nonempty choices[0].message.content from a real model. Record synthetic responses separately.
- Missing, wrong and stale keys receive 401 on both routes and reveal no model information. Deny LAN and unauthorized Origin under the historical contract. Closing stops generation and releases the port.
- GET lists no models when idle and one active ID when ready or busy. Check JSON and SSE, ordered delta.content, finish reason and exactly one normal [DONE]. A disconnect cancels generation. Errors remain distinguishable from success.
- Reject invalid fields/context with 400, wrong model with 404, a second generation with 429 and an unavailable engine with 503. Reject silent truncation and automatic download.
- Attach package integrity, third-party notices and model distribution rights to each device record.

### Original measurement protocol

Pin the Qwen file SHA and engine revision. Record OS, device/CPU/GPU, driver, total and free memory, threads, actual backend and fallback reason. Fix context at 2048. Record the predetermined prompt and sampling settings in the experiment report. Keep prompts and credentials out of diagnostics.

Record three cold process launches and five warm requests individually. Record OS file-cache conditions separately from process startup. Measure load-to-ready, acceptance-to-first-content, tokens generated after the first divided by elapsed time, and app/helper peak RAM/VRAM. Count unified memory once. Report which counters were included and their sampling interval.

| Device run | Load ms | First token ms | Subsequent tokens/s | Peak RAM/VRAM | Result/error |
|---|---|---|---|---|---|
| C1–C3 (separate processes) | Unmeasured | Unmeasured | Unmeasured | Unmeasured | Untested |
| H1–H5 (warm) | N/A | Unmeasured | Unmeasured | Unmeasured | Untested |

Report median and min–max for each metric separately for cold and warm groups. Keep failed runs in the denominator and mark failures or missing data. Performance acceptance and minimum memory/speed thresholds remained open pending device data.

TES-23 was to supply application/engine and package evidence. TES-24 was to produce independent QA measurements on real models and platforms. CUDA and Vulkan were proposed exclusions. No release was published.

## Historical integration handoff

27 December 2026. Direction 1b133080-c278-46fc-8639-9a6e3ee10f1a removed the shared-folder copy requirement. The task workspace and task document served as delivery. No release was published.

The original archive was to be unpacked at project root with the relative paths below. Paths beginning with evidence/ in its source card were relative to docs/. These digests identify original documents before translation.

| Relative path | Bytes | Local file SHA-256 |
|---|---|---|
| docs/model-source-and-distribution.md | 2670 | 7093d43947c02766b3520938b5636c7b18746adc864b788a125a5b4b212a862d |
| docs/device-acceptance-matrix.md | 4169 | ea3adbf9ea6efb7a5b86f36a2d02abafad7367db6ee5c92bbc2bdeba8e75c020 |
| docs/evidence/qwen-source.json | 8996 | ec315ffd6c90f089ec47c4033ff7d3bd7480cd5f6d8612898e828d072d637d4c |
| docs/evidence/LICENSE | 11343 | 832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e |
| docs/evidence/README.md | 4856 | 57c72d4010fb11a98fc8e62dc8ef112b23a7a7525b71e571ca978d35cb3b2eec |

The stored official API evidence matched the source card for revision, file, size and LFS SHA-256. The Apache 2.0 text was present. Eight device rows and the protocol were compared to TES-19. The review reused the earlier source verification without another download. The source card and evidence/README.md identified the official URLs.

At that point model integrity, real inference, physical-device tests and package distribution suitability remained unverified. The inventory digests refer to documentation files. TES-23 owned engine/acquisition/package evidence and TES-24 independent QA measurements. API work depended on TES-20, and minimum speed/memory thresholds awaited the first device data.
