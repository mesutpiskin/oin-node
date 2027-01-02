# OIN Node for Linux and Windows x64

Extract the entire archive into a writable folder. Keep the executable, runtime and support files together. On Linux use a graphical session with Tk and libgomp available. On Windows use PowerShell and replace `./oin-node` with `.\oin-node.exe`.

1. Choose a trusted GGUF, or download the pinned starter into a new file with `./oin-node --starter starter.gguf`. Allow space for the model and runtime.
2. Launch `./oin-node` without arguments for the desktop. Select the model and start with CPU. The portable interface has fewer controls than the macOS app.
3. For headless service, set OIN_API_TOKEN in the process environment to a random URL-safe secret of 32–256 characters. Run `./oin-node --serve starter.gguf --port 8443 --context 2048 --threads 4`. Send a Bearer token to the local HTTP endpoint at `http://127.0.0.1:8443/v1/chat/completions` using model `oin-local`. Set stream to true for SSE. Stop with Ctrl+C. Keep the port private.

For NVIDIA systems with a compatible driver, run `./oin-node --install-cuda` once and then add `--device cuda` when serving. This downloads and checks the optional runtime. Installation checks do not establish GPU performance or driver compatibility. The standard CI smoke test runs inference on CPU.
