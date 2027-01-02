"""Simulate one test provider settlement on loopback. No monetary instruments."""
import argparse
import hmac
import http.client
import json
import os
import secrets


def signed_payment(secret, invoice, credits, event):
    data = {"invoice": invoice, "credits": credits, "event": event,
            "mode": "sandbox", "state": "paid"}
    raw = json.dumps(data, separators=(",", ":")).encode()
    return raw, hmac.digest(secret.encode(), raw, "sha256").hex()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", required=True, type=int)
    parser.add_argument("--invoice", required=True)
    parser.add_argument("--credits", required=True, type=int)
    parser.add_argument("--event", help="reuse the event ID to retry a delivery")
    args = parser.parse_args()
    secret = os.getenv("OIN_SANDBOX_SECRET", "")
    if not 32 <= len(secret) <= 256:
        parser.error("set the sandbox provider secret in OIN_SANDBOX_SECRET")
    event = args.event or secrets.token_hex(16)
    raw, signature = signed_payment(secret, args.invoice, args.credits, event)
    conn = http.client.HTTPConnection("127.0.0.1", args.port, timeout=5)
    try:
        conn.request("POST", "/sandbox/settle", raw,
                     {"X-OIN-Signature": signature, "Content-Type": "application/json"})
        with conn.getresponse() as response:
            print(json.dumps({"event": event, "result": json.load(response)}))
            if response.status != 200:
                raise SystemExit(1)
    finally:
        conn.close()


if __name__ == "__main__":
    main()
