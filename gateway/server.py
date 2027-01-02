"""Single-process OIN pilot gateway. Only numeric loopback is exposed."""
import argparse
import hashlib
import hmac
import http.client
import ipaddress
import json
import os
import re
import secrets
import select
import socket
import sqlite3
import ssl
import threading
import time
from contextlib import contextmanager
from dataclasses import dataclass, field
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit


MAX_REQUEST = 128 * 1024
MAX_RESPONSE = 4 * 1024 * 1024
CHAT = "/v1/chat/completions"
MESSAGES = "/v1/messages"
NETWORKS = tuple(map(ipaddress.ip_network, ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")))
NETWORK_ERRORS = (OSError, http.client.HTTPException, UnicodeError, ValueError, RecursionError)


class Problem(Exception):
    def __init__(self, status, code):
        super().__init__(code)
        self.status, self.code = status, code


def require(condition, status=400, code="invalid_request"):
    if not condition:
        raise Problem(status, code)


def encode(value):
    return json.dumps(value, separators=(",", ":"), allow_nan=False).encode()


def digest(token):
    # Only high-entropy, locally generated client secrets are stored as hashes.
    return hashlib.sha256(token.encode()).digest()


def label(value):
    require(isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9_.-]{1,80}", value))
    return value


def number(value, minimum=0):
    require(type(value) is int and minimum <= value <= 10**9)
    return value


def credential(value):
    require(isinstance(value, str) and re.fullmatch(r"[!-~]{32,256}", value), 400, "invalid_secret")
    return value


class Unreachable(Exception):
    """Connection failed before a request could have been sent."""


@contextmanager
def watch_connection(client, upstream):
    """Release the provider even if a browser goes away before the first token."""
    if client is None:
        yield
        return
    stop = threading.Event()
    # HTTPConnection may hand off a closing socket to HTTPResponse. Hold a
    # descriptor until the body is consumed, for both plain and TLS sessions.
    with socket.socket(fileno=os.dup(upstream.fileno())) as handle:
        def cancel_on_disconnect():
            deadline = time.monotonic() + 180
            while not stop.wait(0.1):
                try:
                    if time.monotonic() >= deadline or select.select([client], [], [], 0)[0]:
                        handle.shutdown(socket.SHUT_RDWR)
                        return
                except OSError:
                    return

        watcher = threading.Thread(target=cancel_on_disconnect, daemon=True)
        watcher.start()
        try:
            yield
        finally:
            stop.set()
            watcher.join()


@dataclass
class Node:
    name: str
    host: str
    port: int
    token: str = field(repr=False)
    tls: object = field(repr=False)
    price: int
    model: str = ""
    busy: bool = False
    last: int = 0
    cooldown: float = 0

    @classmethod
    def parse(cls, body):
        require(set(body) <= {"name", "endpoint", "token", "certificate", "price"})
        endpoint = body.get("endpoint")
        require(isinstance(endpoint, str) and re.fullmatch(r"https?://[0-9.]+:[0-9]{1,5}/?", endpoint))
        try:
            url = urlsplit(endpoint)
            ip = ipaddress.IPv4Address(url.hostname)
            port = url.port
        except ValueError:
            raise Problem(400, "invalid_endpoint") from None
        require(port and port >= 1024 and (str(ip) == "127.0.0.1" or
                any(ip in network for network in NETWORKS)), 400, "invalid_endpoint")
        certificate = body.get("certificate")
        context = None
        if url.scheme == "https":
            require(isinstance(certificate, str) and certificate.count("BEGIN CERTIFICATE") == 1,
                    400, "session_certificate_required")
            try:
                # No system roots. Trust the supplied session certificate and verify the IP.
                context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
                context.load_verify_locations(cadata=certificate)
            except (OSError, ValueError):
                raise Problem(400, "invalid_certificate") from None
        else:
            require(str(ip) == "127.0.0.1" and certificate is None, 400, "loopback_only")
        return cls(label(body.get("name")), str(ip), port, credential(body.get("token")),
                   context, number(body.get("price", 0)))

    @contextmanager
    def request(self, path, data=None, stream=False, client=None):
        if self.tls:
            conn = http.client.HTTPSConnection(self.host, self.port, timeout=5, context=self.tls)
        else:
            conn = http.client.HTTPConnection(self.host, self.port, timeout=5)
        headers = {"Authorization": "Bearer " + self.token,
                   "Accept": "text/event-stream" if stream else "application/json"}
        if path == MESSAGES:
            headers["anthropic-version"] = "2023-06-01"
        if data is not None:
            headers["Content-Type"] = "application/json"
        try:
            try:
                conn.connect()
            except OSError as error:
                raise Unreachable() from error
            conn.sock.settimeout(180 if data else 5)
            with watch_connection(client, conn.sock):
                conn.request("POST" if data else "GET", path, data, headers)
                with conn.getresponse() as response:
                    yield response
        finally:
            conn.close()

    def discover(self):
        try:
            with self.request("/v1/models") as response:
                require(response.status == 200, 502, "probe_failed")
                raw = response.read(MAX_REQUEST + 1)
                require(len(raw) <= MAX_REQUEST, 502, "oversize_response")
                data = json.loads(raw)["data"]
                require(isinstance(data, list) and len(data) == 1, 502, "expected_one_model")
                return label(data[0]["id"])
        except NETWORK_ERRORS + (LookupError, TypeError, Unreachable):
            raise Problem(502, "probe_failed") from None


SCHEMA = """
CREATE TABLE IF NOT EXISTS clients (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, secret BLOB UNIQUE NOT NULL,
    quota INTEGER NOT NULL, revoked INTEGER NOT NULL DEFAULT 0,
    balance INTEGER NOT NULL DEFAULT 0 CHECK(balance >= 0),
    requests INTEGER NOT NULL DEFAULT 0, input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0, spent INTEGER NOT NULL DEFAULT 0,
    unmetered_streams INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY, client TEXT NOT NULL REFERENCES clients(id),
    credits INTEGER NOT NULL, event TEXT UNIQUE
);
CREATE TABLE IF NOT EXISTS usage (
    id INTEGER PRIMARY KEY, completed_at INTEGER NOT NULL, client TEXT NOT NULL,
    provider TEXT NOT NULL, model TEXT NOT NULL, price INTEGER NOT NULL,
    input_tokens INTEGER, output_tokens INTEGER
);
"""


class Gateway:
    def __init__(self, admin, webhook=None, db=":memory:"):
        self.admin = credential(admin)
        self.webhook = credential(webhook) if webhook is not None else None
        require(self.admin != self.webhook, 400, "independent_secrets_required")
        self.lock = threading.RLock()
        self.nodes = {}
        self.reservations = {}
        self.db = sqlite3.connect(db, check_same_thread=False, timeout=1)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys=ON")
        # A second process must not admit work against a different reservation list.
        self.db.execute("PRAGMA locking_mode=EXCLUSIVE")
        self.db.executescript(SCHEMA)
        with self.db:
            self.db.execute("UPDATE clients SET quota=quota WHERE 0")

    def authenticate(self, token, admin):
        if admin:
            require(secrets.compare_digest(token, self.admin), 401, "unauthorized")
            return None
        with self.lock:
            row = self.db.execute("SELECT id FROM clients WHERE secret=? AND revoked=0",
                                  (digest(token),)).fetchone()
            require(row, 401, "unauthorized")
            return row["id"]

    def account(self, client):
        row = self.db.execute("SELECT id,name,quota,balance,requests,input_tokens,output_tokens,"
                              "spent,unmetered_streams FROM clients WHERE id=? AND revoked=0",
                              (client,)).fetchone()
        require(row, 401, "unauthorized")
        calls, credits = self.reservations.get(client, (0, 0))
        return dict(row, in_flight=calls, reserved=credits)

    def register(self, body, port):
        node = Node.parse(body)
        require(node.host != "127.0.0.1" or node.port != port, 400, "gateway_loop")
        require(node.token not in (self.admin, self.webhook), 400, "independent_secrets_required")
        with self.lock:
            require(len(self.nodes) < 128, 409, "registry_full")
            require(not any(n.name == node.name or (n.host, n.port) == (node.host, node.port)
                            for n in self.nodes.values()), 409, "duplicate_node")
            self.nodes[node.name] = node  # No model yet, so it cannot receive a request.
        try:
            model = node.discover()
            with self.lock:
                node.model = model
        except Exception:
            with self.lock:
                self.nodes.pop(node.name, None)
            raise
        return {"name": node.name, "model": node.model, "price": node.price}

    def admin_post(self, path, body, port):
        if path == "/admin/nodes":
            return self.register(body, port)
        with self.lock, self.db:
            if path == "/admin/remove":
                name = label(body.get("name"))
                node = self.nodes.get(name)
                require(node, 404, "unknown_node")
                require(node.model and not node.busy, 409, "busy")
                del self.nodes[name]
                return {"removed": name}
            if path == "/admin/keys":
                name, quota = label(body.get("name")), number(body.get("quota"), 1)
                client, key = secrets.token_hex(12), secrets.token_urlsafe(32)
                self.db.execute("INSERT INTO clients(id,name,secret,quota) VALUES(?,?,?,?)",
                                (client, name, digest(key), quota))
                return {"id": client, "key": key}
            if path in ("/admin/rotate", "/admin/revoke", "/admin/quota"):
                client = label(body.get("id"))
                self.account(client)
                if path == "/admin/rotate":
                    key = secrets.token_urlsafe(32)
                    self.db.execute("UPDATE clients SET secret=? WHERE id=?", (digest(key), client))
                    return {"id": client, "key": key}
                if path == "/admin/quota":
                    quota = number(body.get("quota"), 1)
                    self.db.execute("UPDATE clients SET quota=? WHERE id=?", (quota, client))
                    return {"id": client, "quota": quota}
                self.db.execute("UPDATE clients SET revoked=1 WHERE id=?", (client,))
                return {"revoked": client}
        raise Problem(404, "unknown_route")

    def stats(self):
        with self.lock:
            nodes = [{"name": n.name, "model": n.model, "price": n.price,
                      "busy": n.busy, "cooling": n.cooldown > time.monotonic()}
                     for n in self.nodes.values() if n.model]
            clients = [dict(row) for row in self.db.execute(
                "SELECT id,name,quota,balance,requests,spent,revoked,input_tokens,"
                "output_tokens,unmetered_streams FROM clients ORDER BY name")]
            earnings = [dict(row) for row in self.db.execute(
                "SELECT provider,COUNT(*) AS requests,SUM(price) AS earned,"
                "SUM(price=0) AS donated FROM usage GROUP BY provider ORDER BY provider")]
            return {"nodes": nodes, "clients": clients, "earnings": earnings}

    def invoice(self, client, body):
        require(self.webhook, 503, "sandbox_disabled")
        credits = number(body.get("credits"), 1)
        with self.lock, self.db:
            self.account(client)
            invoice = secrets.token_hex(16)
            self.db.execute("INSERT INTO invoices(id,client,credits) VALUES(?,?,?)",
                            (invoice, client, credits))
            return {"invoice": invoice, "credits": credits, "mode": "sandbox"}

    def settle(self, raw, signature):
        require(self.webhook, 503, "sandbox_disabled")
        expected = hmac.digest(self.webhook.encode(), raw, "sha256").hex()
        require(secrets.compare_digest(expected, signature), 401, "invalid_signature")
        body = parse(raw)
        require(set(body) == {"event", "invoice", "credits", "mode", "state"}
                and body["mode"] == "sandbox" and body["state"] == "paid")
        event, invoice = label(body["event"]), label(body["invoice"])
        credits = number(body["credits"], 1)
        with self.lock, self.db:
            row = self.db.execute("SELECT * FROM invoices WHERE id=?", (invoice,)).fetchone()
            require(row and row["credits"] == credits, 409, "invoice_mismatch")
            if row["event"] == event:
                return {"credited": 0, "duplicate": True}
            require(row["event"] is None and not self.db.execute(
                "SELECT 1 FROM invoices WHERE event=?", (event,)).fetchone(), 409, "already_paid")
            self.account(row["client"])
            self.db.execute("UPDATE invoices SET event=? WHERE id=?", (event, invoice))
            self.db.execute("UPDATE clients SET balance=balance+? WHERE id=?",
                            (credits, row["client"]))
            return {"credited": credits, "duplicate": False}

    def models(self):
        with self.lock:
            available = {n.model for n in self.nodes.values()
                         if n.model and n.cooldown <= time.monotonic()}
            return {"object": "list", "data": [{"id": m, "object": "model", "owned_by": "oin"}
                                                for m in sorted(available)]}

    def reserve(self, client, model, limit, tried):
        with self.lock:
            account = self.account(client)
            require(account["requests"] + account["in_flight"] < account["quota"],
                    429, "quota_exhausted")
            matches = [n for n in self.nodes.values() if n.model == model and n.name not in tried]
            require(matches, 503 if tried else 404, "no_available_provider" if tried else "model_not_found")
            budget = min(limit, account["balance"] - account["reserved"])
            matches = [n for n in matches if n.price <= budget]
            require(matches, 402 if not tried else 503, "insufficient_budget" if not tried else "no_available_provider")
            online = [n for n in matches if n.cooldown <= time.monotonic()]
            require(online, 503, "no_available_provider")
            ready = [n for n in online if not n.busy]
            require(ready, 429, "busy")
            node = min(ready, key=lambda n: (n.price, n.last, n.name))
            node.busy = True
            node.last = time.monotonic_ns()
            self.reservations[client] = (account["in_flight"] + 1, account["reserved"] + node.price)
            return node

    def finish(self, client, node, usage, cooldown):
        with self.lock:
            node.busy = False
            node.cooldown = time.monotonic() + cooldown
            calls, credits = self.reservations[client]
            if calls == 1:
                del self.reservations[client]
            else:
                self.reservations[client] = (calls - 1, credits - node.price)
            if usage is None:
                return
            inp, out = usage
            with self.db:
                self.db.execute("INSERT INTO usage(completed_at,client,provider,model,price,input_tokens,"
                                "output_tokens) VALUES(?,?,?,?,?,?,?)",
                                (int(time.time()), client, node.name, node.model, node.price, inp, out))
                self.db.execute("UPDATE clients SET requests=requests+1,spent=spent+?,balance=balance-?,"
                                "input_tokens=input_tokens+?,output_tokens=output_tokens+?,"
                                "unmetered_streams=unmetered_streams+? WHERE id=?",
                                (node.price, node.price, inp or 0, out or 0, int(inp is None), client))


def parse(raw):
    try:
        body = json.loads(raw)
        require(isinstance(body, dict))
        # Non-finite numbers are outside the JSON accepted by OIN.
        encode(body)
        return body
    except (ValueError, UnicodeError, RecursionError):
        raise Problem(400, "invalid_json") from None


def token_counts(body, messages):
    usage = body.get("usage")
    require(isinstance(usage, dict), 502, "missing_usage")
    keys = ("input_tokens", "output_tokens") if messages else ("prompt_tokens", "completion_tokens")
    counts = tuple(usage.get(k) for k in keys)
    require(all(type(n) is int and 0 <= n <= 10**7 for n in counts), 502, "invalid_usage")
    return counts


class Handler(BaseHTTPRequestHandler):
    timeout = 12

    def log_message(self, *args):
        pass  # No request lines, credentials, prompts or provider errors.

    def header(self, name, default=""):
        values = self.headers.get_all(name, [])
        require(len(values) <= 1 and all(v.isascii() for v in values))
        return values[0] if values else default

    def reply(self, status, body):
        data = encode(body)
        self.started = True
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def read_json_bytes(self):
        require(self.headers.get_content_type() == "application/json", 415, "expected_json")
        require("Transfer-Encoding" not in self.headers)
        length = self.header("Content-Length")
        require(length.isdecimal() and len(length) < 8 and 0 < int(length) <= MAX_REQUEST,
                413, "invalid_length")
        data = self.rfile.read(int(length))
        require(len(data) == int(length))
        return data

    def dispatch(self):
        state = self.server.gateway
        require("Origin" not in self.headers, 403, "server_clients_only")
        if self.path == "/sandbox/settle" and self.command == "POST":
            return state.settle(self.read_json_bytes(), self.header("X-OIN-Signature"))
        admin = self.path.startswith("/admin/")
        auth = self.header("Authorization")
        require(auth.startswith("Bearer ") and "X-Api-Key" not in self.headers, 401, "unauthorized")
        client = state.authenticate(auth[7:], admin)
        if self.command == "GET":
            if self.path == "/admin/stats":
                return state.stats()
            if self.path == "/v1/models":
                return state.models()
            if self.path == "/v1/usage":
                with state.lock:
                    return state.account(client)
            raise Problem(404, "unknown_route")
        raw = self.read_json_bytes()
        body = parse(raw)
        if admin:
            return state.admin_post(self.path, body, self.server.server_port)
        if self.path == "/v1/invoices":
            return state.invoice(client, body)
        require(self.path in (CHAT, MESSAGES), 404, "unknown_route")
        if self.path == MESSAGES:
            require(self.header("anthropic-version") == "2023-06-01", 400, "invalid_version")
        limit = self.header("X-OIN-Max-Credits", "0")
        require(limit.isdecimal() and len(limit) <= 10)
        model = label(body.get("model"))
        stream = body.get("stream", False)
        require(type(stream) is bool)
        return self.forward(client, model, raw, stream, number(int(limit)))

    def forward(self, client, model, raw, stream, limit):
        state = self.server.gateway
        tried = set()
        while True:
            node = state.reserve(client, model, limit, tried)
            tried.add(node.name)
            usage = None
            cooldown = 0
            try:
                with node.request(self.path, raw, stream, self.connection) as response:
                    # Retry only explicit pre-generation refusals. A timeout or
                    # unexpected disconnect could follow actual work. Never replay it.
                    if response.status in (401, 404, 429):
                        cooldown = 1 if response.status == 429 else 15
                        if len(tried) < 4:
                            continue
                        raise Problem(503, "no_available_provider")
                    if response.status in (400, 413, 415, 422):
                        raise Problem(response.status, "request_rejected")
                    if response.status != 200:
                        cooldown = 5
                        raise Problem(503, "provider_unavailable")
                    if stream:
                        usage = self.events(response)
                        return None
                    require(response.headers.get_content_type() == "application/json",
                            502, "invalid_response")
                    data = response.read(MAX_RESPONSE + 1)
                    require(len(data) <= MAX_RESPONSE, 502, "oversize_response")
                    body = json.loads(data)
                    require(isinstance(body, dict) and body.get("model") == model
                            and "error" not in body, 502, "invalid_response")
                    encode(body)
                    usage = token_counts(body, self.path == MESSAGES)
                    return body
            except Unreachable:
                cooldown = 5
                if len(tried) >= 4:
                    raise Problem(503, "no_available_provider") from None
            except NETWORK_ERRORS:
                cooldown = 5
                raise Problem(502, "provider_connection_failed") from None
            finally:
                state.finish(client, node, usage, cooldown)

    def events(self, response):
        require(response.headers.get_content_type() == "text/event-stream", 502, "invalid_stream")
        self.started = True
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.connection.settimeout(15)
        remaining = MAX_RESPONSE
        usage = None
        block = bytearray()
        while remaining > 0:
            line = response.readline(min(remaining + 1, MAX_REQUEST + 1))
            require(line and line.endswith(b"\n") and len(line) <= remaining, 502, "incomplete_stream")
            remaining -= len(line)
            block.extend(line)
            if line.rstrip(b"\r\n"):
                continue
            data = b"\n".join(x[5:].lstrip() for x in block.splitlines() if x.startswith(b"data:"))
            complete = data == b"[DONE]" and self.path == CHAT
            if data and not complete:
                item = json.loads(data)
                require(isinstance(item, dict) and "error" not in item and item.get("type") != "error",
                        502, "failed_stream")
                if self.path == MESSAGES:
                    if item.get("type") == "message_delta":
                        usage = token_counts(item, True)
                    complete = item.get("type") == "message_stop"
                    require(not complete or usage is not None, 502, "missing_usage")
            self.wfile.write(block)
            block.clear()
            if complete:
                # The native Chat SSE format has no usage event. Track such calls
                # separately instead of inferring token counts from text chunks.
                return usage or (None, None)
        raise Problem(502, "oversize_response")

    def handle_api(self):
        self.started = False
        try:
            result = self.dispatch()
            if result is not None:
                self.reply(200, result)
            return
        except Problem as failure:
            status, code = failure.status, failure.code
        except (OSError, sqlite3.Error):
            status, code = 503, "gateway_unavailable"
        if not self.started:
            self.reply(status, {"error": {"code": code, "message": code}})
        self.close_connection = True

    do_GET = handle_api
    do_POST = handle_api


class Server(ThreadingHTTPServer):
    # Bound the number of sockets waiting for input or a generation.
    daemon_threads = False

    def __init__(self, port, gateway):
        self.gateway = gateway
        self.slots = threading.BoundedSemaphore(32)
        super().__init__(("127.0.0.1", port), Handler)

    def process_request(self, request, address):
        if self.slots.acquire(False):
            try:
                return super().process_request(request, address)
            except Exception:
                self.slots.release()
                raise
        self.shutdown_request(request)

    def process_request_thread(self, request, address):
        try:
            super().process_request_thread(request, address)
        finally:
            self.slots.release()

    def handle_error(self, request, client_address):
        # A disconnected client need not disclose any part of the HTTP exchange.
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default=0, type=int)
    parser.add_argument("--db", default=":memory:", help="optional private SQLite ledger path")
    args = parser.parse_args()
    if args.port != 0 and not 1024 <= args.port <= 65535:
        parser.error("use port 0 or a port from 1024 to 65535")
    os.umask(0o077)
    try:
        state = Gateway(os.getenv("OIN_ADMIN_TOKEN"), os.getenv("OIN_SANDBOX_SECRET"), args.db)
    except Problem:
        parser.error("set OIN_ADMIN_TOKEN and an optional independent OIN_SANDBOX_SECRET (32–256 printable non-space ASCII characters each)")
    with Server(args.port, state) as server:
        print(json.dumps({"port": server.server_port}), flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
    state.db.close()


if __name__ == "__main__":
    main()
