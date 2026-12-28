# OIN Node · Technical audit of the exported prototype

28 December 2026 · Historical review and proposed plan. Observations, paths, line numbers and open questions below refer to the export at audit time. See [project memory](MEMORY.md) for subsequent decisions and verification.

**Conclusion.** The local CPU prototype can serve as a development base. Three blockers affect product acceptance. The API screen advertises an unavailable service, the UI prevents download cancellation, and the screen can disagree with the actual state after an error.

## Review scope

The document inspected was PROJECT_HANDOFF.md in the local Paperclip export. Code paths below are relative to [Local-Inference-Client](paper-clip-exports/Local-Inference-Client/). The audit produced [evidence](audit-evidence/). The export's own evidence/ directory contained earlier work.

- The source had no Git parent directory. Branch, HEAD, remote and history could not be determined. The snapshot included 87 files counting .gitignore. The [file digests](audit-evidence/source.sha256) identify it. Two TES-23 archive inputs were absent, so their identity with the §3 digests could not be verified. Paperclip task statuses, stop time, quota, final attachments and equivalence with the live folder could not be established from code.
- The goals and platforms in handoff §1 and §5–9 awaited approval. The snapshot contained a local client. No implementation of network participation, distributed jobs, payments or training was visible. The audit excluded those from missing MVP work.
- A link index existed for TES-1–18. Research documents and pilot results were absent. TES-19/23/24 statuses lacked independent verification. docs/qa-handoff.md and docs/received-acceptance.md described plans. The export contained neither qa/ nor an independent product acceptance report.

## Build and test evidence

**P0 · Missing src-tauri/icons/icon.png.** The Command Line Tools SDK was available on macOS 27.3.1 arm64, and the earlier SDK error did not recur. With a prepared helper, the [as-delivered build](audit-evidence/desktop.txt) stopped inside generate_context! at src-tauri/src/main.rs:209. A temporary copy using litexl32x32.png from the ico 0.6.0 tests under the expected name passed the [diagnostic debug build](audit-evidence/diagnostic.txt). The icon stayed outside the project. The audit did not launch the app or test the WebView or package.

Node 24.22.3 ran with its default OpenSSL. Cargo was initially absent. The auditor prepared minimal Rust 1.101.0 with Clippy, CARGO_HOME, RUSTUP_HOME and the target in temporary storage and worked on a source copy. All 87 source digests matched at the end. Temporary paths were shortened in the [exit statuses](audit-evidence/results.txt) and logs.

