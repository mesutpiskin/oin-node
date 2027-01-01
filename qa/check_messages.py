"""Loopback acceptance for Messages, advanced sampling and queue admission."""
import argparse
from contextlib import closing
import http.client
import json
import select
import time

from check_api import (CHAT, PROMPT, check_loopback, child, command, first_content,
                       json_request, long_stream, pass_case, payload, require, sse)
from consumer import Node


MESSAGES = "/v1/messages"
VERSION = "2023-06-01"


def send(node, body, *, path=MESSAGES, version=VERSION, wait=None):
    conn = http.client.HTTPConnection(node.url.hostname, node.url.port, timeout=180)
    headers = {"Content-Type": "application/json"}
    if path == MESSAGES:
        headers["x-api-key"] = node.token
        if version:
            headers["anthropic-version"] = version
    else:
        headers["Authorization"] = "Bearer " + node.token
    if wait is not None:
        headers["X-OIN-Queue-Ms"] = str(wait)
    conn.request("POST", path, json.dumps(body), headers)
    return conn


def read(conn, status=200):
    with conn.getresponse() as response:
        require(response.status == status, f"expected HTTP {status}, got {response.status}")
        return json.load(response)


def get(node, body, status=200, **kwargs):
    with closing(send(node, body, **kwargs)) as conn:
        return read(conn, status)


def messages(node, model):
    body = payload(model, system=[{"type": "text", "text": "Answer briefly."}],
                   top_k=20, max_tokens=6,
                   messages=[{"role": "user", "content": [{"type": "text", "text": PROMPT}]}])
    wrong = Node(node.url.geturl(), "invalid")
    for client, request, status, kind, version in (
            (wrong, body, 401, "authentication_error", VERSION),
            (node, body, 400, "invalid_request_error", None),
            (node, body, 400, "invalid_request_error", "wrong-version"),
            (node, {**body, "tools": []}, 400, "invalid_request_error", VERSION),
            (node, {**body, "max_tokens": 0}, 400, "invalid_request_error", VERSION),
            (node, {**body, "model": "missing"}, 404, "not_found_error", VERSION)):
        error = get(client, request, status, version=version)
        require(error["type"] == "error" and error["error"]["type"] == kind,
                "wrong Messages error type")
    pass_case("Messages authentication, version, model and text-only validation")

    message = get(node, body)
    require(message["type"] == "message" and message["model"] == model and
            message["id"].startswith("msg_") and message["role"] == "assistant" and
            message["stop_reason"] in ("max_tokens", "end_turn") and
            message["stop_sequence"] is None and message["content"][0]["type"] == "text" and
            message["content"][0]["text"].strip() and message["usage"]["input_tokens"] > 0 and
            0 < message["usage"]["output_tokens"] <= 6, "invalid Messages response")
    pass_case("Messages JSON response and token counts")

    events = []
    with closing(send(node, {**body, "stream": True})) as conn, conn.getresponse() as response:
        require(response.status == 200 and response.headers.get_content_type() == "text/event-stream",
                "expected a Messages stream")
        name = None
        for line in response:
            if line.startswith(b"event:"):
                name = line.split(b":", 1)[1].decode().strip()
            if line.startswith(b"data:"):
                event = json.loads(line.split(b":", 1)[1])
                require(event["type"] == name, "missing or mismatched event name")
                name = None
                events.append(event)
    kinds = [e["type"] for e in events]
    require(kinds[:2] == ["message_start", "content_block_start"] and
            len(events) >= 6 and set(kinds[2:-3]) == {"content_block_delta"} and
            kinds[-3:] == ["content_block_stop", "message_delta", "message_stop"],
            "invalid Messages event order")
    require(events[0]["message"]["usage"]["input_tokens"] == message["usage"]["input_tokens"]
            and events[-2]["usage"] == message["usage"] and
            events[-2]["delta"]["stop_reason"] == message["stop_reason"] and
            "".join(e["delta"]["text"] for e in events[2:-3]) == message["content"][0]["text"],
            "deterministic JSON and SSE results differ")
    pass_case("Messages named SSE events and cumulative usage match greedy JSON")


def structured(node, model):
    request = payload(model, min_p=0.05, top_k=30, seed=42, repeat_penalty=1.0,
                      response_format={"type": "json_object"}, max_tokens=32,
                      messages=[{"role": "user", "content": 'Return exactly {"a":1} as JSON.'}])
    json_request(node, CHAT, {**request, "min_p": 1.1}, 400)
    json_request(node, CHAT, {**request, "stop": "}"}, 400)
    truncated = json_request(node, CHAT, {**request, "max_tokens": 1}, 422)
    require(truncated["error"]["code"] == "INCOMPLETE_JSON", "truncated JSON was accepted")
    output = json_request(node, CHAT, request)
    require(isinstance(json.loads(output["choices"][0]["message"]["content"]), dict),
            "structured output is not a JSON object")
    pass_case("advanced sampling, valid JSON object and rejection of truncated output")


def queue(node, model):
    body = payload(model, max_tokens=3)
    get(node, body, 400, wait=30001)
    with long_stream(node, model) as stream:
        first_content(sse(stream))
        busy = get(node, body, 429)
        require(busy["error"]["type"] == "rate_limit_error", "busy error mismatch")
        expired = get(node, body, 429, wait=5)
        require(expired["error"]["message"] == "queue_timeout", "timeout mismatch")
        # If the disconnected request runs, it would hold the engine for 128
        # tokens. The first live waiter should instead get the next slot.
        send(node, payload(model, max_tokens=128), wait=30000).close()
        first = send(node, {**body, "stream": True, "max_tokens": 8}, wait=30000)
        time.sleep(0.03)
        second = send(node, body, path=CHAT, wait=30000)
    with closing(first), closing(second):
        ready, _, _ = select.select([first.sock, second.sock], [], [], 35)
        require(first.sock in ready, "second client overtook the first or admission stalled")
        with first.getresponse() as response:
            require(any(json.loads(v)["type"] == "message_stop" for v in sse(response)),
                    "queued Messages stream did not complete")
        require(read(second)["choices"][0]["message"]["content"], "queued chat failed")
    pass_case("default busy, queue timeout, disconnect and FIFO across API families")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--driver", required=True)
    args = parser.parse_args()
    with child([args.driver]) as driver:
        session = command(driver, "start")
        check_loopback(session["endpoint"])
        node = Node(session["endpoint"], session["token"])
        model = json_request(node, "/v1/models")["data"][0]["id"]
        messages(node, model)
        structured(node, model)
        queue(node, model)
        require(command(driver, "isolated")["ok"], "remote output reached local chat")
        require(command(driver, "begin").get("started"), "local chat failed to start")
        pending = send(node, payload(model), wait=30000)
        with closing(pending):
            require(command(driver, "closeDuringLocal")["ok"], "stop disrupted local chat")
            try:
                pending.getresponse()
            except (http.client.RemoteDisconnected, ConnectionResetError):
                pass
            else:
                raise AssertionError("queued request survived sharing shutdown")
        pass_case("sharing shutdown cancels queued work and preserves local generation")
        driver.stdin.write("quit\n")
        driver.stdin.flush()
        require(driver.wait(timeout=15) == 0, "driver did not exit cleanly")


if __name__ == "__main__":
    main()
