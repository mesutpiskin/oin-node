# OIN Node

OIN Node is the desktop client for Open Inference Network. Run Qwen2.5 Instruct locally on an Apple Silicon Mac, compare CPU and Metal inference, and optionally share a model over an OpenAI-compatible API. Sharing is off by default. Local chat requires no central service.

**Platform** · Apple Silicon, macOS 13.3 or later.
**Model** · Qwen2.5 1.5B Instruct Q4_K_M, downloaded separately

[Build from source](#build-from-source) · [API](#api) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## Get started

For a published version, download `OIN-Node-macos-arm64.zip` and its `.sha256` file from [Releases](https://github.com/mesutpiskin/oin-node/releases). Run `shasum -a 256 -c OIN-Node-macos-arm64.zip.sha256` in the download directory before extracting the app. Continue at step 2 below. For development builds, start at step 1.

1. Choose a successful [macOS arm64 run](https://github.com/mesutpiskin/oin-node/actions/workflows/macos.yml) for your commit. Download and unpack its artifact. In the extracted folder run `shasum -a 256 -c OIN-Node-macos-arm64.zip.sha256`, then expand the inner ZIP. The app is ad hoc signed, without Developer ID signing or notarization. Gatekeeper may block it. Use a trusted build on a test Mac.
2. Open **Models**, download the pinned Qwen2.5 1.5B Instruct Q4_K_M from Hugging Face (1.12 GB), or import a trusted compatible GGUF. Only the reference model has been tested. Allow extra space for verification. No model ships in the archive.
3. Choose CPU or Metal and select **Load**. In **Local chat**, ask a question. Set temperature to zero, change output tokens from 8 to 64 and retry. Compare the last two runs. A length finish indicates an output cap. Context must cover both the formatted prompt and the requested output.
4. Use **API sharing** to start a session. Keep the token on the web server. Closing the window or stopping sharing ends access. Reloading a model requires stopping sharing first.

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

## Build from source

Install Xcode Command Line Tools and Rust on an Apple Silicon Mac. CI uses Rust 1.101.0. From the repository root, run the packaging script. It downloads and verifies the pinned llama.cpp archives and builds the helper and Tauri app.

```sh
bash scripts/package-macos.sh
bash scripts/verify-macos-package.sh dist/macos-arm64/OIN-Node-macos-arm64.zip
```

## How it works

The [desktop UI](ui/) sends commands to the [Tauri application](src-tauri/). The [Rust core](native/) manages models, generation and API sessions. It delegates inference to a separate [llama.cpp helper](engine/README.md). The [QA tools](qa/README.md) exercise the client through its public API.
