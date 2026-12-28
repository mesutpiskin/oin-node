# OIN Node handoff

Read [VISION.md](VISION.md) first. The owner approved the English three-column desktop layout and D1–D4. The app and repository use English. Discuss implementation and experiments with the owner in Turkish.

The Apple Silicon pilot uses the verified Qwen download, local GGUF import, CPU or Metal, a single generation slot, local chat and optional OpenAI-style JSON/SSE sharing. Loopback uses HTTP. Private IPv4 sharing uses per-session HTTPS. The original secure crate is an isolated synthetic experiment. The application uses native/src/api.rs.

Local checks on Apple Silicon produced real Qwen output on CPU and Metal. The Metal loopback checks covered bearer rejection, model selection, response usage, streaming, an independent Python web server, contention, disconnect, shutdown, local reuse and credential rotation. A simulated DOM check covered cancellation during download and draft recovery after rejection.

Check the [workflow](https://github.com/mesutpiskin/oin-node/actions/workflows/macos.yml) against the exact commit before installing. Record each run separately. A same-host web consumer does not verify the two-device pilot. Outstanding acceptance includes a clean second Mac, private-network certificate pairing and an owner walkthrough. No public listener, Developer ID signing or notarization is part of this pilot.

[PRD](PRD.md) · [Features](FEATURES.md) · [Roadmap](ROADMAP.md) · [Original audit](AUDIT.md)
