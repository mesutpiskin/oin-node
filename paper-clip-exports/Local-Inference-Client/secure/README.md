# D · Historical Rust secure-session experiment

The narrow macOS experiment passed on 28 December 2026. Five integration tests contained two separate ten-cycle loops. They used a synthetic model list and fixed JSON response. The report below records the original scope and integration gaps. The product API, model/GPU, UI and release verification were separate work. See the [application README](../README.md) for the current product.

## Verification on 28 December 2026

The team built the source on macOS arm64 27.3.1 and ran real processes including a separate client. brew-test-results.txt recorded five passes. ten_cycles_and_negative_cases exercised ten enable/disable and GET/POST cycles. ten_cycles_zero_http_to_wrong_receiver exercised ten listener replacement and redirect cycles. A wrong certificate, a changed receiver after GET and a 307 target each received zero decrypted HTTP bytes. Missing/incorrect/stale bearer, Origin, occupied port, close/Drop, separate anonymous pipe and damaged/oversized pipe input checks passed. Fmt and Clippy --all-targets -- -D warnings passed in brew-fmt-results.txt and brew-clippy-results.txt. These completed runs superseded the environment blockers in the earlier records.

The official Homebrew formula API provided the arm64_sequoia libiconv 1.19.1 bottle. Its SHA-256 matched 5ca919781f43941f0f3c625abd01f858a0e7e381c0f369a60f564391083d5aa2. The team did not independently verify a signature. It copied only the real static libiconv.a into .tools/darwin-libs/ to resolve the previous -liconv failure. It used no stubs, skipped symbol checks or system configuration changes. Formula metadata was stored in .tools/libiconv-formula.json. License files stayed in the extracted bottle. The test binary incorporated the third-party library and was not published. [Pinned Homebrew bottle](https://ghcr.io/v2/homebrew/core/libiconv/blobs/sha256:5ca919781f43941f0f3c625abd01f858a0e7e381c0f369a60f564391083d5aa2)

To reproduce the historical environment, prepare the Rust/Zig tools, unpack the verified bottle under .tools/libiconv-bottle/ and copy libiconv/1.19.1/lib/libiconv.a to .tools/darwin-libs/libiconv.a. At the task root run `source secure/tooling/lld-env.sh` and the fmt/clippy/test commands below with --offline. A machine with a standard SDK can use normal linking. The xcrun SDK discovery warning persisted during the original experiment. Full Apple SDK desktop, Windows and Linux runs remained unverified.

Explicit SPKI digest matching, live session revocation/renewal races, a production HTTP layer and privacy/network audits remained open after D. The prototype product API stayed off.

## Running the separate experiment

Use Rust and the platform C compiler, SDK and linker. The original arm64 workspace installed stable Rust 1.101.0, rustfmt and Clippy under .tools from static.rust-lang.org without changing system settings.

From the original task root:

```sh
export RUSTUP_HOME="$PWD/.tools/rustup"
export CARGO_HOME="$PWD/.tools/cargo"
.tools/cargo/bin/cargo fmt --manifest-path secure/Cargo.toml --check
.tools/cargo/bin/cargo clippy --locked --manifest-path secure/Cargo.toml --all-targets -- -D warnings
.tools/cargo/bin/cargo test --locked --manifest-path secure/Cargo.toml
```

With a standard installation, run cargo directly and retain Cargo.lock. Add --offline after dependency acquisition. Tests open temporary loopback listeners.

## Components and integration boundary

- src/lib.rs provided a reusable synthetic Session and Grant. It bound the IPv4 loopback port before generating an rcgen certificate and a random 256-bit session bearer. It used rustls HTTPS, a three-second connection timeout, an 8,192-byte header limit, Host/Origin checking and listener closure on Drop or close.
- src/bin/client.rs accepted a Grant of at most 16,384 bytes through a trusted parent's anonymous stdin pipe. It printed GET/POST statuses and generic errors. Secrets stayed out of argv, environment, clipboard and disk. The parent selected the executable and managed the pipe.
- The client trusted only the Grant certificate, disabled system roots, proxying, redirects, early data, automatic retries and idle connection pooling, and used numeric IPv4. Each call established a new client/TLS connection.
- The selecting process was responsible for providing a Grant for the live session only. The historical handoff required evidence for D before product integration.

## Executed checks

| Test | Expected result | Status on 28 December |
|---|---|---|
| Session, ten enable/disable cycles | GET/POST 200 on each cycle | Passed |
| Missing/incorrect bearer, Origin, occupied port | 401/403, second bind fails | Passed |
| Stale certificate / bearer | TLS rejection / 401 | Passed |
| Receiver replaced after GET, ten cycles | Old Grant GET/POST fail, zero decrypted HTTP bytes at receiver | Passed |
| Wrong receiver certificate | Request fails, zero decrypted HTTP bytes at receiver | Passed |
| GET/POST 307 redirect | Returns 307, zero HTTP bytes at destination | Passed |
| Separate client anonymous pipe | Exactly two 200 lines | Passed |
| close / Drop | GET/POST to old destination fail | Passed |
| Malformed / oversized pipe input | Generic error, no input content in output | Passed |

The receiver counted application bytes read after TLS. Zero meant neither credential nor body reached it. The count excluded TLS handshake traffic. The evidence came from executing the tests.

## Initial results on 27 December 2026, macOS arm64

- Official workspace rustfmt/Clippy installation completed (tooling-results.txt).
- cargo fmt --check passed with empty fmt-results.txt and exit 0. It checked syntax and formatting.
- cargo metadata --locked --offline --no-deps passed and read manifest targets.
- cargo clippy --locked --offline --all-targets -- -D warnings was blocked by the environment before application analysis (clippy-results.txt).
- cargo test --locked --offline was blocked before tests started (test-results.txt).
- xcrun reported an invalid active developer path at /Library/Developer/CommandLineTools. A dependency build script could not link with cc. The team installed no system component.
- Windows and Linux were untested. The zero-secret/body result for a wrong recipient still lacked evidence on that date.

## Integration work left by the experiment

The experiment used rustls, reqwest and rcgen. Its manual HTTP header parser handled the synthetic routes. It did not read or validate a POST body. The handoff proposed a production HTTP parser, body/concurrency bounds and constant-time bearer comparison for integration.

Trust used a single certificate. Separate explicit SPKI digest matching remained open. A Grant did not represent a revocable live session. Credential rotation, concurrent revocation/crash cases, log/cache checks and network capture remained to be completed. The product header and body contract exceeded D's scope.

The original next step was to finish SPKI and live-revocation behavior in product integration and verify the new conditions. The owner had answered the tool installation question. Linking was resolved for D. Process isolation assumed a trusted operating system, and arbitrary third-party clients required separate validation against the trust contract.

## Zig experiment on 27 December 2026

The team downloaded the [official 0.15.2 aarch64-macos archive](https://ziglang.org/download/0.15.2/zig-aarch64-macos-0.15.2.tar.xz) from the [Zig index](https://ziglang.org/download/index.json). SHA-256 matched the official HTTPS index at 3cc2bab367e185cdfb27501c4b30b1b0653c28d9f73df8dc91488e66ece5fa6b. No independent signature was checked. Zig reported 0.15.2. System settings stayed unchanged.

CC and the Rust target linker used .tools/zig-cc. AR used .tools/zig-ar. The wrapper mapped arm64-apple-macosx to aarch64-macos and removed Rust's -arch arm64 for Zig's native arm64 target. TMPDIR and Zig caches lived in the workspace. Wrapper copies under tooling/ belonged in the same .tools directory as Zig.

After fixing the initial architecture name and temporary directory errors, Zig built ring C/assembly objects and libring_core without an Apple SDK. Clippy and cargo test stopped while linking a dependency proc macro with `error: unsupported linker arg: -exported_symbols_list`. The team retained the symbol visibility option. zig-clippy-results.txt and zig-test-results.txt recorded exit 101 for both commands. Application analysis and ten-cycle tests had not started.

In addition to the Rust environment variables above, the historical run exported:

```sh
export TMPDIR="$PWD/.tools/tmp"
export ZIG_GLOBAL_CACHE_DIR="$PWD/.tools/zig-cache"
export ZIG_LOCAL_CACHE_DIR="$PWD/.tools/zig-cache/local"
export CC="$PWD/.tools/zig-cc"
export AR="$PWD/.tools/zig-ar"
export CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER="$PWD/.tools/zig-cc"
```

It repeated Clippy and tests with --offline. Product desktop integration with the Apple SDK and tests with the standard Apple linker remained unverified. A compatible macOS linker was still needed. The team requested no reinstall, preserved the previous archive, kept the product API disabled and published no release.

## rust-lld follow-up on 27 December 2026

A narrow proc-macro experiment overcame the earlier -exported_symbols_list blocker. The Rust distribution's rust-lld -flavor darwin -help listed support. Stable rustc used `-C linker-flavor=ld64.lld`, as the darwin-lld name was unstable. The proc macro linked with Zig's libSystem.tbd and workspace-only libc.tbd/libm.tbd symlinks. consumer.rs loaded it and produced metadata (exit 0). This tested only a subset of the complete Apple SDK.

Application type checking ran for the first time. ServerConfig selected the ring provider explicitly. The ring PQ warning used a documented allow local to this experiment. Reqwest exposed tls_early_data only for HTTP/3, so that call was removed. HTTP/3 was disabled and early data was disabled by default on the selected rustls path. cargo clippy --locked --offline --all-targets -- -D warnings passed.

Test linking initially stopped on Zig UBSan runtime symbols. The team repeated a conventional, uninstrumented C build with CFLAGS=-fno-sanitize=undefined. Sanitizer validation was untested. The next failure was `rust-lld: error: library not found for -liconv`. Ten-cycle and negative cases had not run. The xcrun/SDK access problem remained. The team did not infer that reinstalling was necessary or use a fake libiconv stub or skipped symbol resolution.

For historical reproduction, symlink libc.tbd and libm.tbd in .tools/darwin-libs to ../zig-aarch64-macos-0.15.2/lib/libc/darwin/libSystem.tbd. At task root run `source secure/tooling/lld-env.sh`, then the cargo commands above. Evidence was recorded in lld-help.txt, lld-probe-results.txt, lld-probe-load-results.txt, lld-clippy-results.txt and lld-test-results.txt. Proc-macro sources were under tooling/lld-probe/. Windows/Linux and Apple SDK desktop checks had not run. The product API stayed off. The original archive remained a historical version, with a separate new archive delivered.
