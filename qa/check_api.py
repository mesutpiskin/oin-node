"""Exercise an actual OIN instance over loopback using Python's standard library."""
import argparse
import http.client
import ipaddress
import json
import os
from pathlib import Path
import selectors
import signal
import socket
import subprocess
import sys
import time
from contextlib import contextmanager
from urllib.parse import urlsplit

from consumer import Node


CHAT = "/v1/chat/completions"
PROMPT = "Count in English from one to five."
LONG_PROMPT = "Write a detailed story with at least twenty paragraphs about a lighthouse."


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def check_loopback(endpoint):
    require(ipaddress.ip_address(urlsplit(endpoint).hostname).is_loopback,
            "QA runs require a numeric loopback endpoint")


def pass_case(name):
    print("PASS " + name, flush=True)


def read_record(process, timeout=120):
    with selectors.DefaultSelector() as selector:
        selector.register(process.stdout, selectors.EVENT_READ)
        require(selector.select(timeout), "timed out waiting for subprocess")
    line = process.stdout.readline()
    require(line, "subprocess exited before reporting its result")
    return json.loads(line)


@contextmanager
def child(command, **kwargs):
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, **kwargs) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def command(driver, name):
    driver.stdin.write(name + "\n")
    driver.stdin.flush()
    return read_record(driver)


def json_request(node, path, payload=None, status=200):
    with node.request(path, payload) as response:
        require(response.status == status,
                f"{path} expected HTTP {status}, received {response.status}")
        require(response.headers.get_content_type() == "application/json",
                f"HTTP {status} did not return JSON")
        result = json.load(response)
        if status >= 400:
            require(isinstance(result.get("error"), dict), "missing error object")
        return result


def payload(model, **settings):
    return {"model": model, "messages": [{"role": "user", "content": PROMPT}],
            "max_tokens": 12, "temperature": 0, **settings}


def sse(response):
    require(response.status == 200, f"stream returned HTTP {response.status}")
    require(response.headers.get_content_type() == "text/event-stream", "invalid SSE type")
    data = []
    for line in response:
        line = line.decode("utf-8").rstrip("\r\n")
        if not line and data:
            yield "\n".join(data)
            data = []
        elif line.startswith("data:"):
            value = line[5:]
            data.append(value[1:] if value.startswith(" ") else value)
    require(not data, "unterminated SSE event")


def normal_stream(node, model):
    content = []
    finish = None
    done = False
    with node.request(CHAT, payload(model, stream=True)) as response:
        for event in sse(response):
            require(not done, "SSE event after [DONE]")
            if event == "[DONE]":
                require(finish in ("length", "stop"), "SSE completed without a finish reason")
                done = True
                continue
            frame = json.loads(event)
            require("error" not in frame, "SSE generation failed")
            require(frame["model"] == model, "SSE returned another model")
            choice = frame["choices"][0]
            text = choice["delta"].get("content") or ""
            require(isinstance(text, str), "invalid SSE content")
            if text:
                require(finish is None, "content after finish")
                content.append(text)
            if choice.get("finish_reason") is not None:
                require(finish is None, "duplicate finish reason")
                finish = choice["finish_reason"]
    require(done and "".join(content).strip(), "incomplete or empty SSE")
    pass_case("SSE content, finish reason and one terminal [DONE]")


def web_consumer(endpoint, token, ca_file=None):
    script = Path(__file__).with_name("consumer.py")
    env = {**os.environ, "OIN_API_TOKEN": token}
    args = [sys.executable, str(script), "--endpoint", endpoint]
    if ca_file:
        args.extend(["--ca-file", ca_file])
    with child(args, env=env) as app:
        port = read_record(app)["port"]
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=90)
        try:
            connection.request("POST", "/ask", json.dumps({"prompt": PROMPT}),
                               {"Content-Type": "application/json"})
            with connection.getresponse() as response:
                require(response.status == 200, "independent web server failed")
                data = response.read()
                require(token.encode() not in data, "credential in consumer response")
                body = json.loads(data)
                require(set(body) == {"answer"} and body["answer"].strip(),
                        "invalid consumer answer")
        finally:
            connection.close()
    pass_case("separate web server, server-side credential, nonempty answer")


