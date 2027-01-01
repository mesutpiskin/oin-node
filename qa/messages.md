# Text Messages, structured output and queueing

The same sharing session serves both APIs. Use the model ID from `GET /v1/models` and the session credential. Use loopback for the following examples. On private networks use HTTPS with the current session certificate and IP verification. Stop sharing to revoke access and discard queued work.

## Messages

Send `POST /v1/messages` with `anthropic-version: 2023-06-01`, JSON content and either `x-api-key` or `Authorization: Bearer`. Providing both credentials or duplicate credentials fails authentication. This is a local text subset of the [Messages API](https://platform.claude.com/docs/en/api/messages/create). No request goes to Anthropic.

```sh
base=http://127.0.0.1:8443
model=$(curl -fsS -H "Authorization: Bearer $OIN_API_TOKEN" "$base/v1/models" | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"][0]["id"])')
curl -N "$base/v1/messages" -H "x-api-key: $OIN_API_TOKEN" \
  -H 'anthropic-version: 2023-06-01' -H 'Content-Type: application/json' \
  -d "{\"model\":\"$model\",\"messages\":[{\"role\":\"user\",\"content\":\"Hello\"}],\"max_tokens\":32,\"stream\":true}"
```

Required fields are `model`, `messages` and `max_tokens` (1–2048). Begin and end with a user turn. Supply a system instruction separately as `system`. User, assistant and system content can be a string or an array of `{"type":"text","text":"Hello"}` blocks. Adjacent turns from the same role are joined with a newline. The 256-message limit includes any system instruction after normalization. Tools, media, assistant prefills, prompt caching and token-count endpoints are unsupported. Optional fields include `temperature` (0–1), `top_p` (above 0 through 1), `top_k` (0–200), `stop_sequences` (up to four strings of 1–128 bytes each) and `stream`.

Omit `stream` for a JSON message with a single assistant text block, token usage, stop reason and any matched stop sequence. Streaming uses [named SSE events](https://platform.claude.com/docs/en/build-with-claude/streaming) in order from `message_start` through one text block, `message_delta` and `message_stop`. A generation error after the stream starts produces an error event. Before streaming, errors use `{"type":"error","error":{"type":"...","message":"..."}}`. Codes are 400 for invalid inputs, 401 for authentication failure, 404 for an unknown model, 429 for capacity and 503 for unavailable inference.

## Chat completions

`POST /v1/chat/completions` also accepts `top_k` (0–200), `min_p` (0–1), `repeat_penalty` (0.1–2), `seed` (0–4294967294) and `response_format` with type `text` or `json_object`. JSON object mode rejects stop markers. Ask for a specific JSON object in the prompt and allow enough tokens. The server checks the entire generated object before sending content, even for SSE. Truncation or invalid JSON returns HTTP 422 with code `INCOMPLETE_JSON`. Increase the token limit and try again. JSON Schema constraints are unsupported.

## Queue policy

Both text routes share one active generation. Requests normally receive HTTP 429 immediately on contention. Include `X-OIN-Queue-Ms: 5000` to wait up to five seconds. The allowed range is 1–30000 milliseconds, inclusive. At most eight remote requests wait in FIFO order after parsing. A full queue or expired wait returns 429 with `queue_full` or `queue_timeout`. Requests without this header cannot jump the queue. Local chat can claim an idle engine directly, including during a short grace period after queued work observes the engine become idle. Active generation is never preempted. A disconnected client releases its place when the server observes the disconnect. The 180-second connection deadline includes admission and generation.

## Independent check

With the environment and pilot executable from [Contributing](../CONTRIBUTING.md), run the following on the host. The script binds only to loopback.

```sh
OIN_DEVICE=CPU python3 -B qa/check_messages.py --driver native/target/debug/examples/pilot
```
