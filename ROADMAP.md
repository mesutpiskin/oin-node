# OIN Node · Apple Silicon MVP roadmap

**Revision 2.** [Vision](VISION.md) · [Product requirements](PRD.md) · [Feature matrix](FEATURES.md) · [Prototype audit](AUDIT.md)

The roadmap retains local chat, Metal, direct API access and a two-device pilot from the earlier plan. It makes detailed inference settings and comparison separate deliveries and revises the stage numbers. Dates and release timing remain open. The owner has since approved D1–D4 and the English desktop layout and authorized development, tests, CI and a normal push.

**End-to-end outcome.** Choose a model and settings on the Mac, try it locally, authorize a web server on another device, receive a real answer, turn access off and continue local use.

## Delivery sequence

| Stage | Dependency | Scope | Evidence to proceed |
|---|---|---|---|
| M0 · Product and design | Initial stage | PRD §10, screen flows and error states | Written scope decisions and separate visual design approval. This stage originally covered design only. |
| M1 · Mac foundation | M0 and development authorization | F01, F05, F06 | Clean build, actual window, CPU and Metal with the reference GGUF, recovery after a failed load. |
| M2 · Model management | M1 | F02–F04 | Demonstrate acquisition, live cancellation, import, removal, damaged file handling and offline reopening. |
| M3 · Inference settings | M1 and M2 model identity | F07–F09 | Load and generation settings match the engine. Invalid values are rejected. Valid model settings are restored. |
| M4 · Playground and measurement | M2 and M3 | F10–F12 | Offline chat, retry, comparison of two settings and a CPU/Metal measurement report. |
| M5 · Local API | M4 | F13–F15 | JSON and SSE from an independent HTTP client on the same Mac. Tests for stream, busy state, errors and session isolation. |
| M6 · Direct sharing | M5 and chosen network scope | F16–F18 | A web server on a second device receives an answer without installing OIN. Sharing shutdown and stale-credential tests pass. |
| M7 · Private pilot | M6 | F19–F20 and all P0 regressions | Clean install on a second Mac, PRD §9 demo, privacy and recovery evidence, and product owner acceptance. |

## Learning experiment by stage

- **M0.** Trace one request and identify which data stays on which device.
- **M1.** Run the same model on CPU and Metal. Look for actual layer offload in addition to the presence of the Metal library.
- **M2.** Compare the GGUF file, quantization, file digest and model memory footprint at runtime.
- **M3.** Examine the relation between context and output limits. Vary one sampling parameter while holding the prompt constant.
- **M4.** Compare first-token latency and subsequent generation speed for short and long prompts. Measure load time separately.
- **M5.** Send the same messages as JSON and SSE. Observe first content, completion and cancellation.
- **M6.** Trace a remote request on both devices using the same request ID. Separate network latency and model time without recording content.
- **M7.** Install the app on a device without development tools. Inspect unexpected network, file and logging behavior.

## Technical baseline and risks

| Risk identified in the original plan | Planned mitigation |
|---|---|
| The export lacks Git history. The Tauri icon is missing and helper paths differ. | Select the authoritative source in M1, pin dependencies and verify a clean installation. Exclude old logs, personal paths and model weights from public additions. |
| The CPU adapter fixes threads at four, uses greedy decoding and caps output at 64 tokens. | Preserve the CPU baseline in M1. In M3 test actual engine settings, finish reason and effective values. |
| The UI blocks cancellation. Same-revision updates hide rejections and load failures. | Turn the audit experiments into regressions in M1, M2 and M4. |
| Broadcasting all events to the WebView may disclose remote data. | Use a request-owner-specific output path in M5. Local and remote callers share one generation slot. |
| The secure/ experiment uses synthetic responses. Private-network access has no proof. | Repeat wrong-recipient and stale-credential tests on the real inference API in M5–M6. |
| Hardware capacity and network environment are uncertain. | Bound the pilot by D1 and D7. Base platform support claims on measurement. |

## Effects of scope decisions

- D1 selects one private network. Cross-network support would require a connection method in M0 and a separate remote-network test in M6.
- D2 selects one API family. Adding a second would move F21 to M5 and M6 with separate verification.
- Expanding D3 and D4 would add F23–F24 to M3 and F22 to M2.
- D5–D7 will settle M6 lifecycle behavior, M5 capacity policy and the M7 device matrix. F25 applies only if the owner selects queuing.

Each stage includes a short explanation, a demo, measurements and joint evaluation. Central proxying, routing, billing and donations belong to later releases.