def contract(endpoint, token):
    check_loopback(endpoint)
    node = Node(endpoint, token)
    for invalid in (None, "invalid-oin-test-key"):
        bad_node = Node(endpoint, invalid)
        json_request(bad_node, "/v1/models", status=401)
        json_request(bad_node, CHAT, {}, status=401)
    pass_case("missing and incorrect bearer receive 401 on both routes")

    listing = json_request(node, "/v1/models")
    require(listing["object"] == "list" and len(listing["data"]) == 1, "model list mismatch")
    model = listing["data"][0]["id"]
    require(isinstance(model, str) and model and not model.startswith("/"),
            "invalid external model identifier")
    for invalid in ({"model": model}, payload(model, max_tokens=-1),
                    payload(model, stream="true"), payload(model, unsupported=True)):
        json_request(node, CHAT, invalid, 400)
    over_context = [{"role": "user", "content": " blue" * 3000}]
    json_request(node, CHAT, payload(model, messages=over_context), 400)
    json_request(node, CHAT, payload("not-a-shared-model"), 404)
    pass_case("model list, invalid request 400, unavailable model 404")

    answer = json_request(node, CHAT, payload(model))
    require(answer["model"] == model, "response model mismatch")
    choice = answer["choices"][0]
    require(choice["message"]["role"] == "assistant" and choice["message"]["content"].strip(),
            "missing assistant response")
    require(choice["finish_reason"] in ("stop", "length"), "invalid JSON finish reason")
    usage = answer["usage"]
    require(usage["prompt_tokens"] > 0 and 0 < usage["completion_tokens"] <= 12,
            "invalid token accounting")
    require(usage["total_tokens"] == usage["prompt_tokens"] + usage["completion_tokens"],
            "token totals differ")
    pass_case("JSON completion and token accounting")
    normal_stream(node, model)
    web_consumer(endpoint, token)
    return node, model


def long_stream(node, model, max_tokens=128):
    return node.request(CHAT, payload(model, max_tokens=max_tokens, stream=True,
                                      messages=[{"role": "user", "content": LONG_PROMPT}]))


def first_content(events):
    for event in events:
        require(event != "[DONE]", "stream ended before first content")
        if json.loads(event)["choices"][0]["delta"].get("content"):
            return
    raise AssertionError("stream disconnected before first content")


def disconnect(node, model):
    with long_stream(node, model) as response:
        first_content(sse(response))
        json_request(node, CHAT, payload(model), status=429)
    # Some HTTP servers observe the disconnect on their next write.
    started = time.monotonic()
    while True:
        with node.request(CHAT, payload(model, max_tokens=6)) as response:
            if response.status == 200:
                require(json.load(response)["choices"][0]["message"]["content"].strip(),
                        "empty response after cancellation")
                break
            require(response.status == 429, f"unexpected recovery HTTP {response.status}")
        require(time.monotonic() - started < 10, "generation slot stayed busy after disconnect")
        time.sleep(0.05)
    pass_case("concurrent request 429 and new completion after SSE disconnect")


def assert_port_closed(endpoint):
    url = urlsplit(endpoint)
    try:
        conn = socket.create_connection((url.hostname, url.port), timeout=2)
    except ConnectionRefusedError:
        return
    conn.close()
    raise AssertionError("listener still accepts connections after stop")


