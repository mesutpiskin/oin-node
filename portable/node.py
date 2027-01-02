"""Portable OIN Node. The packaged runtime serves only authenticated loopback inference."""
import argparse
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import signal
import socket
import subprocess
import sys
import threading
import time

from runtime import STARTER, fetch, install

ROOT = Path(sys.executable if getattr(sys, "frozen", False) else __file__).resolve().parent
HOST = "127.0.0.1"
MODEL = "oin-local"


def runtime_path(device):
    return ROOT / ("cuda" if device == "cuda" else "runtime") / (
        "llama-server.exe" if os.name == "nt" else "llama-server"
    )


def options(device, model, port, context, threads):
    if device not in ("cpu", "cuda"):
        raise ValueError("Choose CPU or CUDA")
    if not 1024 <= port <= 65535 or not 128 <= context <= 8192 or not 1 <= threads <= 64:
        raise ValueError("Use port 1024–65535, context 128–8192 and 1–64 threads")
    with model.open("rb") as file:
        if model.suffix.lower() != ".gguf" or file.read(4) != b"GGUF":
            raise ValueError("Choose a trusted GGUF file")
    return [
        "--model", str(model.resolve()), "--alias", MODEL,
        "--host", HOST, "--port", str(port), "--parallel", "1",
        "--ctx-size", str(context), "--threads", str(threads),
        "--device", "CUDA0" if device == "cuda" else "none",
        "--gpu-layers", "all" if device == "cuda" else "0",
        "--timeout", "180", "--offline", "--no-webui", "--no-agent",
        "--no-ui-mcp-proxy", "--cors-origins", "localhost", "--no-slots",
        "--no-cache-prompt", "--no-mmproj", "-lv", "4",
    ]


def request(port, token, path, body=None, timeout=180):
    connection = http.client.HTTPConnection(HOST, port, timeout=timeout)
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    try:
        connection.request("GET" if body is None else "POST", path,
                           None if body is None else json.dumps(body), headers)
        response = connection.getresponse()
        return response.status, response.read()
    finally:
        connection.close()


def child_environment(server, token):
    # Start from an allowlist. In particular do not inherit LLAMA_ARG_* or proxy settings.
    keys = {"PATH", "SYSTEMROOT", "WINDIR", "TEMP", "TMP", "TMPDIR", "HOME", "USERPROFILE",
            "LOCALAPPDATA", "APPDATA", "LANG", "LC_ALL", "CUDA_VISIBLE_DEVICES"}
    env = {k: v for k, v in os.environ.items() if k.upper() in keys}
    env["LLAMA_API_KEY"] = token
    if sys.platform == "linux":
        env["LD_LIBRARY_PATH"] = str(server.parent)
    return env


class Session:
    def __init__(self, model, device="cpu", port=8443, context=2048, threads=4,
                 token=None, server=None):
        self.device = device
        self.port = port
        self.token = token if token is not None else secrets.token_urlsafe(32)
        if not re.fullmatch(r"[A-Za-z0-9._~-]{32,256}", self.token):
            raise ValueError("Set OIN_API_TOKEN to a random URL-safe token (32–256 characters)")
        self.server = server or runtime_path(device)
        self.args = options(device, Path(model), port, context, threads)
        self.process = None
        self.closed = threading.Event()
        self.listening = threading.Event()
        self.layers = 0
        self.lock = threading.Lock()

    def _observe(self, logs):
        # Never retain or print logs, which can contain prompts or local paths.
        with logs:
            for line in logs:
                if self.listening.is_set():
                    continue
                match = re.search(rb"offloaded (\d+)/\d+ layers to GPU", line)
                if match:
                    self.layers = int(match[1])
                if f"listening on http://{HOST}:{self.port}".encode() in line:
                    self.listening.set()

    def start(self):
        if not self.server.is_file():
            raise RuntimeError("Runtime missing. Install CUDA first or use the CPU package.")
        with socket.socket() as check:
            try:
                check.bind((HOST, self.port))
            except OSError:
                raise RuntimeError("Port unavailable. Choose another port.") from None
        with self.lock:
            if self.closed.is_set() or self.process is not None:
                raise RuntimeError("Session is no longer available")
            self.process = subprocess.Popen(
                [str(self.server), *self.args], cwd=self.server.parent,
                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                env=child_environment(self.server, self.token),
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        try:
            threading.Thread(target=self._observe, args=(self.process.stdout,), daemon=True).start()
            deadline = time.monotonic() + 180
            while not self.listening.wait(.1):
                if self.closed.is_set() or self.process.poll() is not None:
                    raise RuntimeError("Engine stopped. Check the model, runtime and selected device.")
                if time.monotonic() >= deadline:
                    raise RuntimeError("Model load timed out")
            if self.device == "cuda" and not self.layers:
                raise RuntimeError("No CUDA layers offloaded. Check driver and available VRAM.")
            if request(self.port, None, "/v1/models", timeout=5)[0] != 401:
                raise RuntimeError("Authentication check failed")
            status, result = self.call("/v1/models")
            if status != 200 or json.loads(result)["data"][0]["id"] != MODEL:
                raise RuntimeError("Model registration failed")
        except BaseException:
            self.close()
            raise

    def call(self, path, body=None):
        if not self.running():
            raise RuntimeError("The model is offline. Load it again.")
        return request(self.port, self.token, path, body)

    def running(self):
        return (self.listening.is_set() and not self.closed.is_set()
                and self.process is not None and self.process.poll() is None)

    def close(self):
        self.closed.set()
        with self.lock:
            if self.process is not None and self.process.poll() is None:
                self.process.terminate()
                try:
                    self.process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.process.kill()
                    self.process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_mutually_exclusive_group()
    actions.add_argument("--serve", type=Path, metavar="MODEL")
    actions.add_argument("--starter", type=Path, metavar="DESTINATION")
    actions.add_argument("--install-cuda", action="store_true")
    actions.add_argument("--check", type=Path, metavar="MODEL",
                         help="Run a real authenticated inference smoke test and exit")
    actions.add_argument("--check-gui", action="store_true")
    parser.add_argument("--device", choices=["cpu", "cuda"], default="cpu")
    parser.add_argument("--port", type=int, default=8443)
    parser.add_argument("--context", type=int, default=2048)
    parser.add_argument("--threads", type=int, default=4)
    args = parser.parse_args()
    if args.starter:
        fetch(*STARTER, args.starter)
        print("Verified SmolLM2 360M Instruct Q8_0")
    elif args.install_cuda:
        install("cuda", ROOT / "cuda")
        print("Installed CUDA libraries. Run --check MODEL --device cuda on an NVIDIA host.")
    elif args.serve or args.check:
        token = os.environ.get("OIN_API_TOKEN", "") if args.serve else None
        session = Session(args.serve or args.check, args.device, args.port, args.context,
                          args.threads, token)
        try:
            session.start()
            print(f"Ready http://{HOST}:{args.port}/v1 · {MODEL} · {session.layers} GPU layers", flush=True)
            if args.check:
                from checks import inference
                inference(session)
            else:
                # EOF on a controlling pipe or Ctrl-C stops a headless session.
                signal.signal(signal.SIGTERM, signal.default_int_handler)
                while session.running():
                    time.sleep(.2)
                raise RuntimeError("Server exited unexpectedly")
        finally:
            session.close()
        if args.check:
            from checks import stopped
            stopped(session)
    else:
        from desktop import launch
        launch(Session, args.check_gui)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
    except OSError:
        sys.exit("Local I/O failed. Check files, port, runtime and permissions.")
    except (RuntimeError, ValueError) as error:
        sys.exit(str(error))
