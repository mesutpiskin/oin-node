"""Check session pinning against the production HTTPS stack over loopback."""
import ssl
import sys
import tempfile
from pathlib import Path
from check_api import child, command, json_request, require, payload, CHAT
from consumer import Node


def main(driver):
    with child([driver]) as proc, tempfile.TemporaryDirectory() as directory:
        first = command(proc, "tls")
        cert = Path(directory) / "session.pem"
        cert.write_text(first["certificate"])
        session = Node(first["endpoint"], first["token"], str(cert))
        model = json_request(session, "/v1/models")["data"][0]["id"]
        result = json_request(session, CHAT, payload(model))
        require(result["choices"][0]["message"]["content"].strip(), "empty TLS response")
        require(command(proc, "stop")["ok"], "could not revoke session")
        second = command(proc, "tls")
        stale = Node(second["endpoint"], second["token"], str(cert))
        try:
            json_request(stale, "/v1/models")
        except ssl.SSLCertVerificationError:
            print("PASS verified TLS inference and rejection of a different session certificate")
        else:
            raise AssertionError("stale trust anchor accepted")
        require(command(proc, "stop")["ok"], "could not stop HTTPS")
        proc.stdin.write("quit\n")
        proc.stdin.flush()
        require(proc.wait(timeout=15) == 0, "driver exit failed")


if __name__ == "__main__":
    main(sys.argv[1])
