# OIN Node

OIN Node is the desktop client for Open Inference Network. Run Qwen2.5 Instruct or SmolLM2 Instruct locally on an Apple Silicon Mac, compare CPU and Metal inference, and optionally share a model over OpenAI-style chat and Anthropic-style text Messages APIs. Sharing is off by default. Local chat requires no central service.

**Desktop** · Apple Silicon, macOS 13.3 or later. The separate [portable client](portable/) targets Windows and Linux x64 with CPU and optional NVIDIA CUDA.

**Optional local services** · [Tools, embeddings and vision](extensions/) · [Keys, quotas and multi-provider gateway](gateway/). These run separately from the Mac desktop and bind to loopback. The gateway ledger uses test credits only.
**Models** · Qwen2.5 Instruct 0.5B and 1.5B, SmolLM2 Instruct 360M and 1.7B, downloaded separately

[Documentation](https://mesutpiskin.github.io/oin-node/) · [Build from source](#build-from-source) · [API](#api) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## Get started

For a published version, download `OIN-Node-macos-arm64.zip` and its `.sha256` file from [Releases](https://github.com/mesutpiskin/oin-node/releases). Run `shasum -a 256 -c OIN-Node-macos-arm64.zip.sha256` in the download directory before extracting the app. Continue at step 2 below. For development builds, start at step 1.

1. Choose a successful [macOS arm64 run](https://github.com/mesutpiskin/oin-node/actions/workflows/macos.yml) for your commit. Download and unpack its artifact. In the extracted folder run `shasum -a 256 -c OIN-Node-macos-arm64.zip.sha256`, then expand the inner ZIP. The app is ad hoc signed, without Developer ID signing or notarization. Gatekeeper may block it. Use a trusted build on a test Mac.
2. Open **Models**, download the pinned Qwen2.5 1.5B Instruct Q4_K_M from Hugging Face (1.12 GB), or import a trusted compatible GGUF. Use **All** to browse offline. **Search** matches text locally and contacts Hugging Face for matching pinned repositories. Use `is:saved`, `is:new`, `under:1` (decimal GB) or `offline:Qwen` to filter locally. Combine terms such as `is:new Qwen under:1.5`. The managed library lists file sizes and total storage. Check the license and quantization before downloading. Allow extra space for verification. No model ships in the archive.
3. Choose CPU or Metal and select **Load**. In **Local chat**, ask a question. Set temperature to zero, change output tokens from 8 to 64 and retry. Compare the last two runs. A length finish indicates an output cap. Context must cover both the formatted prompt and the requested output.
4. Use **API sharing** to start a session. Keep the token on the web server. By default closing the window or stopping sharing ends access. The OIN menu bar can keep the app running for this session. Hiding the window keeps sharing active. Use Stop sharing to revoke access or Quit OIN Node to exit. Reloading a model requires stopping sharing first.

## Profiles and structured output

Choose **Fast** for a 1024-token context and greedy decoding, **Balanced** for the default 2048-token context, or **Quality** for a 4096-token context and a larger response budget. These are starting points. Compare timing and answer quality on the same prompt. Select **Apply & reload** to change loading parameters. KV cache type and batch size are managed by the engine.

**Save as…** creates a named profile for use across models. Up to 32 unique names are stored locally. Loading settings and generation parameters are included. System instructions, stop strings, chat messages and credentials are excluded. **Restore settings** on a model still restores that model's last settings independently.

Under **More settings**, try Min-P at 0.05 with nonzero temperature. It filters candidates relative to the most probable token. Choose JSON and clear stop sequences to constrain the response to one JSON object. Output appears after validation. Increase the token budget if generation ends early.

## API

Use HTTP only on 127.0.0.1. For a private network, bind to the Mac's specific RFC 1918 IPv4 address. Transfer the displayed PEM certificate and session token over a trusted channel. Use the certificate as the trust anchor for this session and verify the IP. Do not disable TLS verification, expose the port publicly or send credentials to browser code. A new session changes both credentials. The model host processes remote prompts.

See the [independent Python web server and checks](qa/README.md). With the token supplied through OIN_API_TOKEN, a loopback request looks like this.

```sh
base=http://127.0.0.1:8443
model=$(curl -fsS -H "Authorization: Bearer $OIN_API_TOKEN" "$base/v1/models" | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"][0]["id"])')
curl -N -H "Authorization: Bearer $OIN_API_TOKEN" -H 'Content-Type: application/json' \
  -d "{\"model\":\"$model\",\"messages\":[{\"role\":\"user\",\"content\":\"Hello\"}],\"stream\":true}" \
  "$base/v1/chat/completions"
```

The OpenAI-style subset accepts system, user and assistant text, optional stream, temperature, top_p, max_tokens (1–2048) and stop (one string or up to four). Omit stream for JSON. SSE ends with one [DONE] on success. One generation is shared between local and remote clients. Limits include 128 KiB request bodies, 256 messages, 180 seconds per connection and 32 open connections. Errors include 400 for invalid input, 401 for missing or invalid credentials, 404 for unknown models, 429 while busy and 503 for engine failure.

See [Messages, structured output and queuing](qa/messages.md) for the text-only `/v1/messages` endpoint and advanced sampling. By default a busy node responds with HTTP 429. Both generation routes accept `X-OIN-Queue-Ms` to wait up to 30 seconds. At most eight remote requests can wait. Closing sharing cancels pending remote work.

## Build from source

Install Xcode Command Line Tools and Rust on an Apple Silicon Mac. CI uses Rust 1.101.0. From the repository root, run the packaging script. It downloads and verifies the pinned llama.cpp archives and builds the helper and Tauri app.

```sh
bash scripts/package-macos.sh
bash scripts/verify-macos-package.sh dist/macos-arm64/OIN-Node-macos-arm64.zip
```

## How it works

The [desktop UI](ui/) sends commands to the [Tauri application](src-tauri/). The [Rust core](native/) manages models, generation and API sessions. It delegates inference to a separate [llama.cpp helper](engine/README.md). The [QA tools](qa/README.md) exercise the client through its public API.

## Mac resource readings

The existing session summary refreshes about every three seconds while visible. GPU utilization covers the whole Mac. Available RAM is an estimate from free and inactive pages compared with physical memory. Compare this with peak helper RSS for the model process. Thermal is the macOS pressure level (Nominal, Fair, Serious or Critical), without a chip temperature in degrees.

On supported laptops running on battery, discharge power is voltage times current. Energy in Wh integrates adjacent visible samples during this app session. Missing readings and gaps over six seconds are excluded. Other applications and the display contribute to these values. A dash indicates unavailable data. Readings stay in memory and require no elevated access.


## Menu bar and updates

Use the **OIN** menu to show or hide the window, opt into background operation for this session, stop sharing or quit. The default check-free build offers **View releases**. Builds configured with the maintainer’s public key can check for version-bound signed updates on request or, when enabled, at startup. Installation requires confirmation. Finish transfers, stop sharing and unload the model first. See the [release setup](CONTRIBUTING.md#signed-macos-updates).
