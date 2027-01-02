"""Small smoke check included in the app so packaged CPU and CUDA can be tested offline."""
import json
import socket

def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def inference(session):
    from node import MODEL, request
    path = "/v1/chat/completions"
    payload = {"model": MODEL, "messages": [{"role": "user", "content": "Count from one to five."}],
               "temperature": 0, "max_tokens": 16}
    for token in (None, "invalid"):
        for endpoint, data in [("/v1/models", None), (path, payload)]:
            require(request(session.port, token, endpoint, data)[0] == 401, "Authentication regression")
    print("PASS missing and wrong credentials rejected")
    status, result = session.call(path, payload)
    answer = json.loads(result)
    require(status == 200 and answer["choices"][0]["message"]["content"].strip()
            and answer["usage"]["completion_tokens"] > 0, "Missing real JSON output")
    print("PASS JSON completion and usage")
    status, result = session.call(path, {**payload, "stream": True})
    events = [line[5:].strip() for line in result.decode().splitlines() if line.startswith("data:")]
    require(status == 200 and events.count("[DONE]") == 1 and events[-1] == "[DONE]",
            "Incomplete SSE stream")
    require(any(json.loads(e)["choices"][0]["delta"].get("content") for e in events[:-1]),
            "Missing SSE output")
    print("PASS streamed content and one terminal event")


def stopped(session):
    with socket.socket() as probe:
        probe.settimeout(2)
        require(session.process.poll() is not None and
                probe.connect_ex(("127.0.0.1", session.port)) != 0, "Listener survived stop")
    print("PASS child exit and listener teardown")
