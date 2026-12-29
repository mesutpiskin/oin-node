# Local Inference Client UI — TES-21

**Historical prototype specification.** This document records the exported design and its original test status. For the current implementation and build instructions, see the [application README](../README.md).

Dependency-free packaged HTML/CSS/ES modules for Tauri 2. This is the UI implementation, not a native engine or a standalone inference application. No simulated responses or synthetic success states are shipped. Open index.html to inspect the disconnected state; real operation requires the native contract below. No external assets, fonts, fetch, browser HTTP, clipboard, storage or telemetry APIs are used.

## Integration

Set Tauri `build.frontendDist` to this directory and enable `app.withGlobalTauri: true`. Expose only the named native commands and event listen/unlisten permissions to the packaged main window. Do not expose shell, filesystem, HTTP, navigation, remote origins or arbitrary invoke permissions. Mirror the index.html CSP in Tauri configuration; restrict navigation to packaged assets. Configure the native WebView for ephemeral storage; HTML alone cannot guarantee WebView cache policy. No development server or build step is needed.

Rust is authoritative for all authorization, validation, lifecycle, global generation lock, file integrity, secure API identity and privacy controls. UI state is never authorization. All command failures return a safe `{code}`; never include raw prompts, responses, paths, tokens or sensitive engine errors. The UI displays fixed recovery text rather than native error bodies.

This proposed adapter contract is for TES-23 integration; native implementation compatibility remains to be verified. CamelCase invoke arguments must be mapped explicitly by the Rust command layer.

## Session binding (normative)

Every command except client_snapshot MUST include the additional camelCase argument expectedGeneration (integer), including pickers, probes and commands with no command-specific arguments in the table. The UI captures it at invocation; delayed selection confirmations retain the picker's generation. Generation MUST be monotonic for the lifetime of a WebView, including native restarts; otherwise replace the WebView and bridge together.

Native MUST compare expectedGeneration to its current generation under the same session lock used for reset and side-effect commit. Check at dispatch, and again after any await/queued work, before committing a registry change, loading/activating a model, starting generation, binding API or sending credentials. Reset invalidates pending work and opaque selection IDs. A mismatch MUST produce only {code:'STALE_SESSION'}, with no side effect in the new session. Cleanup may affect old-session resources only. UI refreshes authoritative state and displays fixed recovery text; it never automatically retries a rejected mutation. This is an adapter requirement, not a claim that native validation has been implemented here.

## Commands

| Command | Arguments | Result / responsibility |
|---|---|---|
| client_snapshot | none | Snapshot below, authoritative and atomic |
| model_pick | none | Native GGUF picker; null on cancel, otherwise opaque selectionId and trustedDigest boolean. Never send a raw path to WebView. |
| model_import | selectionId, acceptUnverified | Validate selection; explicit true needed for no trusted reference. Validate format/digest, temporary copy, atomic registry commit; preserve original and prior good copy. |
| model_download | catalogId | Native catalog lookup, pinned revision and trusted SHA required. Only user initiated; native network allowlist applies. |
| download_cancel | none | Cancel, clean temporary files; keep registered good copy |
| model_remove | modelId | Remove managed copy/registry only, refuse active/in-use model |
| model_estimate | modelId, context | Update hardware estimate and publish snapshot |
| model_load | modelId, context | Validate bound and capacity; load helper; publish actual backend/fallback |
| model_unload | none | Release helper, preserve file; refuse or explicitly cancel active generation |
| chat_start | requestId, modelId, messages, context | Direct session manager; messages are ordered `{role,content}` text. Return acceptance only; stream events below. API need not be open. Refuse concurrent generation. |
| chat_cancel | requestId | Cut output before resolving, terminate stuck helper, publish state |
| api_open | port | Bind IPv4 loopback first, create session TLS/Bearer only after bind. Closed on failure. No LAN. Every process launch starts disabled. |
| api_close | none | Revoke session, cancel API generation, close port/connections |
| api_probe | none | Native authenticated GET /v1/models then JSON POST /v1/chat/completions on identity-verified connection; return safe `{getStatus,postStatus,nonEmptyContent}` only. Never return response content or credentials. No frontend HTTP. |
| api_client_select | none | Native trusted executable selector and private IPC handoff. No key in command line, clipboard or browser. Reject if verification cannot be equivalent. |

Mutations resolve after state is committed. UI refreshes snapshot after mutations. Emit `client:state` for progress and changes. Use monotonic generation across session resets and monotonic revision within each generation. Apply the session binding checks above. A generation reset clears the UI conversation; API rotation should not silently erase an active conversation unless the whole session is reset.

