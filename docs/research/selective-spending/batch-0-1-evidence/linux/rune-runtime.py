"""Drive the authenticated native Rune binary on Xvfb for Batch 0 & 1 acceptance."""

import argparse
from collections import defaultdict
import csv
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import threading
import time


class Window:
    def __init__(self, binary, output, log_name="rune-window.log"):
        self.output = output
        self.xdotool = os.getenv("XDOTOOL", "xdotool")
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-b01-profile-")
        env = dict(os.environ, XDG_CONFIG_HOME=self.profile.name)
        env.pop("WAYLAND_DISPLAY", None)
        self.log = (output / log_name).open("w")
        self.process = subprocess.Popen([str(binary)], env=env, stdout=self.log, stderr=self.log)
        self.id = self.x("search", "--sync", "--onlyvisible", "--pid", self.process.pid).splitlines()[0]
        self.x("windowfocus", self.id)
        self._last_words = []

    def x(self, *args):
        return subprocess.check_output([self.xdotool, *map(str, args)], text=True, timeout=30)

    def click(self, x, y):
        self.x("mousemove", "--window", self.id, x, y, "click", 1)
        time.sleep(0.35)

    def type(self, value):
        self.x("type", "--clearmodifiers", "--delay", 55, value)

    def key(self, *keys):
        self.x("key", *keys)
        time.sleep(0.15)

    def capture(self, name):
        picture = self.output / f"{name}.png"
        subprocess.run(["import", "-window", self.id, str(picture)], check=True, timeout=15)
        return picture

    def lines(self):
        text = subprocess.check_output(
            ["tesseract", str(self.capture("last-frame")), "stdout", "--psm", "11", "tsv"],
            env=dict(os.environ, OMP_THREAD_LIMIT="1"),
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=15,
        )
        lines = defaultdict(list)
        all_words = []
        for word in csv.DictReader(text.splitlines(), delimiter="\t"):
            if word["level"] == "5" and word["text"].strip():
                lines[tuple(word[k] for k in ("block_num", "par_num", "line_num"))].append(word)
                all_words.append(
                    (
                        word["text"],
                        int(word["left"]),
                        int(word["top"]),
                        int(word["height"]),
                    )
                )
        self._last_words = all_words
        return [
            (
                " ".join(w["text"] for w in words),
                int(words[0]["left"]),
                int(words[0]["top"]),
                int(words[0]["height"]),
            )
            for words in lines.values()
        ]

    def find(self, pattern, *, right=False, left=False, top=False, split_x=800, timeout=25):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            lines = self.lines()
            matches = [
                (x + 7, y + h // 2, y)
                for text, x, y, h in self._last_words
                if (not right or x >= split_x) and (not left or x < split_x) and re.search(pattern, text, re.I)
            ]
            if not matches:
                matches = [
                    (x + 7, y + h // 2, y)
                    for text, x, y, h in lines
                    if (not right or x >= split_x) and (not left or x < split_x) and re.search(pattern, text, re.I)
                ]
            if matches:
                if top:
                    matches.sort(key=lambda m: m[2])
                return matches[0][0], matches[0][1]
            time.sleep(0.15)
        raise AssertionError((pattern, lines))

    def press(self, pattern, **kwargs):
        self.click(*self.find(pattern, **kwargs))

    def login(self, base, username, password):
        self.click(869, 586)
        self.find("Server address")
        self.click(608, 618)
        self.type(base)
        self.click(608, 291)
        self.type(username)
        self.click(608, 396)
        self.type(password)
        self.click(735, 481)

    def close(self):
        self.process.terminate()
        self.process.wait(timeout=10)
        self.log.close()
        self.profile.cleanup()


def http_spy_proxy(base, trace):
    class Proxy(BaseHTTPRequestHandler):
        def forward(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            upstream = HTTPConnection("127.0.0.1", int(base.rsplit(":", 1)[1]), timeout=10)
            upstream.request(
                self.command,
                self.path,
                body,
                {name: self.headers[name] for name in ("Authorization", "Content-Type") if name in self.headers},
            )
            response = upstream.getresponse()
            payload = response.read()
            if "/api/v1/spending" in self.path or "/api/v1/transactions" in self.path:
                trace.append(
                    {
                        "method": self.command,
                        "path": self.path,
                        "status": response.status,
                    }
                )
            self.send_response(response.status)
            self.send_header("Content-Type", response.getheader("Content-Type", "application/json"))
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            upstream.close()

        do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = forward

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=["phase1", "phase2"])
    parser.add_argument("binary", type=Path)
    parser.add_argument("base")
    parser.add_argument("username")
    parser.add_argument("password")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)

    http_trace = []
    proxy = http_spy_proxy(args.base, http_trace)
    proxy_base = f"http://127.0.0.1:{proxy.server_address[1]}"
    w = Window(args.binary.resolve(strict=True), args.output, log_name=f"rune-window-{args.phase}.log")
    results = []

    try:
        w.login(proxy_base, args.username, args.password)
        w.find("Spending", left=True)
        w.press("Spending", left=True)

        if args.phase == "phase1":
            w.find("Unavailable")
            rx, ry = w.find("Recorded separately")
            w.capture("rune-legacy-before-confirm")
            results.append({"check": "rune-legacy-before-confirm", "ok": True})

            w.click(rx + 125, ry + 32)  # "Confirm currency" pill button
            w.find("spent of")
            w.find("excluded from this budget total")
            w.capture("rune-confirmed-budget")
            results.append({"check": "rune-confirm-currency", "ok": True})
        else:
            # Phase 2: after backend + Rune restart, verify confirmed budget + mixed entries + mismatch warning
            w.find("spent of")
            w.find("excluded from this budget total")
            w.find("Legacy Groceries")
            w.find("Legacy Cloud")
            w.capture("rune-persisted-mixed-entries")
            results.append({"check": "rune-persisted-after-restart", "ok": True})

            w.press("Recap")
            w.find("Spending recap")
            w.capture("rune-recap-panel")
            results.append({"check": "rune-recap-panel", "ok": True})

        (args.output / f"rune-{args.phase}-results.json").write_text(
            json.dumps({"results": results, "httpTrace": http_trace}, indent=2)
        )
    finally:
        w.close()
        proxy.shutdown()


if __name__ == "__main__":
    main()
