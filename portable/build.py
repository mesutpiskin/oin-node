"""Build, unpack and exercise the exact archive intended for publication."""
import hashlib
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

from runtime import install

ROOT = Path(__file__).resolve().parent
WINDOWS = os.name == "nt"
DIST = ROOT / "dist"
OUTPUT = DIST / "oin-node"
PUBLISH = DIST / "publish"


def run(*args):
    subprocess.run(args, check=True, cwd=ROOT)


def package():
    DIST.mkdir(exist_ok=True)
    run(sys.executable, "-m", "PyInstaller", "--noconfirm", "--onedir", "--noupx",
        "--specpath", str(DIST), "--workpath", str(DIST / "work"), "--distpath", str(DIST),
        "--name", "oin-node", str(ROOT / "node.py"))
    install("cpu", OUTPUT / "runtime")
    shutil.copyfile(ROOT / "README.md", OUTPUT / "README.md")
    python_license = Path(sys.base_prefix) / ("LICENSE.txt" if WINDOWS else "lib/python3.12/LICENSE.txt")
    if python_license.is_file():
        shutil.copyfile(python_license, OUTPUT / "LICENSE-Python.txt")
    if PUBLISH.exists():
        shutil.rmtree(PUBLISH)
    PUBLISH.mkdir()
    label = "windows-x64" if WINDOWS else "linux-x64"
    path = shutil.make_archive(str(PUBLISH / f"OIN-Node-{label}"), "zip" if WINDOWS else "gztar",
                               root_dir=DIST, base_dir=OUTPUT.name)
    return Path(path)


def verify(archive):
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    (PUBLISH / (archive.name + ".sha256")).write_text(
        f"{digest}  {archive.name}\n", encoding="ascii", newline="\n")
    with tempfile.TemporaryDirectory() as temp:
        shutil.unpack_archive(archive, temp)
        app = Path(temp) / OUTPUT.name
        binary = app / ("oin-node.exe" if WINDOWS else "oin-node")
        if list(app.rglob("*.gguf")) or not (app / "runtime/LICENSE").is_file():
            raise RuntimeError("Unexpected model in archive or missing license")
        model = Path(temp) / "starter.gguf"
        run(binary, "--starter", model)
        run(binary, "--check", model, "--port", "18443")
        run(binary, "--check-gui") if WINDOWS else run("xvfb-run", "-a", binary, "--check-gui")
        # Validate the optional install path separately. Never include CUDA in the CPU artifact.
        run(binary, "--install-cuda")
        print("PASS CUDA archives and dynamic libraries verified. No hardware claim.")
    report = [
        "Source revision " + os.environ.get("GITHUB_SHA", "local"),
        f"SHA-256 {digest}", "PASS verified CPU runtime and SmolLM2 360M Q8_0",
        "PASS authenticated JSON, SSE, teardown and Tk launch",
        "PASS CUDA download and extraction only. NVIDIA hardware test pending.",
    ]
    (PUBLISH / "test-results.txt").write_text("\n".join(report) + "\n", encoding="utf-8")


if __name__ == "__main__":
    verify(package())
