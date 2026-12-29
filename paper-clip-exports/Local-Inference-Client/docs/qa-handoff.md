# TES-24 · Historical portable source handoff

28 December 2026. The team stopped the repeated shared-workspace transfer attempts and extracted the source into the TES-23 task directory after checking it against the documents. The original secure gzip measured 220,575 bytes with SHA-256 809bb31f9e28818e6242591d003192340c1170b5554434bc8ca25c3bad23c8ef. A TES-23 comment recorded extraction and the first ten passing UI tests. This completed source transfer.

The handoff called for the Rust/C++/Tauri sources, lockfiles, README and then-current evidence. It excluded .tools, target, models, compiled binaries and old probe executables. Model and engine acquisition used the pinned sources in the README. No package was published.

## Evidence groups at handoff

1. Synthetic UI. Ten tests passed. Real WebView focus, keyboard, zoom and screen reader behavior required separate verification.
2. Synthetic native tests. Generation changes, ordering, single generation, damaged protocol, temporary file, digest, consent and cancellation checks.
3. Real GGUF. CPU streaming, no new token events after cancellation, ten helper load/generate/cancel/terminate cycles and a snapshot with the API disabled. OS listeners and network traffic were unmeasured.
4. Real acquisition. Pinned HTTPS URL, publisher digest and size, atomic registration. Pre-cancel and cleanup had a separate test. Live disconnection, a full disk and cancelling a stalled connection remained open.
5. Experiment D. Five synthetic HTTPS integration tests passed again. Product API acceptance remained open.
6. Tauri. Configuration and command bridge existed in source. The build stopped at Apple SDK/Objective-C linking. Full type, permission and runtime compatibility remained unverified.

## Outstanding acceptance work at handoff

- Once the Apple SDK was available, resolve Tauri build errors and verify real WKWebView selection, loading, chat, cancellation and reopening.
- For the HTTP API, complete separate SPKI digest matching, live revocation/renewal, a production HTTP stack, constant-time bearer comparison, body/header/concurrency bounds, JSON/SSE, the 400/401/404/429/503 contract and a real-model probe. The prototype product listener stayed disabled pending this work.
- Add helper write deadlines and platform file/network sandbox policies. Examine logs, caches and network records outside acquisition.
- Extend malformed local/downloaded file, disk-full, disconnect and concurrent reset tests. Existing passes covered only their exercised cases.
- Test inherited Windows handles, MSI/WebView2, Ubuntu WebKitGTK/deb, macOS signing, notarization and package integrity. Record untested platforms explicitly.
- Run three cold processes and five warm requests. Record RAM/VRAM measurement scope, hardware and third-party licenses. The existing test timings did not establish performance acceptance.

The handoff required verifying the source archive SHA-256 before execution, checking file digests and extracting to safe relative paths. Tests started with the API disabled. TES-23 had not received acceptance. See the repository [technical audit](../../../AUDIT.md) for the later independent review.
