"""Observe an isolated loopback pilot. No system sleep or network configuration changes."""
from pathlib import Path
import os
import secrets
import signal
import subprocess
import tempfile
import threading
import time

from check_api import CHAT, child, command, json_request, pass_case, payload, require
from consumer import Node


def scan(root, needles):
    for path in root.rglob("*"):
        if path.is_file() and not path.is_symlink() and path.suffix != ".gguf":
            data = path.read_bytes()
            require(not any(part in data for part in needles), "private marker in sandbox")


def collect(processes, stopped, samples):
    while not stopped.is_set():
        result = subprocess.run(["lsof", "-nP", "-a", "-p", processes, "-i", "-Fn"],
                                capture_output=True, text=True, check=False)
        samples.extend(line[1:] for line in result.stdout.splitlines() if line.startswith("n"))
        stopped.wait(.12)


def check(driver, root):
    opened = command(driver, "start")
    node = Node(opened["endpoint"], opened["token"])
    model = json_request(node, "/v1/models")["data"][0]["id"]
    helper = int(subprocess.check_output(["pgrep", "-P", str(driver.pid)]))
    stopped, samples = threading.Event(), []
    worker = threading.Thread(target=collect, args=(f"{driver.pid},{helper}", stopped, samples))
    worker.start()
    try:
        marker = secrets.token_hex(16)
        messages = [{"role": "user", "content": "Describe the water cycle. Reference " + marker}]
        response = json_request(node, CHAT, payload(model, max_tokens=40, messages=messages))
        answer = response["choices"][0]["message"]["content"]
        require(len(answer.strip()) > 10, "insufficient output")
        require(command(driver, "isolated")["ok"], "remote data reached local events")
        needles = [s.encode() for s in (marker, opened["token"], answer)]
        scan(root, needles)
        # Exercise resumption of this child only. This cannot simulate OS power events.
        os.kill(helper, signal.SIGSTOP)
        try:
            time.sleep(.4)
        finally:
            os.kill(helper, signal.SIGCONT)
        json_request(node, CHAT, payload(model))
        require(command(driver, "stop")["ok"], "stop failed")
        require(command(driver, "local")["ok"], "local recovery failed")
        pass_case("helper pause and resume, remote and local reuse")
    finally:
        stopped.set()
        worker.join()
    driver.stdin.write("quit\n")
    driver.stdin.flush()
    require(driver.wait(timeout=15) == 0, "driver failed")
    scan(root, needles)
    stderr = driver.stderr.read().encode()
    require(not any(part in stderr for part in needles), "private marker in stderr")
    require(samples and all(all(peer.startswith("127.0.0.1:") for peer in s.split("->"))
                            for s in samples), "missing or non-loopback socket samples")
    pass_case("only loopback sockets observed, no canaries in isolated files or stderr")


if __name__ == "__main__":
    pilot = Path("native/target/debug/examples/pilot").resolve()
    with tempfile.TemporaryDirectory() as scratch:
        env = dict(os.environ, HOME=scratch, TMPDIR=scratch, XDG_CACHE_HOME=scratch)
        with child([str(pilot)], cwd=scratch, env=env, stderr=subprocess.PIPE) as proc:
            check(proc, Path(scratch))
