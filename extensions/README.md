# Local inference extensions

This optional command-line companion serves a text model for function calls, an embedding model or an image model. Each process runs one mode, independent of the OIN desktop window. It starts a separate pinned llama.cpp b13368 server on a private UNIX socket and exposes only the documented JSON routes on 127.0.0.1. Closing the desktop window does not stop this process. Press Control-C in the runner terminal to end it.

Requirements include Apple Silicon macOS or Ubuntu x86-64, Python 3.9+, curl and tar. The runner uses the Python standard library. Models and runtime binaries are downloaded separately into `~/.cache/oin-extensions`. Choose another trusted directory with `--cache` on both commands.

| Mode | API model | Model file(s) | Approx. download |
|---|---|---|---|
| embeddings | oin-embeddings | [Nomic Embed Text v1.5](https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF), Q4_K_M | 84 MB |
| vision | oin-vision | [SmolVLM 256M Instruct](https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF), Q8_0 and matching Q8_0 projector | 279 MB |
| tools | oin-tools | [Qwen2.5 1.5B Instruct](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF), Q4_K_M | 1.12 GB |

The [asset list](assets.py) pins every model revision, size and digest and both [llama.cpp release](https://github.com/ggml-org/llama.cpp/releases/tag/b13368) archive digests. Review the publisher licenses before downloading. Fetch verifies existing files and stops on mismatches. Move a damaged file aside before retrying. Serve verifies the files again and runs offline. For an existing model file, pass its path with `--model` to serve. For vision, `--mmproj` overrides the projector path. Digests still have to match. Passing `--server` skips runtime downloading on fetch and uses a caller-trusted executable on serve. Only use that override with an independently verified b13368 installation.

## Start one mode

Run from the repository root. Change the mode for the other examples. Stop the previous runner first, or use a different unused port. Defaults are CPU, port 8765, 4 threads, 4096 context tokens and one request at a time. Use `--device gpu` to request automatic offload on a supported GPU build. Actual offloading depends on the runtime and hardware.

```sh
mode=embeddings
python3 -B extensions/runner.py fetch --mode "$mode"
python3 -B extensions/runner.py serve --mode "$mode" --port 8765
```

Wait for the Ready line. In another terminal, replace the placeholder with the private token file path printed by the runner. A new token is generated each launch. Alternatively, provide a fresh random secret via `OIN_EXTENSION_TOKEN` before launching the runner (32–128 URL-safe letters, digits, hyphens or underscores). Never put secrets in source code, prompts or frontend scripts. Keep the endpoint on loopback and avoid port forwarding.

```sh
base=http://127.0.0.1:8765
token=$(cat /path/from/runner/client-token)
curl -fsS "$base/v1/models" -H "Authorization: Bearer $token"
```

## Embeddings

Run in embeddings mode. A string or batch of up to 16 strings returns normalized 768-dimensional vectors. Choose task prefixes appropriate to the intended comparison.

```sh
curl -fsS "$base/v1/embeddings" -H "Authorization: Bearer $token" \
  -H 'Content-Type: application/json' \
  -d '{"model":"oin-embeddings","input":["search_document: Paris is in France.","search_query: Where is Paris?"]}'
```

## Function calls

Run in tools mode. Supply up to eight named functions with flat string, boolean, integer or number parameters. Use auto, required or none for tool choice. Read `choices[0].message.tool_calls`. Validate the selected name, parse the arguments as JSON, verify types and permissions, and obtain any necessary approval in your application. The runner never executes a generated call. To return a result, keep the same tools and append the assistant message and a tool message with the matching call ID. Include one result per call. Set `tool_choice` to `none` to ask for a final text answer. The [smoke test](smoke.py) demonstrates the round trip with a synthetic result.

```sh
curl -fsS "$base/v1/chat/completions" -H "Authorization: Bearer $token" \
  -H 'Content-Type: application/json' -d '{
  "model":"oin-tools",
  "messages":[{"role":"user","content":"Use get_temperature to check the weather in Paris."}],
  "tools":[{"type":"function","function":{
    "name":"get_temperature","description":"Current temperature for a city",
    "parameters":{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}
  }}],
  "tool_choice":"required"
}'
```

## Image input

Run in vision mode. Supply one trusted inline PNG, at most 2048 × 2048 pixels, with a question. Remote URLs and file references are rejected. The entire JSON body must fit within 4 MiB after base64 encoding. This small model can produce incorrect descriptions. Inspect the image yourself when accuracy matters.

```sh
python3 -c '
import base64, json, sys
png = base64.b64encode(open(sys.argv[1],"rb").read()).decode()
parts = [{"type":"image_url","image_url":{"url":"data:image/png;base64," + png}},
         {"type":"text","text":"Describe the image briefly."}]
print(json.dumps({"model":"oin-vision","messages":[{"role":"user","content":parts}]}))
' example.png | curl -fsS "$base/v1/chat/completions" \
  -H "Authorization: Bearer $token" -H 'Content-Type: application/json' --data-binary @-
```

## Limits and verification

Chat accepts up to 32 messages and 1–1024 output tokens, with a default of 128. Streaming is unsupported. Other than vision, requests are capped at 128 KiB. HTTP 400 signals invalid input or a model rejection, 401 failed authentication, 404 a route unavailable in the current mode, 413 an oversized body, and 503 an unavailable inference process. Stop and restart the runner if the child exits. Keep the token file private, then run `unset token` in the client shell after shutdown.

```sh
python3 -B -m unittest discover -s extensions
for mode in embeddings vision tools; do
  python3 -B extensions/runner.py fetch --mode "$mode"
  python3 -B extensions/smoke.py --mode "$mode"
done
```

The smoke test starts each service on a temporary loopback port. It checks missing and incorrect credentials, model discovery, actual vectors, named function arguments, rejection of external images, recognition of generated red and blue test squares and listener shutdown. No personal documents are used.
