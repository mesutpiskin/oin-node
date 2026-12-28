# OIN Node · Features and acceptance matrix

[Product requirements](PRD.md) · [Roadmap](ROADMAP.md) · [Prototype audit](AUDIT.md)

The baseline column describes the exported prototype at the original audit. A passing core test still requires desktop acceptance. This matrix defines acceptance criteria. See [project memory](MEMORY.md) for subsequent verification. D1–D4 and the English desktop layout have owner approval.

## P0 · First MVP

| ID | Feature | Audit baseline | Acceptance test |
|---|---|---|---|
| F01 | Reproducible Mac build | Missing icon and inconsistent helper paths | Build in a clean directory without a temporary icon, open the app and rerun the original 27 tests with real inputs. |
| F02 | Verified model acquisition | Real download passed | Show size, source, license information and digest. Reopen the downloaded model offline. |
| F03 | Local GGUF import and removal | Partial core implementation | Ask for consent when a reference digest is unavailable. Cancellation leaves no entry. Removing the managed copy preserves the original. |
| F04 | Download cancellation and recovery | UI blocks cancellation | Deliver cancellation during a live transfer. Interruption, full disk and a bad digest preserve a valid copy. Partial files never become active. |
| F05 | Load, capacity and unload | CPU works, inconsistent error state | Show estimated memory. A damaged model leaves the loading state. Load a valid model and unload it without restarting. |
| F06 | Metal and CPU | CPU only | Observe actual GPU layer use on the same model. Make the CPU recovery option visible when Metal is unavailable. |
| F07 | Load settings | Partial context control, other values fixed | Change the load fields in PRD §5. Effective values hold until applied and match the engine after reload. |
| F08 | Sampling and output | Greedy, fixed 64-token output | Verify each of temperature, Top-K, Top-P, seed, repeat penalty, output limit and stop strings reaches the engine. Distinguish natural completion from length limit. |
| F09 | Validate and save settings | Missing | Flag the invalid field, reset to defaults and restore model settings on relaunch. Keep chat and secrets out of persistent settings. |
| F10 | Local playground | Real core, WebView unverified | With the API and internet off, use a system prompt for a two-turn chat. Check ordered streaming, history clearing and context rejection. |
| F11 | Stop and retry | Cancellation can require reloading | Restore rejected drafts. Regenerate without duplicating a turn. Across ten cycles observe zero late tokens and zero orphaned helper processes at OS level. |
| F12 | Measurements and comparison | Some timing data | Compare effective settings, model, actual processor, first content, tokens/s, token counts, memory and finish reason across two runs. Mark unavailable measurements explicitly. |
| F13 | Local API and model listing | No product API | Default to no listener. After enabling, complete an authorized GET from an independent client. Stay closed if the port is occupied. |
| F14 | Text chat and streaming | Synthetic experiment | POST to the same model and receive real JSON and SSE. Check finish reason, exactly one normal [DONE] and capacity recovery after disconnect. |
| F15 | Shared capacity and data isolation | Local ticket exists | Exercise the PRD §7 error table. A simultaneous local and remote request shares one generation slot. Remote prompts and answers stay out of local chat. |
| F16 | API from a second device | Missing | An ordinary web server without OIN connects to a verified target. A wrong target receives neither credential nor prompt. The browser never receives the credential. |
| F17 | Revoke sharing | Missing | Stop an active remote stream and release the port. Revocation and a model change invalidate old permissions. Local chat continues. |
| F18 | Visibility of access | Partial UI | Show address, selected model, access scope and request origin. Match window and exit behavior to D5. |
| F19 | Privacy and resilience | Unmeasured | Search logs and persistent caches for synthetic credentials, prompts and responses. Expect zero matches and no unexpected outbound traffic. Recover from helper crash and sleep. |
| F20 | Private pilot installation | No package | Install on a second Mac without an SDK. Record package contents, licenses and test environment. Complete the main flow by keyboard and the PRD §9 demo. |

## P1 · Later candidates subject to approval

| ID | Feature | First acceptance example |
|---|---|---|
| F21 | Anthropic Messages | Obtain real text, streaming and documented errors from /v1/messages with an independent client. |
| F22 | Hugging Face search and additional model families | Verify a second family with quantization choice, template compatibility and license information. |
| F23 | Named presets and advanced loading | Save and restore two profiles. Explain unsupported KV cache and batch options. |
| F24 | Advanced sampling and structured output | Document additional supported fields and verify effective values and valid outputs. |
| F25 | Request queue and capacity policy | Test ordering, cancellation, timeout and local priority with two clients. |

An acceptance record includes feature ID, device, app version, model digest, steps, expected and observed results, and an evidence link. Record the status as passed, failed or untested.
