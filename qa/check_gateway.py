"""Run the gateway against real, isolated loopback pilots. No persistent accounts."""
import argparse
import hmac
import http.client
import json
from contextlib import ExitStack
import os
from pathlib import Path
import secrets
import sys

from check_api import CHAT, child, command, json_request, pass_case, payload, read_record, require
from consumer import Node


def sandbox(admin, endpoint, webhook, model, session, count):
    """A separate test account pays a simulated provider for one real answer."""
    for i in range(count):
        json_request(admin, "/admin/remove", {"name": f"pilot-{i}"})
    json_request(admin, "/admin/nodes", {
        "name": "metered", **({"certificate": session["certificate"]} if session.get("certificate") else {}), "endpoint": session["endpoint"], "token": session["token"], "price": 2})
    account = json_request(admin, "/admin/keys", {"name": "sandbox", "quota": 3})
    client = Node(endpoint, account["key"])
    invoice = json_request(client, "/v1/invoices", {"credits": 3})
    event = dict(invoice, event="test-1", state="paid")
    raw = json.dumps(event).encode()
    signature = hmac.digest(webhook.encode(), raw, "sha256").hex()

    def send(path, body, headers):
        conn = http.client.HTTPConnection("127.0.0.1", client.url.port, timeout=150)
        try:
            conn.request("POST", path, body, {"Content-Type": "application/json", **headers})
            response = conn.getresponse()
            require(response.status == 200, f"sandbox HTTP {response.status}")
            return json.load(response)
        finally:
            conn.close()

    for expected in (3, 0):
        result = send("/sandbox/settle", raw, {"X-OIN-Signature": signature})
        require(result["credited"] == expected, "duplicate sandbox credit")
    body = payload(model, max_tokens=5)
    json_request(client, CHAT, body, 402)
    result = send(CHAT, json.dumps(body), {
        "Authorization": "Bearer " + account["key"], "X-OIN-Max-Credits": "2"})
    require(result["choices"][0]["message"]["content"], "no metered answer")
    usage = json_request(client, "/v1/usage")
    require(usage["balance"] == 1 and usage["spent"] == 2, "incorrect account debit")
    stats = json_request(admin, "/admin/stats")
    require(any(row["provider"] == "metered" and row["earned"] == 2
                for row in stats["earnings"]), "incorrect provider earnings")
    pass_case("sandbox invoice replay, explicit spending limit and metered inference")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--driver", required=True)
    parser.add_argument("--providers", default=1, type=int, choices=(1, 2))
    args = parser.parse_args()
    server = Path(__file__).resolve().parents[1] / "gateway" / "server.py"
    with ExitStack() as stack:
        admin_secret = secrets.token_urlsafe(32)
        webhook = secrets.token_urlsafe(32)
        gateway = stack.enter_context(child(
            [sys.executable, "-B", str(server), "--port", "0"],
            env=dict(os.environ, OIN_ADMIN_TOKEN=admin_secret, OIN_SANDBOX_SECRET=webhook)))
        endpoint = "http://127.0.0.1:" + str(read_record(gateway)["port"])
        admin = Node(endpoint, admin_secret)
        pilots = []
        for index in range(args.providers):
            proc = stack.enter_context(child([args.driver]))
            pilots.append(proc)
            session = command(proc, "tls" if index == 0 else "start")
            cert = {"certificate":session["certificate"]} if session.get("certificate") else {}
            result = json_request(admin, "/admin/nodes", {
                "name": f"pilot-{index}", **cert, "endpoint": session["endpoint"], "token": session["token"]})
            model = result["model"]
        account = json_request(admin, "/admin/keys", {"name": "trial", "quota": args.providers})
        client = Node(endpoint, account["key"])
        require(model in [m["id"] for m in json_request(client, "/v1/models")["data"]],
                "registered model missing")
        pass_case("gateway discovers real providers with independent credentials")
        total = 0
        for _ in pilots:
            response = json_request(client, CHAT, payload(model, max_tokens=6))
            require(response["choices"][0]["message"]["content"].strip(), "empty answer")
            total += response["usage"]["completion_tokens"]
        usage = json_request(client, "/v1/usage")
        require(usage["requests"] == args.providers and usage["output_tokens"] == total
                and usage["spent"] == 0, "inaccurate volunteer accounting")
        stats = json_request(admin, "/admin/stats")
        require(len(stats["earnings"]) == args.providers, "not all providers served a request")
        pass_case("real inference, provider selection and volunteer token accounting")
        json_request(client, CHAT, payload(model), 429)
        ident = {"id": account["id"]}
        rotated = json_request(admin, "/admin/rotate", ident)
        json_request(client, "/v1/models", status=401)
        replacement = Node(endpoint, rotated["key"])
        json_request(replacement, "/v1/models")
        json_request(admin, "/admin/revoke", ident)
        json_request(replacement, "/v1/models", status=401)
        pass_case("quota enforcement, rotation and revocation across the gateway")
        sandbox(admin, endpoint, webhook, model, session, args.providers)
        for proc in pilots:
            require(command(proc, "isolated")["ok"], "remote events reached desktop")
            require(command(proc, "stop")["ok"], "provider stop failed")
            proc.stdin.write("quit\n")
            proc.stdin.flush()
            require(proc.wait(timeout=15) == 0, "pilot cleanup failed")


if __name__ == "__main__":
    main()
