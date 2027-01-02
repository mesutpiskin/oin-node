"""Loopback-only tests of routing, reservations, metering and test settlement."""
import concurrent.futures
import http.client
import json
import os
import subprocess
import sys
import time
from pathlib import Path
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from sandbox import signed_payment
from server import CHAT, MESSAGES, Gateway, Server, encode


ADMIN = "admin" * 8
SECRET = "sandbox" * 8
NODE = "inference" * 8
MODEL = "test-model"
REQUEST = {"model": MODEL, "messages": [{"role": "user", "content": "private-test-prompt"}]}


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, status, body, kind="application/json"):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def authorized(self):
        return self.headers.get("Authorization") == "Bearer " + NODE

    def do_GET(self):
        if not self.authorized() or self.path != "/v1/models":
            return self.reply(401, b"{}")
        self.reply(200, encode({"data": [{"id": MODEL}]}))

    def do_POST(self):
        if not self.authorized():
            return self.reply(401, b"{}")
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.calls += 1
        self.server.entered.set()
        self.server.resume.wait(5)
        if self.server.status != 200:
            return self.reply(self.server.status, b"{}")
        if self.path == MESSAGES and self.headers.get("anthropic-version") != "2023-06-01":
            return self.reply(400, b"{}")
        if request.get("stream"):
            events = (b'event: message_delta\ndata: {"type":"message_delta",'
                      b'"usage":{"input_tokens":10,"output_tokens":4}}\n\n'
                      b'event: message_stop\ndata: {"type":"message_stop"}\n\n'
                      if self.path == MESSAGES else
                      b'data: {"choices":[]}\n\ndata: [DONE]\n\n')
            if self.server.truncate:
                events = events.split(b"\n\n")[0] + b"\n\n"
            return self.reply(200, events, "text/event-stream")
        self.reply(200, encode({"id": self.server.name, "model": MODEL,
                                "choices": [{"message": {"content": "hidden-reply"}}],
                                "usage": {"prompt_tokens": 10, "completion_tokens": 4}}))


def launch(server):
    thread = threading.Thread(target=server.serve_forever, args=(0.01,), daemon=True)
    thread.start()

    def stop():
        server.shutdown()
        server.server_close()
        thread.join()
    return stop


class GatewayTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.path = Path(scratch.name, "state.sqlite3")
        self.state = Gateway(ADMIN, SECRET, self.path)
        self.addCleanup(self.state.db.close)
        self.server = Server(0, self.state)
        self.addCleanup(launch(self.server))
        self.addCleanup(self.release_nodes)
        self.nodes = []
        self.client = self.issue(4)

    def release_nodes(self):
        for n in self.nodes:
            n.resume.set()

    def call(self, path, body=None, token=ADMIN, status=200, headers=None):
        conn = http.client.HTTPConnection("127.0.0.1", self.server.server_port, timeout=5)
        try:
            h = {"Content-Type": "application/json", **(headers or {})}
            if token:
                h["Authorization"] = "Bearer " + token
            if body is not None and not isinstance(body, bytes):
                body = encode(body)
            conn.request("GET" if body is None else "POST", path, body, h)
            with conn.getresponse() as response:
                data = response.read()
                self.assertEqual(response.status, status, data[:80])
                if response.headers.get_content_type() == "text/event-stream":
                    return data
                return json.loads(data)
        finally:
            conn.close()

    def issue(self, quota):
        return self.call("/admin/keys", {"name": "tester", "quota": quota})

    def register(self, name="alpha", price=0):
        server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
        server.name, server.calls, server.status, server.truncate = name, 0, 200, False
        server.resume, server.entered = threading.Event(), threading.Event()
        server.resume.set()
        self.addCleanup(launch(server))
        self.nodes.append(server)
        server.config = {"name": name, "price": price, "token": NODE,
                         "endpoint": f"http://127.0.0.1:{server.server_port}"}
        item = self.call("/admin/nodes", server.config)
        self.assertEqual(item, {"name": name, "price": price, "model": MODEL})
        return server

    def usage(self):
        return self.call("/v1/usage", token=self.client["key"])

    def settle(self, credits, event="e1", status=200):
        inv = self.call("/v1/invoices", {"credits": credits}, self.client["key"])
        raw, signature = signed_payment(SECRET, inv["invoice"], credits, event)
        headers = {"X-OIN-Signature": signature}
        self.call("/sandbox/settle", raw, None, status, headers)
        return raw, headers

    def test_boundaries(self):
        self.assertEqual(self.server.server_address[0], "127.0.0.1")
        self.call("/v1/models", token=None, status=401)
        self.call("/admin/stats", token=self.client["key"], status=401)
        self.call("/v1/models", token=ADMIN, status=401)
        self.call("/admin/stats", headers={"Origin": "https://example.invalid"}, status=403)
        self.call("/admin/keys", {"name": "k", "quota": True}, status=400)
        self.call("/admin/nodes", b"[]", status=400)
        self.call("/admin/nodes", b"x" * 131073, status=413)
        for endpoint in ("http://localhost:8042", "http://10.0.0.1:8443", "https://10.0.0.1:8443",
                         "http://127.0.0.1:8080/something", "https://192.0.2.1:8000",
                         "http://127.0.0.1:99999", f"http://127.0.0.1:{self.server.server_port}"):
            self.call("/admin/nodes", {"name": "abc", "token": NODE, "endpoint": endpoint}, status=400)

    def test_registration_rotation_and_revocation(self):
        n = self.register()
        self.call("/admin/nodes", dict(n.config, name="another"), status=409)
        self.call("/admin/nodes", dict(n.config, endpoint="http://127.0.0.1:6000"), status=409)
        old = self.client["key"]
        self.client = self.call("/admin/rotate", {"id": self.client["id"]})
        self.call("/v1/usage", token=old, status=401)
        self.assertEqual(self.call("/v1/models", token=self.client["key"])["data"][0]["id"], MODEL)
        self.call("/admin/remove", {"name": "alpha"})
        self.call("/admin/nodes", dict(n.config, token="Z" * 40), status=502)
        self.assertEqual(self.call("/v1/models", token=self.client["key"])["data"], [])
        self.call("/admin/revoke", {"id": self.client["id"]})
        self.call("/v1/models", token=self.client["key"], status=401)

    def test_route_and_exhaust_quota(self):
        a, b = self.register(), self.register("beta")
        key = self.client["key"]
        self.call(CHAT, dict(REQUEST, model="unknown"), key, 404)
        self.assertEqual([self.call(CHAT, REQUEST, key)["id"] for _ in range(2)], ["alpha", "beta"])
        a.status = 429
        self.assertEqual(self.call(CHAT, REQUEST, key)["id"], "beta")
        b.status = 400
        self.call(CHAT, REQUEST, key, 400)
        self.assertEqual(self.usage()["requests"], 3)
        b.status = 200
        self.call(CHAT, REQUEST, key)
        self.call(CHAT, REQUEST, key, 429)
        self.assertEqual(self.usage()["output_tokens"], 16)
        self.assertEqual(self.usage()["input_tokens"], 40)
        self.call("/admin/quota", {"id": self.client["id"], "quota": 5})
        self.call(CHAT, REQUEST, key)
        self.assertEqual(sum(n["donated"] for n in self.call("/admin/stats")["earnings"]), 5)

    def test_credit_settlement_and_replay(self):
        n = self.register(price=3)
        h = {"X-OIN-Max-Credits": "3"}
        key = self.client["key"]
        self.call(CHAT, REQUEST, key, 402, h)
        raw, signature = self.settle(5)
        self.call("/sandbox/settle", raw, None, 401, {"X-OIN-Signature": "invalid"})
        self.assertTrue(self.call("/sandbox/settle", raw, None, headers=signature)["duplicate"])
        self.settle(5, status=409)  # Same payment event against a different invoice.
        for amount in (5, 8):
            other, sig = signed_payment(SECRET, json.loads(raw)["invoice"], amount, "e2")
            self.call("/sandbox/settle", other, None, 409, {"X-OIN-Signature": sig})
        self.assertEqual(self.usage()["balance"], 5)
        self.call(CHAT, REQUEST, key, 402)  # No consent to spend.
        n.status = 400
        self.call(CHAT, REQUEST, key, 400, h)
        self.assertEqual(self.usage()["balance"], 5)
        n.status = 200
        self.call(CHAT, REQUEST, key, headers=h)
        self.assertEqual(self.usage()["balance"], 2)
        self.assertEqual(self.call("/admin/stats")["earnings"][0]["earned"], 3)
        self.call(CHAT, REQUEST, key, 402, h)
        self.server.shutdown()
        self.state.db.close()
        data = self.path.read_bytes()
        for value in (ADMIN, SECRET, key, NODE, "private-test-prompt", "hidden-reply"):
            self.assertNotIn(value.encode(), data)
        restored = Gateway(ADMIN, SECRET, self.path)
        try:
            self.assertEqual(restored.account(restored.authenticate(key, False))["balance"], 2)
            self.assertEqual(restored.models()["data"], [])
            self.assertTrue(restored.settle(raw, signature["X-OIN-Signature"])["duplicate"])
        finally:
            restored.db.close()

    def test_concurrent_capacity_and_credit_reservation(self):
        a = self.register(price=2)
        b = self.register("beta", price=2)
        self.settle(2)
        h = {"X-OIN-Max-Credits": "2"}
        key = self.client["key"]
        a.resume.clear()
        with concurrent.futures.ThreadPoolExecutor() as pool:
            first = pool.submit(self.call, CHAT, REQUEST, key, 200, h)
            try:
                self.assertTrue(a.entered.wait(2))
                self.assertEqual(self.usage()["reserved"], 2)
                self.call(CHAT, REQUEST, key, 402, h)
                self.call("/admin/remove", {"name": "alpha"}, status=409)
                self.settle(2, event="second")
                self.call("/admin/quota", {"id": self.client["id"], "quota": 1})
                self.call(CHAT, REQUEST, key, 429, h)
                self.call("/admin/quota", {"id": self.client["id"], "quota": 2})
                self.assertEqual(self.call(CHAT, REQUEST, key, headers=h)["id"], b.name)
            finally:
                a.resume.set()
            self.assertEqual(first.result()["id"], a.name)
        self.assertEqual(self.usage()["reserved"], 0)
        self.assertEqual(self.usage()["balance"], 0)

    def test_disconnect_restores_reservations_before_response(self):
        provider = self.register(price=2)
        self.settle(2)
        provider.resume.clear()
        try:
            conn = http.client.HTTPConnection("127.0.0.1", self.server.server_port, timeout=5)
            conn.request("POST", CHAT, encode(REQUEST), {
                "Authorization": "Bearer " + self.client["key"],
                "X-OIN-Max-Credits": "2", "Content-Type": "application/json"
            })
            self.assertTrue(provider.entered.wait(2))
            conn.close()
            for _ in range(30):
                if self.usage()["in_flight"] == 0:
                    break
                time.sleep(.05)
            account = self.usage()
            self.assertEqual(account["reserved"], 0)
            self.assertEqual(account["balance"], 2)
            self.assertEqual(account["requests"], 0)
        finally:
            provider.resume.set()

    def test_lost_provider_and_no_replay_on_partial_output(self):
        a = self.register()
        b = self.register("beta")
        key = self.client["key"]
        a.truncate = True
        self.call(CHAT, dict(REQUEST, stream=True), key)
        self.assertEqual(b.calls, 0)
        b.shutdown()
        b.server_close()
        self.assertEqual(self.call(CHAT, REQUEST, key)["id"], a.name)
        self.assertEqual(self.usage()["requests"], 1)

    def test_revocation_survives_restart(self):
        key = self.client["key"]
        current = self.call("/admin/rotate", {"id": self.client["id"]})["key"]
        self.call("/admin/revoke", {"id": self.client["id"]})
        self.server.shutdown()
        self.state.db.close()
        state = Gateway(ADMIN, SECRET, self.path)
        try:
            from server import Problem
            for invalid in (current, key):
                with self.assertRaises(Problem) as caught:
                    state.authenticate(invalid, False)
                self.assertEqual(caught.exception.status, 401)
        finally:
            state.db.close()

    def test_operator_cli(self):
        provider = self.register()
        self.call("/admin/remove", {"name": provider.name})
        key_file = self.path.with_name("client.key")
        env = dict(os.environ, OIN_ADMIN_TOKEN=ADMIN, OIN_API_TOKEN=NODE, OIN_SANDBOX_SECRET=SECRET)

        def run(*args, script="manage.py"):
            cmd = [sys.executable, "-B", str(Path(__file__).with_name(script)),
                   "--port", str(self.server.server_port), *args]
            return json.loads(subprocess.check_output(cmd, env=env, timeout=10))

        self.assertEqual(run("register", "mac", "--endpoint", provider.config["endpoint"])["price"], 0)
        issued = run("issue", "app", "--quota", "5", "--key-file", str(key_file))
        self.assertNotIn("key", issued)
        if os.name == "posix":
            self.assertEqual(key_file.stat().st_mode & 0o077, 0)
        env["OIN_CLIENT_KEY"] = key_file.read_text().strip()
        self.assertEqual(run("models")["data"][0]["id"], MODEL)
        self.assertEqual(run("usage")["quota"], 5)
        invoice = run("invoice", "7")["invoice"]
        payment = run("--invoice", invoice, "--credits", "7", script="sandbox.py")
        self.assertEqual(payment["result"]["credited"], 7)
        self.assertEqual(run("usage")["balance"], 7)
        self.assertEqual(run("revoke", issued["id"])["revoked"], issued["id"])

    def test_streams(self):
        n = self.register()
        key = self.client["key"]
        payload = dict(REQUEST, stream=True)
        self.assertIn(b"[DONE]", self.call(CHAT, payload, key))
        self.call(MESSAGES, payload, key, 400)
        h = {"anthropic-version": "2023-06-01"}
        self.assertIn(b"message_stop", self.call(MESSAGES, payload, key, headers=h))
        self.assertEqual(self.usage()["unmetered_streams"], 1)
        self.assertEqual(self.usage()["output_tokens"], 4)
        n.truncate = True
        self.assertNotIn(b"[DONE]", self.call(CHAT, payload, key))
        self.assertEqual(self.usage()["requests"], 2)
        self.assertEqual(self.usage()["in_flight"], 0)


if __name__ == "__main__":
    unittest.main()
