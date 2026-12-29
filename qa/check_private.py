"""Run on an authorized second device while the provider shares over private HTTPS."""
import argparse
import getpass
import ipaddress
from urllib.parse import urlsplit

from check_api import (CHAT, assert_port_closed, json_request, normal_stream,
                       pass_case, payload, require, web_consumer)
from consumer import Node


def private_endpoint(endpoint):
    url = urlsplit(endpoint)
    host = ipaddress.IPv4Address(url.hostname)
    if not (url.scheme == "https" and url.port and any(
            host in ipaddress.ip_network(net)
            for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))):
        raise ValueError("expected an RFC 1918 IPv4 HTTPS endpoint with explicit port")
    return endpoint


def verified_session(endpoint, token, cert):
    json_request(Node(endpoint, None, cert), "/v1/models", status=401)
    node = Node(endpoint, token, cert)
    model = json_request(node, "/v1/models")["data"][0]["id"]
    result = json_request(node, CHAT, payload(model))
    require(result["model"] == model and result["choices"][0]["message"]["content"].strip(),
            "missing or mismatched HTTPS completion")
    pass_case("verified HTTPS, bearer required, JSON completion")
    normal_stream(node, model)
    web_consumer(endpoint, token, cert)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--endpoint", required=True, type=private_endpoint)
    parser.add_argument("--ca-file", required=True, help="current session PEM from the provider")
    args = parser.parse_args()
    token = getpass.getpass("Session bearer token: ")
    require(token, "empty token")
    verified_session(args.endpoint, token, args.ca_file)
    input("Stop sharing on the provider, then press Enter here. ")
    assert_port_closed(args.endpoint)
    pass_case("provider refused a new connection after stop")


if __name__ == "__main__":
    main()
