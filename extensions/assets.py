"""Pinned public GGUF files and llama.cpp runtime. Network use is explicit."""
import hashlib
from pathlib import Path
import os
import platform
import subprocess
import tempfile


QWEN = "Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9"
NOMIC = "nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/0188c9bf409793f810680a5a431e7b899c46104c"
SMOL = "ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/b9e4379657e1450d04d02eec8e345667265b0a00"
MODELS = {
    "tools": [(QWEN, "qwen2.5-1.5b-instruct-q4_k_m.gguf", 1117320736,
               "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e")],
    "embeddings": [(NOMIC, "nomic-embed-text-v1.5.Q4_K_M.gguf", 84106624,
                    "d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac")],
    "vision": [(SMOL, "SmolVLM-256M-Instruct-Q8_0.gguf", 175054528,
                "2a31195d3769c0b0fd0a4906201666108834848db768af11de1d2cef7cd35e65"),
               (SMOL, "mmproj-SmolVLM-256M-Instruct-Q8_0.gguf", 103769856,
                "7e943f7c53f0382a6fc41b6ee0c2def63ba4fded9ab8ed039cc9e2ab905e0edd")],
}
ARCHIVES = {
    ("Darwin", "arm64"): ("macos-arm64", "615d610946ca893197d29d6fe4fced29db4a65aafc06c6883617902cdf8b066c"),
    ("Linux", "x86_64"): ("ubuntu-x64", "20bc773e5520fd593df1cd7f51d9845f4b7e565296fbda940db739727358ba83"),
}


def archive():
    entry = ARCHIVES.get((platform.system(), platform.machine()))
    if not entry:
        raise ValueError("No pinned binary for this OS. Supply --server on a supported UNIX host.")
    target, digest = entry
    name = f"llama-b13368-bin-{target}.tar.gz"
    return f"https://github.com/ggml-org/llama.cpp/releases/download/b13368/{name}", name, digest


def verify(path, digest, size=None):
    if not path.is_file():
        raise ValueError(f"Missing {path.name}. Use fetch first.")
    if size is not None and path.stat().st_size != size:
        raise ValueError(f"Wrong size for {path.name}")
    sha = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            sha.update(chunk)
    if sha.hexdigest() != digest:
        raise ValueError(f"SHA-256 mismatch for {path.name}")
    return path


def download(folder, url, name, digest, size=None):
    path = folder / name
    if path.exists():
        verify(path, digest, size)
    else:
        with tempfile.TemporaryDirectory(dir=folder) as staging:
            temp = Path(staging) / name
            subprocess.run(["curl", "-q", "--proto", "=https", "--proto-redir", "=https",
                            "-fsSL", "--max-filesize", str(size or 64 * 1024 * 1024),
                            "--retry", "2", "--max-time", "900", "-o", str(temp), url], check=True)
            verify(temp, digest, size)
            os.replace(temp, path)
    print("Verified", name, flush=True)


def fetch(folder, mode, include_runtime=True):
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    if include_runtime:
        download(folder, *archive())
    for repo, name, size, digest in MODELS[mode]:
        download(folder, f"https://huggingface.co/{repo}/{name}", name, digest, size)


def unpack(folder, target):
    _, name, digest = archive()
    path = verify(folder / name, digest)
    subprocess.run(["tar", "-xzf", str(path), "-C", str(target), "--strip-components=1"], check=True)
    return target / "llama-server"
