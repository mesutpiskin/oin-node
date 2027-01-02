# Independent HTTP acceptance test

The consumer requires Python 3.9 or later and its standard library. Only the provider needs the model and OIN.

From the repository root, set `LIC_TEST_MODEL` to the absolute path of the verified GGUF and `LIC_TEST_HELPER` to the built inference-helper executable. Run:

```sh
cargo build --locked --manifest-path "native/Cargo.toml" --example pilot
python3 qa/check_api.py --driver "native/target/debug/examples/pilot"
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

## Private HTTPS acceptance on a second device

Use two devices on one authorized private network. On the provider, load Qwen with a 2048-token context and start sharing on the intended private IPv4 interface. Transfer this session's certificate PEM and token to the second device through a trusted channel. Save the PEM outside the repository. Copy the Python files from this directory to the second device and run the following command there with the displayed host and port.

```sh
python3 check_private.py --endpoint https://192.168.1.10:8080 --ca-file session.pem
```

Enter the bearer token at the hidden prompt. The check verifies the certificate and IP address, expects HTTP 401 without credentials, lists the model, checks JSON and SSE, and asks a separate loopback-only web server for an answer. When prompted, stop sharing on the provider and press Enter on the second device. Only a refused TCP connection passes the final check. A timeout is inconclusive. Confirm that a fresh local chat still works on the provider. Record the two device types and pass/fail results without credentials, endpoint or prompt content.

The automated equivalent runs on one Mac with `python3 qa/check_tls.py "native/target/debug/examples/pilot"`. It additionally verifies that a previous session's certificate fails after restart. The HTTP driver tests occupied ports, both directions of local and remote contention, isolation of remote output from local chat events, and completion of active local generation while sharing shuts down.

## Desktop and offline regressions

Run from the repository root with Node 24. The simulated desktop tests use the production HTML and JavaScript with an in-memory IPC adapter. They never bind a port.

```sh
npm ci --prefix qa/desktop --ignore-scripts
node --test ui/*.test.mjs qa/desktop/*.test.mjs
```

With the absolute model and helper paths set as above, run the offline checks. The excluded test starts a real Hugging Face download and cancels it at one percent.

```sh
cargo test --locked --manifest-path native/Cargo.toml --test model_management -- --ignored --skip cancel_in_progress_publisher_download --test-threads=1
```

## Additional acceptance checks

Use the [pilot prerequisites](../CONTRIBUTING.md) with absolute paths. Run one check at a time on memory-constrained Macs.

```sh
OIN_DEVICE=Metal python3 -B qa/check_messages.py --driver native/target/debug/examples/pilot
OIN_DEVICE=Metal python3 -B qa/check_privacy.py
OIN_DEVICE=Metal cargo test --locked --manifest-path native/Cargo.toml --lib constrained_json -- --ignored
```

The privacy probe samples sockets with lsof, checks the pilot's stderr and isolated non-model files for synthetic markers and briefly pauses only its own helper. Short-lived connections may escape sampling. The probe does not inspect the WebView, unified logs or OS power transitions.

For desktop acceptance on a test Mac, use keyboard navigation to select a model and a quantization, load, save and restore a profile, send and cancel a message, then stop sharing. Repeat at 200% zoom with VoiceOver, checking focus, labels and status announcements. With a test model loaded and sharing off, sleep and wake the Mac, then verify a fresh answer or explicit recovery followed by a successful reload. Record chip, OS, revision and outcomes without session data. A second Mac is required for physical pairing and clean installation acceptance.

## Gateway integration

After building the pilot and setting absolute helper and model paths, run:

```sh
python3 -B -m unittest discover -s gateway
OIN_DEVICE=Metal python3 -B qa/check_gateway.py --driver native/target/debug/examples/pilot --providers 2
```

The test starts two independent local model processes. Use one provider on memory-constrained machines. It verifies separate admin, provider and consumer credentials, model selection, real token counts, quota enforcement, rotation, revocation, duplicate sandbox event handling and explicit credit limits. It uses an in-memory ledger. No money moves. Both processes share the same physical Mac.
