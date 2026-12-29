# Independent HTTP acceptance test

The consumer requires Python 3.9 or later and its standard library. Only the provider needs the model and OIN.

From the repository root, set `LIC_TEST_MODEL` to the absolute path of the verified GGUF and `LIC_TEST_HELPER` to the built inference-helper executable. Run:

```sh
src=paper-clip-exports/Local-Inference-Client
cargo build --locked --manifest-path "$src/native/Cargo.toml" --example pilot
python3 qa/check_api.py --driver "$src/native/target/debug/examples/pilot"
```

The check connects only over loopback. It exercises missing and incorrect credentials, model listing, invalid fields and excessive context, JSON, SSE, simultaneous requests and recovery after disconnect. With the driver, it also stops sharing during an active stream, checks that the port closed, runs local inference, and attempts access with the previous credential after a restart. The macOS driver check also terminates its own verified helper process and expects an HTTP 503 followed by an empty model list. Each successful group prints one line.

## Using an open sharing session

Set `OIN_API_TOKEN` in the consumer's environment to the credential from the app. To check a running loopback endpoint:

```sh
python3 qa/check_api.py --endpoint http://127.0.0.1:8080
```

To interact with the independent web server, run:

```sh
python3 qa/consumer.py --endpoint http://127.0.0.1:8080 --port 8000
```

From a separate terminal, send a question to the web server. The caller needs no OIN credential.

```sh
curl -fsS http://127.0.0.1:8000/ask \
  -H 'Content-Type: application/json' -d '{"prompt":"Count from one to five."}'
```

The web server listens on its device's loopback interface, lists the provider's active model, sends the request to OIN and returns the answer text. For an authorized pilot on a second device, the consumer also supports verified HTTPS endpoints with an optional `--ca-file` for a private certificate authority. A same-Mac run leaves physical two-device network and installation acceptance open.