def overlap(driver, endpoint, node, model):
    # Test mutual exclusion while the owner is streaming. A 128-token throughput
    # test can exceed the service deadline on a virtual CPU before normal EOF.
    with long_stream(node, model, max_tokens=16) as response:
        events = sse(response)
        first_content(events)
        require(command(driver, "begin").get("error") == "BUSY", "local bypassed busy slot")
        tail = list(events)
        require(tail and tail[-1] == "[DONE]" and tail.count("[DONE]") == 1,
                "remote stream did not complete normally after the local attempt")
        require(any(json.loads(event)["choices"][0]["delta"].get("content")
                    for event in tail[:-1]), "remote stream did not resume producing content")
    require(command(driver, "isolated")["ok"], "remote output reached the local event channel")
    require(command(driver, "begin").get("started"), "local generation did not start")
    json_request(node, CHAT, payload(model), status=429)
    require(command(driver, "closeDuringLocal")["ok"], "local generation lost on API stop")
    assert_port_closed(endpoint)
    pass_case("local and remote contention both ways, event isolation, local chat survives stop")


def lifecycle(driver, endpoint, token, node, model):
    with long_stream(node, model) as response:
        events = sse(response)
        first_content(events)
        require(command(driver, "stop").get("ok") is True, "stop failed")
        try:
            for event in events:
                require(event != "[DONE]", "stopped stream signaled normal completion")
        except (http.client.IncompleteRead, ConnectionResetError):
            pass
    assert_port_closed(endpoint)
    require(command(driver, "local").get("ok") is True, "local chat failed after stop")
    fresh = command(driver, "start")
    check_loopback(fresh["endpoint"])
    require(token != fresh["token"], "reopened sharing reused the credential")
    json_request(Node(fresh["endpoint"], token), "/v1/models", status=401)
    json_request(Node(fresh["endpoint"], fresh["token"]), "/v1/models")
    pass_case("stop interrupts stream, closes listener, preserves local chat, rotates credential")

    # The driver owns one helper. Verify both parent PID and executable before
    # terminating that process to exercise an actual unplanned engine exit.
    helper = subprocess.check_output(["pgrep", "-P", str(driver.pid)], text=True).split()
    require(len(helper) == 1, "expected one helper process owned by the QA driver")
    process_info = subprocess.check_output(
        ["ps", "-ww", "-p", helper[0], "-o", "ppid=", "-o", "comm="], text=True
    ).strip().split(None, 1)
    require(process_info[0] == str(driver.pid) and
            os.path.samefile(process_info[1], os.environ["LIC_TEST_HELPER"]),
            "could not confirm the QA helper executable and parent")
    os.kill(int(helper[0]), signal.SIGTERM)
    fresh_node = Node(fresh["endpoint"], fresh["token"])
    json_request(fresh_node, CHAT, payload(model), 503)
    require(json_request(fresh_node, "/v1/models")["data"] == [],
            "unavailable model was still advertised")
    require(command(driver, "stop").get("ok") is True, "second stop failed")
    assert_port_closed(fresh["endpoint"])
    pass_case("helper exit returns HTTP 503, removes the unavailable model and leaves the driver responsive")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--driver", help="path to the native pilot executable")
    group.add_argument("--endpoint", help="already running loopback endpoint")
    args = parser.parse_args()
    if args.endpoint:
        token = os.environ.get("OIN_API_TOKEN")
        if not token:
            parser.error("set OIN_API_TOKEN")
        node, model = contract(args.endpoint, token)
        disconnect(node, model)
        return
    with child([args.driver]) as driver:
        with socket.socket() as occupied:
            occupied.bind(("127.0.0.1", 0))
            occupied.listen()
            result = command(driver, f"bind {occupied.getsockname()[1]}")
            require(result == {"error": "BIND_FAILED", "listener": False, "sharing": False},
                    "port conflict did not leave sharing disabled")
        opened = command(driver, "start")
        pass_case("occupied port fails closed and sharing can retry")
        endpoint, token = opened["endpoint"], opened["token"]
        node, model = contract(endpoint, token)
        disconnect(node, model)
        overlap(driver, endpoint, node, model)
        fresh = command(driver, "start")
        check_loopback(fresh["endpoint"])
        lifecycle(driver, fresh["endpoint"], fresh["token"],
                  Node(fresh["endpoint"], fresh["token"]), model)
        driver.stdin.write("quit\n")
        driver.stdin.flush()
        require(driver.wait(timeout=15) == 0, "driver did not exit cleanly")


if __name__ == "__main__":
    main()
