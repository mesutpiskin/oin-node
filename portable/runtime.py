"""Download only versioned, digest-pinned runtime archives. No model in the build."""
import argparse
import hashlib
import os
from pathlib import Path, PurePosixPath
import platform
import shutil
import sys
import tarfile
import tempfile
import time
from urllib.error import URLError
from urllib.request import urlopen
import zipfile

TAG = "b13368"
RELEASE = f"https://github.com/ggml-org/llama.cpp/releases/download/{TAG}/"
ASSETS = {
    ("linux", "cpu"): [
        ("llama-b13368-bin-ubuntu-x64.tar.gz", "20bc773e5520fd593df1cd7f51d9845f4b7e565296fbda940db739727358ba83"),
    ],
    ("win32", "cpu"): [
        ("llama-b13368-bin-win-cpu-x64.zip", "6ddc1b22f4d41c191097cb1474e6ccc64d76f006c2b178cb04c61e64cddc103f"),
    ],
    ("linux", "cuda"): [
        ("llama-b13368-bin-ubuntu-cuda-12.8-x64.tar.gz", "ded84158a9ea5af84349398dee449a17ab266584a2aa77ddfd1cf8dd7729cf82"),
        ("cudart-llama-b13368-bin-ubuntu-cuda-12.8-x64.tar.gz", "c9bd3c9415eecbd5295e160845264d153e6715977be83b3469130d2900f5bc22"),
    ],
    ("win32", "cuda"): [
        ("llama-b13368-bin-win-cuda-12.4-x64.zip", "3295675782a69300436556f588fc56c3bd09200c6c9a259aca1114c0bcd56654"),
        ("cudart-llama-bin-win-cuda-12.4-x64.zip", "8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6"),
    ],
}
LICENSE = (
    "https://raw.githubusercontent.com/ggml-org/llama.cpp/7b923e60af99239b876f33c192b736623ab573cf/LICENSE",
    "94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d",
)
STARTER = (
    "https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct-GGUF/resolve/"
    "593b5a2e04c8f3e4ee880263f93e0bd2901ad47f/smollm2-360m-instruct-q8_0.gguf",
    "48ab3034d0dd401fbc721eb1df3217902fee7dab9078992d66431f09b7750201",
)


def fetch(url, digest, output):
    """Stage into the same filesystem. Never replace a pre-existing destination."""
    output = Path(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        temporary = Path(work) / "download"
        for attempt in range(3):
            try:
                sha = hashlib.sha256()
                with urlopen(url, timeout=90) as source, temporary.open("wb") as target:
                    if source.status != 200 or not source.geturl().startswith("https://"):
                        raise ValueError("Expected an HTTPS download")
                    while block := source.read(1024 * 1024):
                        if target.tell() + len(block) > 700 * 1024 * 1024:
                            raise ValueError("Unexpected archive size")
                        sha.update(block)
                        target.write(block)
                break
            except (URLError, TimeoutError, ConnectionError):
                if attempt == 2:
                    raise RuntimeError("Download unavailable. Check the connection and retry.") from None
                time.sleep(2 ** attempt)
        if sha.hexdigest() != digest:
            raise ValueError("SHA-256 verification failed")
        # The verified bytes become visible together. A pre-existing file wins.
        os.link(temporary, output)


def selected(name):
    return (name in ("llama-server.exe", "llama-server") or
            name.lower().startswith(("license", "notice", "copying")) or
            name.endswith(".dll") or ".so" in name)


def unpack(archive, destination):
    """Flatten library names. Skip every executable except the server."""
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as bundle:
            for member in bundle.infolist():
                name = PurePosixPath(member.filename).name
                if selected(name) and not member.is_dir():
                    with bundle.open(member) as source, (destination / name).open("xb") as target:
                        shutil.copyfileobj(source, target)
    else:
        with tarfile.open(archive, "r:gz") as bundle:
            for member in bundle:
                name = PurePosixPath(member.name).name
                if not selected(name):
                    continue
                out = destination / name
                if member.issym():
                    link = PurePosixPath(member.linkname).name
                    if not selected(link):
                        raise ValueError("Unexpected link in runtime")
                    out.symlink_to(link)
                elif member.isfile():
                    with bundle.extractfile(member) as source, out.open("xb") as target:
                        shutil.copyfileobj(source, target)
                    out.chmod(0o755)
        if any(p.is_symlink() and not p.is_file() for p in destination.iterdir()):
            raise ValueError("Incomplete runtime library links")


def install(device, destination):
    if platform.machine().lower() not in ("x86_64", "amd64") or (sys.platform, device) not in ASSETS:
        raise RuntimeError("Choose an x64 Windows or Linux host")
    destination = Path(destination)
    if destination.exists():
        raise FileExistsError("Runtime already installed. Use a clean directory.")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        out = Path(tmp) / "runtime"
        out.mkdir()
        for name, sha in ASSETS[sys.platform, device]:
            archive = Path(tmp) / name
            fetch(RELEASE + name, sha, archive)
            unpack(archive, out)
            archive.unlink()
        if not (out / "LICENSE").exists():
            fetch(*LICENSE, out / "LICENSE")
        server = out / ("llama-server.exe" if os.name == "nt" else "llama-server")
        if not server.is_file() or not any("llama-server-impl" in path.name for path in out.iterdir()):
            raise RuntimeError("Incomplete llama.cpp server")
        if device == "cuda":
            for library in ("ggml-cuda", "cublas", "cudart"):
                if not any(library in path.name for path in out.iterdir()):
                    raise RuntimeError(f"Missing CUDA component: {library}")
        out.rename(destination)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("asset", choices=["cpu", "cuda", "model"])
    cli.add_argument("destination", type=Path)
    args = cli.parse_args()
    if args.asset == "model":
        fetch(*STARTER, args.destination)
    else:
        install(args.asset, args.destination)
