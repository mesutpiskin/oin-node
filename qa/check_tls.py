"""Check session pinning against the production HTTPS stack over loopback."""
import ssl
import sys
import tempfile
from pathlib import Path
from check_api import child, command, json_request, require, assert_port_closed
from check_private import verified_session
from consumer import Node


def main(driver):
    with child([driver]) as proc, tempfile.TemporaryDirectory() as directory:
        first = command(proc, "tls")
        cert = Path(directory) / "session.pem"
        cert.write_text(first["certificate"])
        verified_session(first["endpoint"], first["token"], str(cert))
        require(command(proc, "stop")["ok"], "could not revoke session")
        assert_port_closed(first["endpoint"])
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
