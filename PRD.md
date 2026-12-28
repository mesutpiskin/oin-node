# OIN Node · First MVP product requirements

**Version 0.1.** The owner approved decisions D1–D4, the proposed desktop layout, English for the application and repository, and MVP development. Proposals outside those decisions remain open for review.

[Vision](VISION.md) · [Features and acceptance tests](FEATURES.md) · [Roadmap](ROADMAP.md) · [Technical baseline](AUDIT.md)

## 1. Product decision

A Mac owner can run a compatible text model on their own device, measure the effects of detailed settings and serve the same model to an authorized application over an API. **The first delivery requires a web server on another device to receive a real response from the Mac and local chat to continue after sharing stops.**

The vision establishes Apple Silicon as the priority and requires the application to work independently of a central service. P0 covers the first release, P1 lists later candidates. Measurements, thresholds and interactions below define the proposed acceptance criteria.

## 2. Users and jobs

| User | Job | Observable success |
|---|---|---|
| Mac owner | Identify a suitable model, load it and use it locally | Chat without an account and without internet access after acquisition. |
| Developer running experiments | Compare the same prompt across settings | See the settings and actual processor, speed and finish reason for each response. |
| Model provider | Share one model with controlled access | Identify who has access, which request is active and when sharing actually stops. |
| Web developer | Make a standard HTTP request from an existing server | Receive an answer, stream or intelligible error without installing OIN or downloading weights. |

Researchers and community projects are long-term beneficiaries. In the first pilot one person can exercise both roles using two devices. External demand and social impact require separate evidence.

## 3. First release scope

The minimum end-to-end scope consists of an Apple Silicon desktop application, a verified GGUF text model, CPU and Metal inference, detailed settings, local chat, one active generation, an authorized web server on a private network, and per-session measurements. Model weights remain with the provider. The web server acts as the acceptance-test consumer.

Later phases cover cross-network discovery and routing, a central reverse proxy, accounts, payments, donations, quotas and pool management. Other proposed exclusions from the first release include cross-device model partitioning, remote code execution, training, general GPU rentals, Windows/Linux, a standalone headless service and commercial service guarantees.

## 4. First use and screen responsibilities

The approved English layout has persistent navigation, a central workspace and a settings panel. The product behaviors below apply across its screens.

| Area | First view and main actions | Recovery and visibility |
|---|---|---|
| Start | Offer acquisition when empty. Otherwise show the model name, readiness, actual processor and sharing state. | Keep help and settings explanations accessible without a model. Sharing starts off. |
| Models | Show source, revision, size, quantization, license and verification. Download, import, load and remove. | Keep cancel available during transfer. Removing a managed copy preserves the original. Errors preserve a sound file. |
| Inference settings | Separate load and generation fields. Show effective and draft values, their source and when they apply. | Explain invalid values alongside the field. Warn before a reload or interruption to sharing. |
| Playground | System prompt, message history, streaming, stop, retry and clear. | Restore a rejected message to the draft. Retry uses the same user turn. Report generation failures accurately. |
| API and sharing | Select a model and access scope, enable, test connectivity and revoke access. | Stay off if the port is busy. Show connection details and whether access is local or remote. |
| Measurements | Show model loading and request outcomes in context. | Mark missing measurements clearly and associate each result with its own model. |

A first-time user obtains and loads the model, asks a local question, changes one setting and compares, tries the API on the same Mac, authorizes a second device, stops sharing and returns to local chat. Local use requires no remote setup.

## 5. Detailed inference settings

The settings panel is a core release feature. Explain each control's purpose, unit, range, effective value, reset behavior and resource impact. Explain unavailable engine or model options and show fixed values as read-only.

| P0 control | Applies | What the user can verify |
|---|---|---|
| CPU / Metal | At load | Show requested and actual processor separately. If Metal is unavailable, explain why and offer a CPU retry. |
| Context length | At load | Capacity in tokens and estimated memory change. Include the message template and expected output in the budget. |
| CPU thread count | At load | The effective value matches the engine. Reject unsupported values. |
| GPU layers | At load | Allow automatic or a supported count on Metal. Show observed layer offload or indicate unavailable measurement. |
| System prompt | Next local request | State which conversation the instruction covers. Remote requests have their own instructions. |
| Maximum output tokens | Next request | Distinguish length limit from natural end. |
| Temperature, Top-P, Top-K | Next request | Explain the effective value. Mark controls that have no effect in greedy mode. |
| Seed and repeat penalty | Next request | Record values used in the experiment. Reproducibility may vary across devices. |
| Stop strings | Next request | End on a match and trim output correctly even across chunk boundaries. |

**Settings lifecycle**

1. Edits form a draft during active generation. Validate relationships between fields and engine capacity before applying.
2. Mark settings that require a reload. If sharing is active, ask the user to stop it first. On load failure, show the actual model state and allow retry with the last valid values.
3. The proposal persists the last valid non-sensitive settings per model. Keep conversations, system prompts and credentials out of that record.
4. A remote application can override only documented generation fields for its own request. Reject values beyond the provider's limits. Local defaults persist across remote requests.
5. Compare model ID, effective settings, timings, token counts and finish reason for two runs in the same session. Change one variable per experiment.

**P1 candidates.** Named presets, batch and micro-batch size, KV cache type and location, Flash Attention, mmap, mlock, Min-P, frequency and presence penalties, a custom chat template and structured output. D3 leaves these for later review.

## 6. Model and generation behavior

