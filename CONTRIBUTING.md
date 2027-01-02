# Contributing to OIN Node

This repository covers the desktop client, its local inference helper, packaging and tests. Keep changes focused on one user-visible problem. For a bug, include the macOS version, chip, model and CPU or Metal selection, then describe how to reproduce it with a non-sensitive prompt.

## Local checks

From the repository root, use Node.js 24 for the UI and simulated desktop tests. These run without a model.

```sh
npm ci --prefix qa/desktop --ignore-scripts
node --test ui/*.test.mjs qa/desktop/*.test.mjs
```

On Apple Silicon, install Xcode Command Line Tools and Rust. Run the core tests and verify that the desktop app builds with the helper.

```sh
cargo test --locked --manifest-path native/Cargo.toml
bash scripts/prepare-helper-macos.sh
cargo check --locked --manifest-path src-tauri/Cargo.toml
```

## Real inference
Real engine tests require the Qwen model and prepared helper. Download Qwen with the app or use the pinned publisher URL in `native/src/acquisition.rs`. The expected Q4_K_M file is 1,117,320,736 bytes with SHA-256 `6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e`. The package has no model files.

```sh
bash scripts/prepare-helper-macos.sh
export LIC_TEST_HELPER="$PWD/dist/engine/inference-helper"
export LIC_TEST_MODEL="/path/to/qwen2.5-1.5b-instruct-q4_k_m.gguf"
cargo test --locked --manifest-path native/Cargo.toml --test real_engine --test real_backend -- --ignored
cargo build --locked --manifest-path native/Cargo.toml --example pilot
OIN_DEVICE=CPU python3 -B qa/check_api.py --driver native/target/debug/examples/pilot
```

Set `OIN_DEVICE=Metal` for the same independent API check with GPU inference. Keep the model on the same filesystem as the test temporary directory so that the pilot can hard-link it.

The real acquisition test downloads the pinned model again and checks verified registration.

```sh
cargo test --locked --manifest-path native/Cargo.toml --test real_acquisition -- --ignored
```

## Pull requests

Include the problem, the change and the checks you ran. Mark untested hardware explicitly. For UI changes, include a screenshot with private data removed. For changes to sharing, run the relevant [HTTP or TLS checks](qa/README.md). Keep model files, credentials and generated builds out of the patch.

## Release process

Pushing a version tag such as `v0.1.0` triggers the macOS package and inference checks. When they pass, Actions creates a draft GitHub release with the tested ZIP, SHA-256 file and test report. Review the assets and release notes before publishing. Ordinary branch pushes and pull requests never create releases.

## Signed macOS updates

The menu bar offers release browsing by default. Automatic startup checks are opt-in and require a build with a trusted updater key. This signature is independent of Apple Developer ID signing and notarization. No release key ships in the repository.

1. A maintainer generates an encrypted Tauri updater key outside the checkout using the pinned Tauri CLI signer. Keep the private key and password in a protected release environment. Back up the key before distributing a build.
2. Set the Actions variable `OIN_UPDATE_PUBLIC_KEY` to the public key file contents and set repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` for trusted version tags. Restrict who can push tags and modify release workflows. For a local build export only the public key.
3. Match the tag to the version in `src-tauri/tauri.conf.json`. A tag build first tests the application ZIP. The signing step then produces a tarball, detached signature and latest.json for darwin-aarch64. A missing or mismatched key fails this step when a public key is configured.
4. Check the draft, test an upgrade from the previous signed version on a test Mac and publish only after acceptance. The updater uses the latest published release. It requires a signed version, matching download path, user consent and an idle node with sharing off. Without a published signed feed the client cannot install updates.

Run `cargo test --locked --manifest-path src-tauri/Cargo.toml` after preparing the helper. The local test checks update eligibility. Do not use production credentials in pull request jobs.
