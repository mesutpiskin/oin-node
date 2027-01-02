"""Narrow text tools, PNG vision and embeddings requests to supported data."""
import base64
import json
import re
import struct


def check(condition):
    if not condition:
        raise ValueError("Unsupported input")


def text(s):
    return isinstance(s, str) and 0 < len(s) <= 16384 and bool(s.strip())


def picture(part):
    check(set(part) == {"type", "image_url"})
    src = part["image_url"]
    check(isinstance(src, dict) and set(src) == {"url"})
    uri = src["url"]
    prefix = "data:image/png;base64,"
    check(isinstance(uri, str) and uri.startswith(prefix))
    data = base64.b64decode(uri[len(prefix):], validate=True)
    check(data.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR") and len(data) >= 33)
    width, height = struct.unpack(">II", data[16:24])
    check(0 < width <= 2048 and 0 < height <= 2048)


def validate_history(turns, schemas):
    """Require an immediate, matching tool result for each prior assistant call."""
    pending = set()
    seen = set()
    kinds = {"number": (int, float), "integer": (int,), "boolean": (bool,), "string": (str,)}
    for turn in turns:
        check(isinstance(turn, dict))
        if pending:
            check(set(turn) == {"role", "tool_call_id", "content"} and turn["role"] == "tool")
            key = turn["tool_call_id"]
            check(isinstance(key, str) and key in pending and text(turn["content"]))
            pending.remove(key)
        elif "tool_calls" in turn:
            check(turn.get("role") == "assistant" and not turn.keys() - {"role", "content", "tool_calls"})
            check(turn.get("content") in (None, "") or text(turn["content"]))
            calls = turn["tool_calls"]
            check(isinstance(calls, list) and 1 <= len(calls) <= 8)
            for call in calls:
                check(isinstance(call, dict) and set(call) == {"id", "type", "function"})
                key = call["id"]
                check(call["type"] == "function" and isinstance(key, str)
                      and re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", key) and key not in seen)
                fn = call["function"]
                check(isinstance(fn, dict) and set(fn) == {"name", "arguments"})
                check(isinstance(fn["name"], str) and fn["name"] in schemas and text(fn["arguments"]))
                schema = schemas[fn["name"]]
                values = json.loads(fn["arguments"])
                check(isinstance(values, dict) and set(schema.get("required", [])) <= values.keys())
                for field, value in values.items():
                    spec = schema["properties"].get(field)
                    check(spec and type(value) in kinds[spec["type"]])
                pending.add(key)
                seen.add(key)
        else:
            check(set(turn) == {"role", "content"} and turn["role"] in ("system", "user", "assistant"))
            check(text(turn["content"]))
    check(not pending and turns[-1]["role"] in ("user", "tool"))


def validate(mode, data):
    check(isinstance(data, dict) and data.get("model") == "oin-" + mode)
    if mode == "embeddings":
        check(set(data) == {"input", "model"})
        batch = data["input"]
        if isinstance(batch, str):
            batch = [batch]
        check(isinstance(batch, list) and 1 <= len(batch) <= 16 and all(map(text, batch)))
        return
    fields = {"model", "messages", "max_tokens", "temperature", "stream"}
    if mode == "tools":
        fields.update(["tools", "tool_choice"])
    check(not data.keys() - fields and data.get("stream", False) is False)
    limit = data.setdefault("max_tokens", 128)
    check(type(limit) is int and 1 <= limit <= 1024)
    temp = data.setdefault("temperature", 0)
    check(type(temp) in (int, float) and 0 <= temp <= 2)
    turns = data.get("messages")
    check(isinstance(turns, list) and 1 <= len(turns) <= 32)
    if mode == "tools":
        validate_history(turns, tool_schemas(data))
        return
    images = 0
    for turn in turns:
        check(isinstance(turn, dict) and set(turn) == {"role", "content"})
        check(turn["role"] in ("system", "user", "assistant"))
        parts = turn["content"]
        if text(parts):
            continue
        check(mode == "vision" and turn["role"] == "user" and isinstance(parts, list)
              and 1 <= len(parts) <= 8)
        for part in parts:
            check(isinstance(part, dict))
            if part.get("type") == "image_url":
                picture(part)
                images += 1
            else:
                check(set(part) == {"type", "text"} and part["type"] == "text" and text(part["text"]))
    check(turns[-1]["role"] == "user")
    check(images == 1)


def tool_schemas(data):
    tools = data.get("tools")
    check(isinstance(tools, list) and 1 <= len(tools) <= 8)
    check(data.get("tool_choice", "auto") in ("required", "auto", "none"))
    schemas = {}
    for tool in tools:
        check(isinstance(tool, dict) and set(tool) == {"type", "function"} and tool["type"] == "function")
        fn = tool["function"]
        check(isinstance(fn, dict) and not fn.keys() - {"name", "description", "parameters"})
        name = fn.get("name")
        check(isinstance(name, str) and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_-]{0,63}", name)
              and name not in schemas)
        check("description" not in fn or text(fn["description"]))
        params = fn.get("parameters")
        check(isinstance(params, dict) and params.get("type") == "object"
              and not params.keys() - {"type", "properties", "required"})
        properties = params.get("properties")
        check(isinstance(properties, dict) and len(properties) <= 32)
        required = params.get("required", [])
        check(isinstance(required, list) and all(isinstance(k, str) and k in properties for k in required))
        for key, spec in properties.items():
            check(re.fullmatch(r"[A-Za-z_][A-Za-z0-9_-]{0,63}", key) and isinstance(spec, dict)
                  and not spec.keys() - {"type", "description"}
                  and spec.get("type") in ("number", "integer", "string", "boolean")
                  and ("description" not in spec or text(spec["description"])))
        schemas[name] = params
    return schemas
