"""Offline unit tests for portable launches and archive verification."""
from io import BytesIO
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import node
import runtime


class TestPortable(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.model = self.directory / "test.gguf"
        self.model.write_bytes(b"GGUF")

    def test_cpu_and_cuda_are_explicit(self):
        for device, target, layers in [("cpu", "none", "0"), ("cuda", "CUDA0", "all")]:
            session = node.Session(self.model, device=device)
            args = session.args
            self.assertEqual(args[args.index("--host") + 1], "127.0.0.1")
            self.assertEqual(args[args.index("--device") + 1], target)
            self.assertEqual(args[args.index("--gpu-layers") + 1], layers)
            self.assertNotIn(session.token, args)
            for flag in ["--no-webui", "--offline", "--no-agent", "--no-ui-mcp-proxy"]:
                self.assertIn(flag, args)
        self.assertNotEqual(node.Session(self.model).token, node.Session(self.model).token)

    def test_config_validation_and_environment(self):
        for invalid in [{"port": 0}, {"context": 16384}, {"device": "rpc"}, {"token": ""},
                        {"token": "a" * 40 + ",b"}, {"threads": 0}]:
            with self.assertRaises(ValueError):
                node.Session(self.model, **invalid)
        self.model.write_bytes(b"bad")
        with self.assertRaises(ValueError):
            node.Session(self.model)
        with patch.dict(node.os.environ, LLAMA_ARG_CONNECT="1", GITHUB_TOKEN="example"):
            env = node.child_environment(self.model, "key")
            self.assertEqual(env["LLAMA_API_KEY"], "key")
            self.assertNotIn("LLAMA_ARG_CONNECT", env)
            self.assertNotIn("GITHUB_TOKEN", env)

    def test_bad_download_never_replaces_model(self):
        response = BytesIO(b"wrong")
        response.geturl = lambda: "https://example.org/file"
        response.status = 200
        with patch.object(runtime, "urlopen", return_value=response):
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                runtime.fetch("https://example.org/file", "00" * 32, self.model)
        self.assertEqual(self.model.read_bytes(), b"GGUF")
        self.assertEqual(list(self.directory.iterdir()), [self.model])

    def test_offload_count_is_measured(self):
        session = node.Session(self.model, device="cuda")
        session._observe(BytesIO(b"offloaded 12/24 layers to GPU\n"))
        self.assertEqual(session.layers, 12)
        self.assertFalse(session.running())


if __name__ == "__main__":
    unittest.main()
