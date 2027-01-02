import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from assets import MODELS, download, verify
from protocol import validate
from smoke import square


class PinsTest(unittest.TestCase):
    def test_all_pins(self):
        for mode, rows in MODELS.items():
            self.assertEqual(len(rows), 2 if mode == "vision" else 1)
            for repo, name, size, digest in rows:
                self.assertRegex(repo, "/resolve/[0-9a-f]{40}$")
                self.assertRegex(digest, "^[0-9a-f]{64}$")
                self.assertTrue(name.endswith(".gguf"))
                self.assertGreater(size, 0)

    def test_invalid_download_does_not_persist_or_replace(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root)
            path = folder / "demo.gguf"
            digest = hashlib.sha256(b"verified").hexdigest()

            def fake(command, check):
                Path(command[command.index("-o") + 1]).write_bytes(b"rejected")

            with patch("assets.subprocess.run", fake):
                with self.assertRaises(ValueError):
                    download(folder, "https://example.invalid", path.name, digest, 8)
                self.assertEqual(list(folder.iterdir()), [])
                path.write_bytes(b"original")
                with self.assertRaises(ValueError):
                    download(folder, "https://example.invalid", path.name, digest, 8)
                self.assertEqual(path.read_bytes(), b"original")
                path.write_bytes(b"verified")
                self.assertEqual(verify(path, digest, 8), path)
                with self.assertRaises(ValueError):
                    verify(path, digest, 7)


class RequestTest(unittest.TestCase):
    def test_tool_results(self):
        params = {"type": "object", "properties": {"count": {"type": "integer"}}}
        tool = {"type": "function", "function": {"name": "count", "parameters": params}}
        fn = {"name": "count", "arguments": '{"count":1}'}
        call = {"type": "function", "id": "c1", "function": fn}
        turns = [{"role": "user", "content": "count"},
                 {"role": "assistant", "tool_calls": [call]},
                 {"role": "tool", "tool_call_id": "c1", "content": "done"}]
        data = {"model": "oin-tools", "tools": [tool], "messages": turns}
        validate("tools", data)
        turns[-1]["tool_call_id"] = "c2"
        with self.assertRaises(ValueError):
            validate("tools", data)
        turns[-1]["tool_call_id"] = "c1"
        fn["arguments"] = '{"count":true}'
        with self.assertRaises(ValueError):
            validate("tools", data)

    def test_vision(self):
        src = {"url": square((255, 0, 0))}
        parts = [{"type": "image_url", "image_url": src}]
        body = {"model": "oin-vision", "messages": [{"role": "user", "content": parts}]}
        validate("vision", body)
        parts.append(parts[0])
        with self.assertRaises(ValueError):
            validate("vision", body)
        parts.pop()
        for url in ("http://test.invalid/picture.png", "file:///invalid",
                    "data:image/png;base64,!!", "data:image/png;base64,Zm9v"):
            src["url"] = url
            with self.assertRaises(ValueError):
                validate("vision", body)

    def test_embeddings(self):
        for values in ("hello", ["a", "b"]):
            validate("embeddings", {"model": "oin-embeddings", "input": values})
        for values in ([1, 2], ["a"] * 17, ["a", ""], [], None):
            with self.assertRaises(ValueError):
                validate("embeddings", {"model": "oin-embeddings", "input": values})

    def test_tool_schema_and_controls(self):
        params = {"type": "object", "properties": {"count": {"type": "integer"}}}
        tool = {"type": "function", "function": {"name": "count", "parameters": params}}
        body = {"model": "oin-tools", "messages": [{"role": "user", "content": "hi"}],
                "tools": [tool]}
        validate("tools", body)
        for override in (dict(model="other"), dict(stream=True), dict(max_tokens=True),
                         dict(max_tokens=1025), dict(temperature=float("nan")),
                         dict(tools=[tool, tool]), dict(chat_template="invalid"),
                         dict(messages=[]), dict(tool_choice="unknown")):
            with self.assertRaises(ValueError):
                validate("tools", dict(body, **override))
        params["properties"]["count"] = {"$ref": "https://example.invalid"}
        with self.assertRaises(ValueError):
            validate("tools", body)

    def test_tool_history_links_ids_and_checks_arguments(self):
        schema = {"name": "lookup", "parameters": {"type": "object", "required": ["city"],
                  "properties": {"city": {"type": "string"}}}}
        call = {"name": "lookup", "arguments": '{"city":"Paris"}'}
        reply = {"role": "tool", "tool_call_id": "q1", "content": "23"}
        body = {"model": "oin-tools", "tools": [{"type": "function", "function": schema}],
                "messages": [{"role": "user", "content": "weather"},
                             {"role": "assistant", "tool_calls": [
                                 {"id": "q1", "function": call, "type": "function"}]}, reply]}
        validate("tools", body)
        for args in ('{"city":3}', '{}', '{"city":"Paris","unknown":0}'):
            call["arguments"] = args
            with self.assertRaises(ValueError):
                validate("tools", body)
        call["arguments"] = '{"city":"Paris"}'
        reply["tool_call_id"] = "q2"
        with self.assertRaises(ValueError):
            validate("tools", body)
        body["messages"].pop()
        with self.assertRaises(ValueError):
            validate("tools", body)
