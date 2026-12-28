"""A loopback web application that calls OIN from its server process."""
import argparse
import http.client
import ipaddress
import json
import os
import ssl
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit


class Node:
    def __init__(self, endpoint, token, ca_file=None):
        self.url = urlsplit(endpoint)
        host = self.url.hostname
        if (not host or self.url.username is not None or self.url.password is not None
                or self.url.path not in ("", "/") or self.url.query or self.url.fragment):
            raise ValueError("endpoint must contain only scheme, host and port")
        self.tls = None
        if self.url.scheme == "https":
            self.tls = ssl.create_default_context(cafile=ca_file)
        elif self.url.scheme != "http" or not ipaddress.ip_address(host).is_loopback:
            raise ValueError("plaintext HTTP requires a numeric loopback address")
        self.token = token

    @contextmanager
    def request(self, path, payload=None):
        host, port = self.url.hostname, self.url.port
        if self.tls is None:
            connection = http.client.HTTPConnection(host, port, timeout=90)
        else:
            connection = http.client.HTTPSConnection(host, port, timeout=90, context=self.tls)
        headers = {"Accept": "application/json"}
        if self.token:
            headers["Authorization"] = "Bearer " + self.token
        body = None
        if payload is not None:
            body = json.dumps(payload).encode()
            headers["Content-Type"] = "application/json"
            if payload.get("stream") is True:
                headers["Accept"] = "text/event-stream"
        try:
            connection.request("GET" if body is None else "POST", path, body, headers)
            with connection.getresponse() as response:
                yield response
        finally:
            connection.close()

    def chat(self, prompt):
        with self.request("/v1/models") as response:
            if response.status != 200:
                raise RuntimeError("model list unavailable")
            model = json.load(response)["data"][0]["id"]
        request = {"model": model, "messages": [{"role": "user", "content": prompt}],
                   "max_tokens": 12, "temperature": 0}
        with self.request("/v1/chat/completions", request) as response:
            if response.status != 200:
                raise RuntimeError("inference unavailable")
            return json.load(response)["choices"][0]["message"]["content"]


class App(BaseHTTPRequestHandler):
    def reply(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        if self.path != "/ask":
            return self.reply(404, {"error": "unknown route"})
        if self.headers.get_content_type() != "application/json":
            return self.reply(415, {"error": "expected application/json"})
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 8192:
                return self.reply(413, {"error": "expected 1 to 8192 bytes"})
            prompt = json.loads(self.rfile.read(size))["prompt"]
            if not isinstance(prompt, str) or not prompt.strip():
                raise ValueError()
        except (KeyError, TypeError, ValueError, UnicodeError):
            return self.reply(400, {"error": "expected a nonempty prompt"})
        try:
            answer = self.server.node.chat(prompt)
        except (OSError, http.client.HTTPException, LookupError, ValueError, TypeError, RuntimeError):
            return self.reply(502, {"error": "node request failed"})
        self.reply(200, {"answer": answer})

    def log_message(self, *args):
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--endpoint", required=True)
    parser.add_argument("--ca-file", help="trusted CA for an HTTPS endpoint")
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    token = os.environ.get("OIN_API_TOKEN")
    if not token:
        parser.error("set OIN_API_TOKEN in the server process environment")
    with ThreadingHTTPServer(("127.0.0.1", args.port), App) as server:
        server.node = Node(args.endpoint, token, args.ca_file)
        print(json.dumps({"port": server.server_port}), flush=True)
        server.serve_forever()


if __name__ == "__main__":
    main()