- The reference model is Qwen2.5-1.5B-Instruct Q4_K_M, exercised in the original audit. Declare support only after verifying format, template and engine compatibility. A digest verifies bytes, while provenance requires additional evidence.
- Show source and size before a user starts a download. Ask for consent to the risk of importing a local file without a reference digest. Damaged or unsupported files cannot become ready.
- Track model state as empty, loading, ready, generating or error. Track sharing separately as off, this Mac only, private network or stopping. Reject events from an earlier session.
- Under the proposed single-generation policy, the first accepted request runs. A second remote request receives 429. The local user can see and stop an active request. A remote caller cannot cancel someone else's request.
- Stop displaying new tokens after cancellation. If the engine requires a reload, tell the user. Retrying should retain the conversation and settings.
- Reject prompts exceeding actual context capacity. Offer to shorten history, change context or lower the output budget.

## 7. API and data boundaries

D2 selects a limited OpenAI-style text API. The exported prototype had no product HTTP server. Anthropic Messages could later expose the same core through a second contract.

| Operation | Acceptance contract |
|---|---|
| GET /v1/models | With authorization, list only the stable ID of the active shareable model. Return an empty list when no model is ready. Keep local paths and the model archive private. |
| POST /v1/chat/completions | Require model and ordered messages. Support plain text with system, user and assistant roles. Optional fields include stream, temperature, top_p, max_tokens and stop. Return a clear error for unsupported fields. |
| Single response | Return choices[0].message.content, finish_reason and measurable token usage. |
| Streaming | Ordered SSE delta.content, a finish reason and exactly one [DONE] on normal completion. Report a disconnect or engine failure without signalling normal completion. |
| Errors | 400 for invalid fields or context, 401 for invalid authorization, 404 for an unshared model, 429 when busy, 503 if the engine is unavailable. A stopped server refuses new connections. |

**Access.** Start with sharing off. The provider selects model, interface and port and opts into private-network access separately. The proposed pilot uses verified HTTPS and a revocable session credential. Authenticate the provider before transmitting the credential or prompt. Keep the credential on the consuming web server and out of the browser. Initial pairing belongs in the M0 design.

**Limits.** Expose inference only. Keep files, model management, conversation history and operating system commands private. Document limits on request size, output and duration. Changing model, revoking permission or stopping sharing invalidates the old authorization. Stopping sharing ends remote generation, releases the listener and preserves ongoing local generation.

**Privacy.** Explain that the provider's device processes the remote prompt. Keep remote and local conversations separate. Exclude raw prompts, responses and keys from normal logs, errors and metrics. External telemetry requires owner approval. Use synthetic content for initial tests.

## 8. Measurement and learning

| Metric | Definition and use |
|---|---|
| Load time | From load command to model-ready event. Indicate whether file preparation is included. |
| Latency to first content | From request acceptance to first nonempty text. Also show total latency measured at the remote consumer. |
| Generation speed | Number of tokens generated after the first token divided by elapsed seconds. Mark insufficient samples. |
| Memory | Separate estimate and measured peak. Identify which processes the measurement covers and count unified memory once. |
| Request outcome | Local or remote origin, model, actual processor, input and output tokens, finish reason and success, cancellation or error. These measurements serve session diagnostics and experiments. |

Compare CPU and Metal on the same device, model digest, prompt, context and sampling settings. The proposed experiment uses three cold loads and five warm requests per condition and reports median and range. Select performance targets and device coverage together after measurement.

## 9. MVP acceptance session

1. Install on a second Apple Silicon Mac without development tools. Obtain the model, close the application and reopen offline.
2. Run local chat. Verify CPU and Metal use. Change the output limit for the same question and compare finish reasons.
3. Demonstrate recovery in the interface after cancellation, a rejected prompt, a failed load and a retry.
4. Enable the local API, then the approved network scope. Obtain a single response and a stream from an independent web server on another device. Check denial of model information with an incorrect key.
5. Exercise concurrent requests, disconnect, stopping sharing and old-key rejection. Return to local chat.
6. Record each [P0 feature](FEATURES.md) with device, version and evidence. Leave unexecuted tests open. MVP completion requires passing P0s and the owner's demo acceptance.

## 10. Product decisions

| ID | Decision or proposal | Alternative and effect |
|---|---|---|
| D1 · Initial network scope | Approved. Two devices on the same private network. | Different internet connections would expand access, identity and connection design in M0. |
| D2 · API | Approved. Start with OpenAI-style model listing and text chat. | Adding Anthropic Messages would require separate message, stream and error tests. |
| D3 · Settings depth | Approved. All controls in the §5 table. | KV cache, batch and presets are candidates for a later scope change. |
| D4 · Model selection | Approved. Pinned verified starter model and compatible local GGUF import. | Full Hugging Face search and additional families would expand acquisition and template testing. |
| D5 · Application lifetime | Proposed. If sharing continues after window close, keep a menu bar indicator. Full exit stops sharing. | Stopping all sharing on window close is simpler. A background service would be a separate delivery. |
| D6 · Concurrency | Proposed. One model, one generation, no queue. | Automatic local priority, queuing or concurrent requests require different cancellation and memory policies. |
| D7 · Pilot environment | Proposed. A private pilot on two available Macs. | Record chip, unified memory and macOS on the first devices. Use the experiment to select a general support floor separately. |

D1–D4 settled the initial review. D5–D7 and pairing details remain open. The owner separately approved the proposed visual layout and authorized development, commits, normal pushes and GitHub Actions artifacts for this delivery.
