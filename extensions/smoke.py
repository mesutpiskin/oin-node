"""Exercise the loopback API with real pinned models. Never logs request data or keys."""
import argparse
import base64
from contextlib import contextmanager
import http.client
import json
import math
import os
from pathlib import Path
import secrets
import selectors
import struct
import subprocess
import sys
import zlib

from assets import MODELS
from runner import ROOT


def square(rgb):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    header = struct.pack(">2I5B", 224, 224, 8, 2, 0, 0, 0)
    pixels = (b"\0" + bytes(rgb) * 224) * 224
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b"")
    return "data:image/png;base64," + base64.b64encode(png).decode()


def request(port, token, path, body=None, expected=200):
    client = http.client.HTTPConnection("127.0.0.1", port, timeout=180)
    try:
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = "Bearer " + token
        client.request("GET" if body is None else "POST", path,
                       None if body is None else json.dumps(body), headers)
        response = client.getresponse()
        if response.status != expected:
            raise RuntimeError(f"{path} returned {response.status}, expected {expected}")
        return json.load(response)
    finally:
        client.close()


@contextmanager
def running(args, mode):
    token = secrets.token_urlsafe(32)
    command = [sys.executable, "-B", str(Path(__file__).with_name("runner.py")), "serve", "--port", "0",
               "--mode", mode, "--cache", str(args.cache), "--device", args.device]
    if args.server:
        command.extend(["--server", str(args.server)])
    with subprocess.Popen(command, stdout=subprocess.PIPE, text=True,
                          env=dict(os.environ, OIN_EXTENSION_TOKEN=token)) as process:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(process.stdout, selectors.EVENT_READ)
                if not selector.select(200):
                    raise RuntimeError("Model startup timed out")
            line = process.stdout.readline()
            if not line.startswith("Ready http://127.0.0.1:"):
                raise RuntimeError("Model startup failed")
            port = int(line.split()[1].split(":")[-1])
            yield port, token
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
                raise RuntimeError("Sidecar failed to shut down")


def check(args, mode):
    with running(args, mode) as (port, key):
        request(port, None, "/v1/models", expected=401)
        request(port, "invalid", "/v1/models", expected=401)
        model = request(port, key, "/v1/models")["data"][0]["id"]
        assert model == "oin-" + mode
        chat = "/v1/chat/completions"
        if mode == "embeddings":
            body = {"model": model, "input": ["search_document: The ocean is blue.",
                                              "search_query: What is the color of water?"]}
            request(port, key, chat, body, 404)
            data = request(port, key, "/v1/embeddings", body)["data"]
            assert len(data) == 2
            for index, row in enumerate(data):
                vector = row["embedding"]
                assert row["index"] == index and len(vector) == 768
                assert all(math.isfinite(x) for x in vector)
                assert abs(sum(x*x for x in vector) - 1) < 0.01
            assert data[0]["embedding"] != data[1]["embedding"]
            print("PASS two distinct normalized 768-dimensional embeddings")
        if mode == "vision":
            picture = {"url": "https://example.invalid/test.png"}
            parts = [{"type": "image_url", "image_url": picture},
                     {"type": "text", "text": "What color is this image? Answer in one word."}]
            body = {"model": model, "messages": [{"role": "user", "content": parts}], "max_tokens": 16}
            request(port, key, chat, body, 400)
            for rgb, color in [((255, 0, 0), "red"), ((0, 0, 255), "blue")]:
                picture["url"] = square(rgb)
                message = request(port, key, chat, body)["choices"][0]["message"]
                if color not in message["content"].lower():
                    raise RuntimeError(f"Wrong color for {color} square")
            print("PASS rejects external image URLs and distinguishes red and blue PNGs")
        if mode == "tools":
            tool = {"name": "get_temperature", "description": "Current temperature for a city",
                    "parameters": {"type": "object", "properties": {"city": {"type": "string"}},
                                   "required": ["city"]}}
            body = {"model": model, "messages": [{"role": "user",
                    "content": "Use get_temperature to check the weather in Paris."}],
                    "tools": [{"type": "function", "function": tool}], "tool_choice": "required"}
            choice = request(port, key, chat, body)["choices"][0]
            assert choice["finish_reason"] == "tool_calls"
            call = choice["message"]["tool_calls"][0]
            assert call["type"] == "function" and call["function"]["name"] == tool["name"]
            assert json.loads(call["function"]["arguments"]) == {"city": "Paris"}
            # A canned result exercises the return path without executing a tool.
            body["messages"].extend([
                choice["message"],
                {"role": "tool", "tool_call_id": call["id"], "content": '{"celsius":23}'},
            ])
            body["tool_choice"] = "none"
            answer = request(port, key, chat, body)["choices"][0]["message"]
            assert "23" in answer["content"] and not answer.get("tool_calls")
            print("PASS function name, JSON arguments and matched synthetic tool result, no execution")
    try:
        request(port, key, "/v1/models")
    except ConnectionRefusedError:
        print("PASS", mode, "authentication and listener shutdown", flush=True)
    else:
        raise RuntimeError("Listener still active")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=MODELS)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--cache", type=Path, default=ROOT)
    parser.add_argument("--device", choices=["cpu", "gpu"], default="cpu")
    args = parser.parse_args()
    for item in ([args.mode] if args.mode else MODELS):
        check(args, item)
