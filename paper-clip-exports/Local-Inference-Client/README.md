# OIN Node source

OIN Node runs compatible GGUF text models on Apple Silicon and can share the loaded model with an authorized HTTP client. The desktop application uses Tauri, a Rust core, and a separate C++ inference process linked to llama.cpp.

## Build on an Apple Silicon Mac

Install the Apple Command Line Tools, Rust 1.101.0, and Node.js 24. Run from this directory.

```sh
bash scripts/package-macos.sh
```

The script checks the SHA-256 of both pinned llama.cpp archives, compiles the ARM64 helper, and uses the pinned Tauri CLI and Cargo lockfile to build `OIN Node.app`. It verifies the archive, checksum, and packaged helper before placing the files in `dist/macos-arm64/`. The bundle declares macOS 13.3 as its minimum system version.

The application has an ad hoc signature without Developer ID signing or notarization. macOS may require approval in Privacy & Security before first launch.

To check a downloaded build, keep `OIN-Node-macos-arm64.zip` and `OIN-Node-macos-arm64.zip.sha256` together and pass the ZIP to `scripts/verify-macos-package.sh`. The check validates the checksum, ARM64 binaries, bundled libraries, icon, llama.cpp license, signature, and helper startup after extraction.

## Tests

```sh
node --test ui/*.test.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path secure/Cargo.toml
```

`secure/` contains the earlier isolated HTTPS prototype. The product API is in `native/`. The GitHub Actions workflow builds and tests on macOS ARM64. Pushes to `main` and manual runs additionally upload the application archive, SHA-256, and test summaries. A separate Python HTTP client runs against real CPU inference with the extracted helper. Metal requires a separate run on a Mac with an available GPU.

Real engine tests require the Qwen model and prepared helper. Download Qwen with the app or use the pinned publisher URL in `native/src/acquisition.rs`. The expected Q4_K_M file is 1,117,320,736 bytes with SHA-256 `6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e`. The package has no model files.

```sh
bash scripts/prepare-helper-macos.sh
export LIC_TEST_HELPER="$PWD/dist/engine/inference-helper"
export LIC_TEST_MODEL="/path/to/qwen2.5-1.5b-instruct-q4_k_m.gguf"
cargo test --locked --manifest-path native/Cargo.toml --test real_engine --test real_backend -- --ignored
cargo build --locked --manifest-path native/Cargo.toml --example pilot
OIN_DEVICE=CPU python3 -B ../../qa/check_api.py --driver native/target/debug/examples/pilot
```

Set `OIN_DEVICE=Metal` for the same independent API check with GPU inference. Keep the model on the same filesystem as the test temporary directory so that the pilot can hard-link it.

The real acquisition test downloads the pinned model again and checks verified registration.

```sh
cargo test --locked --manifest-path native/Cargo.toml --test real_acquisition -- --ignored
```
