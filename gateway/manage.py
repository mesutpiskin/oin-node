"""Administer the OIN gateway from a local terminal."""
import argparse
import getpass
import http.client
import json
import os
from pathlib import Path
import sys


def ask(name):
    return os.getenv(name) or getpass.getpass(name + ": ")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", required=True, type=int, help="gateway port")
    actions = parser.add_subparsers(dest="action", required=True)
    register = actions.add_parser("register", help="probe a sharing session and register its model")
    register.add_argument("name")
    register.add_argument("--endpoint", default="http://127.0.0.1:8443")
    register.add_argument("--certificate", type=Path, help="current session PEM for HTTPS")
    register.add_argument("--price", type=int, default=0, help="sandbox credits per request")
    actions.add_parser("remove").add_argument("name")
    for action in ("issue", "rotate", "revoke", "quota"):
        cmd = actions.add_parser(action)
        cmd.add_argument("name" if action == "issue" else "id")
        if action in ("issue", "quota"):
            cmd.add_argument("--quota", required=True, type=int, help="absolute successful request limit")
        if action in ("issue", "rotate"):
            cmd.add_argument("--key-file", type=Path, help="new private file to receive the client secret")
    for action in ("stats", "models", "usage"):
        actions.add_parser(action)
    actions.add_parser("invoice").add_argument("credits", type=int)
    args = parser.parse_args()
    action = args.action
    client = action in ("models", "usage", "invoice")
    token = ask("OIN_CLIENT_KEY" if client else "OIN_ADMIN_TOKEN")
    path = ("/v1/" if client else "/admin/") + {
        "register": "nodes", "issue": "keys", "invoice": "invoices"
    }.get(action, action)
    fields = ("name", "id", "quota", "price", "endpoint", "credits")
    payload = {k: v for k, v in vars(args).items() if k in fields}
    if action == "register":
        payload["token"] = ask("OIN_API_TOKEN")
        if args.certificate:
            payload["certificate"] = args.certificate.read_text()
    if action in ("issue", "rotate") and not args.key_file and not sys.stdout.isatty():
        parser.error("provide --key-file when stdout is redirected")
    # Reserve an exclusive destination before rotating an existing credential.
    target = None
    if getattr(args, "key_file", None):
        os.umask(0o077)
        target = args.key_file.open("x")
    conn = http.client.HTTPConnection("127.0.0.1", args.port, timeout=15)
    try:
        headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
        conn.request("POST" if payload else "GET", path, json.dumps(payload) if payload else None,
                     headers)
        with conn.getresponse() as response:
            data = json.load(response)
            if response.status != 200:
                raise SystemExit(f'HTTP {response.status}: {data["error"]["code"]}')
            if target:
                target.write(data.pop("key") + "\n")
                target.flush()
                data["key_file"] = str(args.key_file)
            print(json.dumps(data, indent=2))
    finally:
        conn.close()
        if target:
            empty = target.tell() == 0
            target.close()
            if empty:
                args.key_file.unlink()


if __name__ == "__main__":
    main()