| Command or experiment | Result |
|---|---|
| node --test ui/*.test.mjs | [10 passed](audit-evidence/ui.txt) |
| cargo test --locked --manifest-path native/Cargo.toml | [8 passed, 4 ignored](audit-evidence/native.txt) |
| cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings | [Passed](audit-evidence/lint.txt) |
| cargo test --locked --manifest-path secure/Cargo.toml | [5 passed](audit-evidence/secure.txt) |
| bash scripts/prepare-helper-macos.sh | [Missing dylib on first attempt](audit-evidence/helper.txt). Exit 0 after preparing §3 source commit 7b923e60af99239b876f33c192b736623ab573cf and [b13368](audit-evidence/asset.txt). |
| real_acquisition --ignored | [1 passed](audit-evidence/download.txt) with real download and registration. Pre-cancel was part of the default eight. |
| real_engine --ignored --nocapture --test-threads=1 | [2 passed](audit-evidence/real_engine.txt). [Qwen](audit-evidence/model.txt) size 1,117,320,736 bytes. Tests checked order and nonempty UTF-8. Answer accuracy was unmeasured. Ten cycles called terminate after the first chunk. |
| real_backend --ignored --nocapture --test-threads=1 | [1 passed](audit-evidence/real_backend.txt). native/tests/real_backend.rs:44–58 checked a counter over 300 ms and an API flag after one cancellation. |
| cargo build --locked --manifest-path src-tauri/Cargo.toml | As delivered, exit 101. With a temporary diagnostic icon, exit 0. |

The auditor ran the four ignored tests directly from the Cargo-built test executables. Model and llama.cpp binary-archive digests matched §3. LIC_TEST_HELPER pointed to dist/engine/inference-helper. Two other engine tests also needed dist/engine copied into a temporary .tools directory. engine.rs:87–91 ignored kill/wait results and next:175–178 returned early on the termination flag. The cancel_reaped=true log did not independently count OS processes. The API flag did not measure an actual port.

The total was 27 distinct passing tests, consistent with counts in the older evidence/native-tests.txt, acquisition-tests.txt, real-native-final.txt and relocated-helper-test.txt. The total excludes earlier runs and duplicates.

## Comparing code with the handoff

| Claim | Review and evidence at the time |
|---|---|
| §2,6 Tauri and IPC | src-tauri/src/main.rs:17–109,134–209 contained the window, file picker and real Backend calls. tauri.conf.json, capabilities/main.json and permissions/client.toml defined CSP and permissions. Command names recurred in build.rs, permissions and the handler list. Runtime isolation was unmeasured. |
| TES-21 screens | ui/app.js:14–25 built the flows into one DOM view. 01–04 used the bridge, 05–06 were partly inaccessible, 07 explanatory, 08 partial measurements. ui/*.test.mjs exercised state and control helpers. Real WebView, dialogs and IPC still lacked acceptance tests. |
| TES-22 source and capacity | native/src/acquisition.rs:9–16 had one pinned Qwen entry with publisher, license and revision metadata. License rights were not independently verified. docs/received-acceptance.md:41–48 marked eight device rows as untested. |
| TES-23 acquisition | acquisition.rs:22–122 enforced an HTTPS destination list, size and SHA checks. registry.rs:36–120 registered using a temporary file, sync and same-directory hard link preserving an existing file. A 24-byte header, GGUF magic and v3 sufficed for registration. The synthetic header in native/tests/lifecycle.rs:40–58 registered successfully. Full engine parsing occurred on load. |
| TES-23 engine | native/src/engine.rs:87–155,175–204 passed a read-only file as fd 3, with pipes and a bounded queue. engine/helper.cpp:32–69 used CPU, four threads, greedy sampling and 64 tokens. backend.rs:340–389 enforced Qwen ChatML, 256 messages and 60,000 bytes. No evidence covered other GGUF templates. A separate process alone imposed no OS-level file or network restriction. |
| §6 session | native/src/session.rs:40–114 and backend.rs:391–521 implemented a single ticket, sequence checking, cancellation and shutdown. Cancellation killed and waited for the engine, placed the model in error and required a reload. native/tests/backend.rs checked a few stale commands. lifecycle.rs used a modeled sequence. Real wait races and absence of side effects remained unverified across the complete command set. |
| TES-20 HTTPS | secure/src/lib.rs:22–130 was a separate loopback TLS experiment. GET used synthetic, POST synthetic response and the client synthetic input. secure/tests/receiver.rs:91 and session.rs:3 contained separate ten-cycle loops. evidence/secure-recheck.txt from §4 was missing. secure/brew-test-results.txt:31,41 and docs/received-d-evidence.md were historical evidence. |
| §7 platform | src-tauri/src/main.rs:2–5 prevented compilation outside Unix. engine.rs:102 used a Unix fd. scripts/prepare-helper-macos.sh depended on macOS dylib names. The script copied Metal libraries while the engine selected CPU. No Linux delivery script existed. bundle.active was off. evidence/tauri-check.txt:409 recorded a previous Foundation error. |

### Dependencies

The export had three separate Cargo manifests and lockfiles. native used serde/JSON, sha2, libc, macOS mach2 and blocking reqwest 0.12.28. src-tauri depended on Tauri 2.13.1, rfd 0.15.4 and the local native crate. Its lockfile also included reqwest 0.13.5. The standalone secure experiment used Tokio 1.55.0, rustls 0.23.49, rcgen, rand and async reqwest. The product did not depend on secure. The UI used HTML, CSS and ES modules directly. C++17 and llama.cpp were prepared outside Cargo. The script did not verify digests itself. The version/license inventory was incomplete, and dependency security scanning was outside this audit.

## Findings and regression conditions

**P0 · User cannot cancel a download.** The shared pending flag in ui/app.js:8,10,16 disabled helper buttons until model_download completed. Cancel used the same action and returned early. main.rs:144–157 waited for the download. A blocking read in acquisition.rs:56–94 also prevented checking the native flag during the read. Total timeout was 600 seconds. real_acquisition.rs:7–16 tested cancellation before network use. Live interruption remained untested.

**P0 · Two persistent UI inconsistencies after errors.** ui/state.mjs:2–8 ignored a snapshot with the same revision. The [state experiment](audit-evidence/probe.txt) passed synthetic inputs through the real snapshot function.

1. ui/app.js:18 marked the UI busy and appended an empty assistant message before submission. For example, when user text included `<|`, backend.rs:348–375 rejected it before starting a ticket. Refresh returned the same revision. The UI remained busy with a nonexistent request ID that cancel could not find.
2. backend.rs:263–305 advanced the revision with set_ready at load start, then published error without advancing the revision on failure. A screen that had received loading skipped both the error and refresh. The previous engine had already been dropped before the load.

**P0 · Missing product API.** main.rs:111–133 returned UNAVAILABLE for enabling, probing and client selection. Disable only checked the generation before returning success. backend.rs:103–108 reported enabled=false. ui/app.js:19 had a button and a fixed mask. The product lacked model-backed GET/POST, verified external client transfer, live session revocation, SSE, an error contract and API integration with the shared generation lock. Manual HTTP parsing and fixed responses in the experiment did not establish acceptance.

**P1 · Error classification and retry.** engine/helper.cpp:41,48 distinguished memory and context errors. engine.rs:149–155 and backend.rs:279–284,441–468 mapped load failures to ENGINE_CRASH and generation op 6 to UNAVAILABLE. ui/state.mjs:11 directed the user to bridge troubleshooting. ui/app.js:17–18 did not separate edited context from the active model. Retry copied text to the draft and kept the old turn. Resubmission included the interrupted turn in history.

**P1 · Disk and concurrency.** acquisition.rs:85–122 copied the downloaded file again via registry.rs:36–94. Initial acquisition of a 1,117,320,736-byte model could require approximately 2.08 GiB for two temporary copies. backend.rs:279–285 copied the whole file on every load and mapped all staging failures to HASH_MISMATCH. backend.rs:165–189,222–242 held the main lock while registry.rs:97–120 rehashed an existing destination. Commands and token delivery could stall on a large file. Drop cleaned up normal returns. Cleanup of .partial files after forced exit was not evident.

**P1 · State and measurement accuracy.** backend.rs:62–74,103–135,200–207,291–320,454–460 listed files by name. Models used the generic local GGUF name and registered status. Selection always returned trustedDigest=false. Native consent worked, while the UI's automatic trust branch was unreachable. Estimated memory equalled file size + context × 32768 + 512 MiB. capacity.rs returned None outside macOS. Unload retained old CPU and measurement values. The app produced neither peakMemoryBytes nor fallbackReason. No traffic, log or disk observation supported the privacy statement in ui/app.js:20.

**P1 · Maintenance and test coverage.** ui/app.js:13–25 combined view construction, events and business rules on long lines. Each token rebuilt the entire message tree. backend.rs:466–474 and ui/app.js:25 lacked a generation or request filter for errors. Tests did not exclude stale error delivery. README.md:39–47 did not copy the script output to the fixed .tools path used by two tests. No CI file continuously checked the three lockfiles and manually repeated IPC names for consistency.

**Additional experiment.** A [JSDOM 31.3.0 scenario](audit-evidence/dom.mjs.txt) ran the real ui/app.js and index.html with mock IPC as dom.mjs in a temporary copy. The [call record](audit-evidence/dom.txt) showed disabled cancellation, no download_cancel call and a disabled Send button after rejection while the server was idle. This independent experiment is separate from the test count above.

## Stages proposed in the original audit

The original sequence kept the §8 API and device scope conditional pending a decision. Correcting blocking defects and reproducing existing tests had fewer dependencies. The current delivery sequence appears in the [roadmap](ROADMAP.md).

| Stage | Scope and dependency | Exit criteria as originally proposed |
|---|---|---|
| P0 M0 | Confirm authoritative source and initial target | Record the source snapshot or Git revision. Clean build and existing tests pass through one helper path with pinned inputs. |
| P0 M1 | Chat and session after M0 | Both revision experiments recover correct state. A rejected message can be edited and sent. Stale commands return STALE_SESSION before and after waits with no change to the new session. Ten real cycles produce zero late tokens and zero OS-observed orphan processes. |
| P0 M2 | Acquisition and recovery after M0, can overlap M1 | UI cancellation reaches native code during transfer. Stalled connections, interruption, full disk, damaged GGUF and wrong digest never activate an invalid model. Preserve the valid copy, remove temporary files and recover from memory or context errors without restarting. |
| P0 M3 | First desktop after M1 + M2 | Clean installation on selected platform, using a real WebView to acquire, load, ask, receive nonempty output, stop, retry and unload. Reopen offline. Keep window alive on helper crash. No app listener when API is off. |
| Conditional P0 M4 | After M1 if API included, accepted with M3 | Panel and separate client receive GET/POST 200 on the same real model. Empty list when idle. Wrong identity, changed listener and redirect deliver zero secret/body to the wrong recipient. An occupied port prevents startup. Check §6 errors 400/401/404/429/503, JSON/SSE order, one normal [DONE], cancellation on disconnect/stop, port and stale permissions. |
| P0 M5 | Independent acceptance after M3 and M4 if selected | Offline package, keyboard/focus/zoom, license and integrity reports on approved platforms. Zero external traffic except acquisition, zero persistent matches for synthetic content and credentials. Per §8, three cold and five warm runs per device, median and range. Agree thresholds before claiming performance support. |

### Questions still open at the time of audit

1. Is the export authoritative, or does a newer Git copy exist?
2. Does first acceptance require a macOS arm64 CPU desktop, a terminal milestone or additional platforms?
3. Is offline chat sufficient for the first MVP, or is an HTTPS API with panel and external consumer required?
4. Is support limited to pinned Qwen, or are other GGUF families included? Are there memory and speed thresholds?
