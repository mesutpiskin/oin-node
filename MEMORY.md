# OIN Node handoff

Read [VISION.md](VISION.md) first. The owner approved the English three-column desktop layout and D1–D4. The app and repository use English. Discuss implementation and experiments with the owner in Turkish.

The Apple Silicon pilot uses the verified Qwen download, local GGUF import, CPU or Metal, a single generation slot, local chat and optional OpenAI-style JSON/SSE sharing. Loopback uses HTTP. Private IPv4 sharing uses per-session HTTPS. The original secure crate is an isolated synthetic experiment. The application uses native/src/api.rs.

Local checks on Apple Silicon produced real Qwen output on CPU and Metal. The Metal loopback checks covered bearer rejection, model selection, response usage, streaming, an independent Python web server, contention, disconnect, shutdown, local reuse and credential rotation. A simulated DOM check covered cancellation during download and draft recovery after rejection.

Check the [workflow](https://github.com/mesutpiskin/oin-node/actions/workflows/macos.yml) against the exact commit before installing. Record each run separately. A same-host web consumer does not verify the two-device pilot. Outstanding acceptance includes a clean second Mac, private-network certificate pairing and an owner walkthrough. No public listener, Developer ID signing or notarization is part of this pilot.

[PRD](PRD.md) · [Features](FEATURES.md) · [Roadmap](ROADMAP.md) · [Original audit](AUDIT.md)

## Pilot evidence · 2026-12-29

[First successful macOS workflow](https://github.com/mesutpiskin/oin-node/actions/runs/52390286732) built fe3f2b1. Later commits have their own artifacts. For the current revision, use the workflow whose head SHA matches the checkout. The packaged WebView on an M1 Mac with 8 GB and macOS 27.3.1 cancelled an active download, restarted it, loaded 29 Metal layers and answered a local question with sharing off. The native acquisition test independently checked the pinned digest. The same-host HTTPS test accepted the current certificate and rejected the previous session's certificate.

The real_engine comparison used Qwen2.5 1.5B Instruct Q4_K_M, context 2048, four CPU threads, greedy sampling and 16 output tokens. Three fresh helper loads exclude application hashing. Five warm calls followed priming. Values are medians with observed ranges.

| Metric | CPU | Metal · 29 layers |
| --- | --- | --- |
| Helper load, ms | 1772 (1521–3261) | 307 (290–313) |
| First token, ms | 148 (142–154) | 69 (65–70) |
| Tokens/s | 35.12 (33.32–36.30) | 37.99 (37.60–38.45) |

Ten cancel, reuse and teardown cycles checked for a missing child PID after exit. A separate test verified a 5-layer configuration. Keep single-device timings separate from installation and network acceptance. Pending decisions D5–D7 currently use window-close shutdown, one active request without a queue, and a single available test Mac. At this baseline, peak memory, comprehensive privacy and sleep recovery testing, and full accessibility acceptance remained open.

## Milestone 2 · 2026-12-29

[Priorities and acceptance gates](ROADMAP.md#milestone-2--pilot-priorities) · [GitHub tracker](https://github.com/mesutpiskin/oin-node/milestone/1)

- F02–F05. The real publisher download and cancellation were exercised. A real local import was cancelled during copying. The offline test reopened a fresh backend, loaded the managed Qwen copy, blocked removal while loaded, unloaded it and verified that removal preserved the original digest. The disk-full test injects a partial write followed by ENOSPC. No volume was filled.
- F07–F12. The helper reports macOS lifetime peak RSS after load and generation. It resets with the helper. It excludes the desktop process and cannot isolate GPU memory or per-request memory. CPU and Metal returned nonzero values. Compare runs now includes both token counts and elapsed time. The simulated desktop suite covers interrupted transfers, settings restore, two turns, retry and rejected drafts. A DOM simulation does not establish WebView accessibility.
- F13–F18. The Python harness verified occupied ports, simultaneous local and remote requests, event isolation and local generation through sharing shutdown. The private device check uses the same verified JSON, SSE and web server sequence as the local TLS test.
- F16, F19 and F20 remain open for a physical second device, clean installation, network/privacy observations, sleep and accessibility checks, and owner acceptance. No external listener was enabled for automated tests.