## Snapshot and events

`client:state` payload and `client_snapshot` result:

```json
{"generation":1,"revision":0,"model":null,"models":[],"catalog":[],"hardware":{},"api":{"enabled":false},"download":null,"metrics":{},"busy":false,"requestId":null}
```

- model: `{id,name,status}`; status ready/loading/error. id is path-free.
- models: managed `{id,name,status}` entries.
- catalog: `{id,name,source,publisher,revision,license,size,quantization,sha256}`; display-safe metadata, never secrets. Unknown metadata shown explicitly; missing digest/revision disables download. Native must validate every field and enforce license policy.
- hardware: display-safe `device,availableMemory,estimatedMemory,backend,fallbackReason,maxContext`. Native is final context validator.
- api: `enabled,address,port`; address must be the trusted current session address. Never include Bearer or private TLS material in WebView state.
- download: null or `{status,percent}`. Errors go through client:error. Resume is P1, not implemented.
- metrics: `loadMs,firstTokenMs,tokensPerSecond,peakMemoryBytes`; unified memory counted once; absent values displayed as unmeasured.
- requestId: active local chat request ID when busy, otherwise null (API-only work uses null). Required in every authoritative snapshot; cancellation rejection must retain it until completion.
- chat:token: `{generation,requestId,sequence,text}`, sequence begins at 1, ordered without gaps. Old/foreign/out-of-order output is ignored. Native bounded transport must preserve ordering or emit failure.
- chat:done: `{generation,requestId}` after normal completion or cancellation. On error native must also release busy state and emit authoritative snapshot. Never use normal done to conceal failure.
- client:error: `{code}`. Codes include OUT_OF_MEMORY, DISK_FULL, HASH_MISMATCH, INVALID_FORMAT, PORT_IN_USE, IDENTITY_MISMATCH, ENGINE_CRASH, PERMISSION_DENIED, BUSY, UNAVAILABLE.

API native layer must implement JSON/SSE, 400/401/404/429/503, origin rejection, session invalidation, TLS identity checks before sending even GET credentials, and no proxy/redirect/retry/early data. UI does not implement or prove those security properties.

## Cancellation and reconciliation

Stop sets local suppressOutput without clearing requestId. Ordered tokens still advance sequence while their text is suppressed; matching done remains effective. Rejection triggers client_snapshot reconciliation, preserving the current request ID and a retryable Stop button if native is still busy. Suppression lasts until that request finishes or the session changes. A stopped authoritative snapshot clears requestId even if done was delayed. If refresh fails, retain the last identity and offer retry/refresh; do not invent completion. Snapshot revision ordering prevents an older busy snapshot reviving completed native state.

## UX and accessibility

01–02 local unverified-file dialog with explicit acknowledgement; catalog provenance; download cancellation and removal confirmation. 03 capacity/context, backend/fallback and unload. 04 memory-only streamed chat, stop, retry by repopulating draft, clear. 05–06 API starts disabled, masked key, native verified probe and trusted client handoff. 07–08 privacy and local performance. Fixed recovery messages cover memory, disk, digest, format, port, identity, permission, helper crash and busy states.

Semantic navigation/forms/dialog, native buttons, skip link, visible focus, alert/status regions, text status in addition to color, responsive layout and reduced-motion rule. Controls use stable IDs; full state renders capture and restore unsent control values, focus and textarea selection. Token updates only update the log, preserving the composer focus. Transcript is not announced token by token. Manual screen-reader, keyboard, zoom and platform WebView inspection remain required; no conformance claim is made from static code review.

## Verification

Run `OPENSSL_CONF=/dev/null node --check ui/app.js` and `OPENSSL_CONF=/dev/null node --test ui/state.test.mjs ui/interaction.test.mjs`. The environment's system OpenSSL config is unreadable, so the override is needed for Node tests only. Ten synthetic tests pass, including command/reset binding, rejected cancellation, late completion and DOM-adapter focus/value/selection restoration, plus: stale revisions, session clearing, late/out-of-order tokens, port validation, generation gate, error recovery. These are synthetic UI state tests, not actual model inference. See test-results.txt.

Not run: browser interaction/a11y automation (no browser tool/runtime present), Tauri integration, real GGUF inference, verified HTTPS probe, Windows/macOS/Linux native packaging and device performance. TES-23/TES-24 own native integration/platform validation. Do not interpret unmeasured device data as supported hardware. No publication performed.
