"""Run one independent OIN extension model on a local authenticated endpoint."""
import argparse
from contextlib import contextmanager
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time

from assets import MODELS, fetch, unpack, verify
from protocol import validate

LOOPBACK = "127.0.0.1"
ROOT = Path.home() / ".cache" / "oin-extensions"
MAX_BODY = 4 * 1024 * 1024


class PrivateConnection(http.client.HTTPConnection):
    def __init__(self, path, timeout=150):
        super().__init__("localhost", timeout=timeout)
        self.path = path

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(self.timeout)
        self.sock.connect(str(self.path))


def backend(path, key, method, route, body=None):
    conn = PrivateConnection(path, 3 if route == "/health" else 150)
    try:
        headers = {"Authorization": "Bearer " + key, "Content-Type": "application/json"}
        conn.request(method, route, body, headers)
        response = conn.getresponse()
        return response.status, response.read(MAX_BODY + 1)
    finally:
        conn.close()


@contextmanager
def engine(args, scratch):
    mode = args.mode
    models = [verify(path or args.cache / name, digest, size)
              for (_, name, size, digest), path in zip(MODELS[mode], [args.model, args.mmproj])]
    binary = args.server or unpack(args.cache, scratch)
    path = scratch / "model.sock"
    key = secrets.token_urlsafe(32)
    internal = scratch / "internal"
    internal.write_text(key + "\n")
    opts = [str(binary.resolve()), "--host", str(path), "--api-key-file", str(internal),
            "--no-ui", "--no-slots", "--offline", "--cache-ram", "0", "--log-disable",
            "-t", "4", "-np", "1", "-c", "4096", "-m", str(models[0].resolve()),
            "-a", "oin-" + mode, "-ngl", "0" if args.device == "cpu" else "auto"]
    if mode == "vision":
        opts += ["--mmproj", str(models[1].resolve())]
        if args.device == "cpu":
            opts += ["--no-mmproj-offload"]
    elif mode == "embeddings":
        opts += ["--embeddings", "--pooling", "mean", "--embd-normalize", "2", "-ub", "2048"]
    # Prevent inherited LLAMA_ARG_* flags, app credentials and cloud configuration.
    env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "LANG", "CUDA_VISIBLE_DEVICES")
           if k in os.environ}
    env["LD_LIBRARY_PATH"] = str(binary.resolve().parent)
    proc = subprocess.Popen(opts, env=env, cwd=scratch, stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        deadline = time.monotonic() + 180
        while proc.poll() is None and time.monotonic() < deadline:
            try:
                if backend(path, key, "GET", "/health")[0] == 200:
                    yield_target = (path, key)
                    break
            except (OSError, http.client.HTTPException):
                pass
            time.sleep(0.2)
        else:
            raise RuntimeError("Model failed to start. Check runtime, device and available memory.")
        yield yield_target
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


class LocalHandler(BaseHTTPRequestHandler):
    timeout = 15

    def log_message(self, *args):
        pass

    def reply(self, code, result):
        raw = json.dumps(result, allow_nan=False).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(raw)

    def handle_api(self):
        self.close_connection = True
        auth = self.headers.get_all("Authorization", [])
        if len(auth) != 1 or not hmac.compare_digest(auth[0].encode(), self.server.auth):
            return self.reply(401, {"error": {"code": "unauthorized"}})
        mode = self.server.mode
        if self.command == "GET" and self.path == "/v1/models":
            return self.reply(200, {"object": "list", "data": [
                {"id": "oin-" + mode, "object": "model", "owned_by": "local"}]})
        route = "/v1/embeddings" if mode == "embeddings" else "/v1/chat/completions"
        if self.command != "POST" or self.path != route:
            return self.reply(404, {"error": {"code": "unknown_route"}})
        lengths = self.headers.get_all("Content-Length", [])
        if (len(lengths) != 1 or not re.fullmatch(r"[0-9]{1,9}", lengths[0]) or
                "Transfer-Encoding" in self.headers or self.headers.get_content_type() != "application/json"):
            return self.reply(400, {"error": {"code": "expected_json"}})
        length = int(lengths[0])
        if length > (MAX_BODY if mode == "vision" else 128 * 1024):
            return self.reply(413, {"error": {"code": "request_too_large"}})
        try:
            payload = json.loads(self.rfile.read(length).decode())
            validate(mode, payload)
            body = json.dumps(payload, allow_nan=False).encode()
        except (ValueError, RecursionError):
            return self.reply(400, {"error": {"code": "invalid_input"}})
        try:
            status, raw = backend(*self.server.target, "POST", route, body)
            if status == 200 and len(raw) <= MAX_BODY:
                return self.reply(200, json.loads(raw))
            if 400 <= status < 500:
                return self.reply(400, {"error": {"code": "model_rejected_input"}})
        except (OSError, ValueError, RecursionError, http.client.HTTPException):
            pass
        self.reply(503, {"error": {"code": "inference_unavailable"}})

    do_GET = do_POST = handle_api


def serve(args):
    if not hasattr(socket, "AF_UNIX"):
        raise ValueError("This extension needs a UNIX socket.")
    if args.mmproj and args.mode != "vision":
        raise ValueError("--mmproj applies only to vision")
    token = os.getenv("OIN_EXTENSION_TOKEN")
    if token is not None and not re.fullmatch(r"[A-Za-z0-9_-]{32,128}", token):
        raise ValueError("Provide 32–128 URL-safe token characters or unset OIN_EXTENSION_TOKEN")
    with HTTPServer((LOOPBACK, args.port), LocalHandler) as server, \
            tempfile.TemporaryDirectory(prefix="oin-", dir="/tmp") as directory:
        scratch = Path(directory)
        if token is None:
            token = secrets.token_urlsafe(32)
            token_path = scratch / "client-token"
            with token_path.open("x") as f:
                os.fchmod(f.fileno(), 0o600)
                f.write(token + "\n")
            print(f"Session token file: {token_path}", flush=True)
        server.auth = ("Bearer " + token).encode()
        server.mode = args.mode
        with engine(args, scratch) as server.target:
            print(f"Ready http://{LOOPBACK}:{server.server_port} oin-{args.mode}", flush=True)
            server.serve_forever()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["fetch", "serve"])
    parser.add_argument("--cache", type=Path, default=ROOT)
    parser.add_argument("--mode", choices=MODELS, required=True)
    parser.add_argument("--server", type=Path, help="Use a trusted local b13368 llama-server")
    parser.add_argument("--model", type=Path, help="Use an existing copy of the pinned model")
    parser.add_argument("--mmproj", type=Path, help="Use an existing copy of the pinned projector")
    parser.add_argument("--port", type=int, default=8765, help="Loopback port, or 0 to select automatically")
    parser.add_argument("--device", choices=["cpu", "gpu"], default="cpu")
    args = parser.parse_args()
    if args.action == "fetch":
        fetch(args.cache, args.mode, include_runtime=args.server is None)
    else:
        if args.port != 0 and not 1024 <= args.port <= 65535:
            parser.error("Use an unprivileged port or 0")
        serve(args)


def stop(*_):
    raise KeyboardInterrupt


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, stop)
    try:
        main()
    except KeyboardInterrupt:
        pass
    except (ValueError, OSError, RuntimeError, subprocess.CalledProcessError) as e:
        sys.exit(str(e))
