"""Drive the authenticated native Rune binary on Xvfb for Phase 4 acceptance gate."""

import argparse
from collections import defaultdict
import csv
from datetime import date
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

from fixture import API, snapshot


class Window:
    def __init__(self, binary, output):
        self.output = output
        self.xdotool = os.getenv("XDOTOOL", "xdotool")
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-p4-profile-")
        env = dict(os.environ, XDG_CONFIG_HOME=self.profile.name)
        env.pop("WAYLAND_DISPLAY", None)
        self.log = (output / "rune-window.log").open("w")
        self.process = subprocess.Popen([binary], env=env, stdout=self.log, stderr=self.log)
        self.id = self.x("search", "--sync", "--onlyvisible", "--pid", self.process.pid).splitlines()[0]
        self.x("windowfocus", self.id)
        self.capture("rune-login")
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
        subprocess.run(["import", "-window", self.id, picture], check=True, timeout=15)
        return picture

    def lines(self):
        text = subprocess.check_output(
            ["tesseract", self.capture("last-frame"), "stdout", "--psm", "11", "tsv"],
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

    def assert_absent(self, pattern):
        lines = self.lines()
        matches = [(t, x, y) for t, x, y, _ in lines if re.search(pattern, t, re.I)]
        assert not matches, (pattern, matches)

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

    def relogin(self, base, username, password):
        ux, uy = self.find(r"^Username$")
        self.click(ux + 30, uy + 40)
        self.key("ctrl+a", "BackSpace")
        self.type(username)
        px, py = self.find(r"^Password$")
        self.click(px + 30, py + 40)
        self.key("ctrl+a", "BackSpace")
        self.type(password)
        self.click(px + 120, py + 115)  # Sign in button

    def close(self):
        self.process.terminate()
        self.process.wait(timeout=10)
        self.log.close()
        self.profile.cleanup()


def poll(read, predicate):
    end = time.monotonic() + 20
    while True:
        value = read()
        if predicate(value):
            return value
        assert time.monotonic() < end, value
        time.sleep(0.15)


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
            if (
                self.path.startswith("/api/v1/spending/review")
                or (self.command in ("POST", "PUT", "DELETE") and self.path.startswith("/api/v1/transactions"))
            ):
                trace.append(
                    {
                        "method": self.command,
                        "path": self.path,
                        "requestBody": json.loads(body.decode()) if body else None,
                        "status": response.status,
                        "responseBody": json.loads(payload.decode()) if payload else None,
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
    parser.add_argument("binary", type=Path)
    parser.add_argument("connection", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    ctx = json.loads(args.connection.read_text())
    assert re.fullmatch(r"http://127\.0\.0\.1:\d+", ctx["base"])
    args.output.mkdir(parents=True, exist_ok=True)
    w = Window(args.binary.resolve(strict=True), args.output)
    results = []
    http_trace = []
    proxy = None
    prev = date.today().year - 1
    try:
        api = API(ctx["base"])
        api.sign_in(ctx["username"], ctx["password"])
        ids = ctx["ids"]

        def find_tx(tx_id):
            return next(t for t in api.call("GET", "/transactions") if t["id"] == tx_id)

        def record(action, before):
            results.append({"action": action, "before": before, "after": snapshot(api)})
            (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
            time.sleep(0.3)

        proxy = http_spy_proxy(ctx["base"], http_trace)
        proxy_url = f"http://127.0.0.1:{proxy.server_port}"
        w.login(proxy_url, ctx["username"], ctx["password"])
        w.find(r"Phase.{1,2} payday")
        w.x("windowsize", w.id, 1280, 900)
        w.x("mousemove", "--window", w.id, 500, 300)

        # 1. History 26+ paydays overflow & labels
        w.press(r"\bHistory$")
        fx, fy = w.find(r"Free rate")
        w.click(fx + 140, fy - 42)  # Insights tab
        w.find(r"Payday trend|Monthly totals|Unallocated")
        w.capture("rune-history-1280")
        w.x("windowsize", w.id, 900, 720)
        time.sleep(0.4)
        w.find(r"Payday trend|Monthly totals")
        w.capture("rune-history-900")
        w.x("windowsize", w.id, 1280, 900)
        time.sleep(0.4)

        # 2. Spending -> Review mode
        before = snapshot(api)
        w.press(r"\bSpending$")
        w.find(r"^Entries$")
        w.press(r"\bReview$", top=True)
        w.find(r"Recorded expen|Spending review")
        w.find(r"Budget spending")
        w.capture("rune-spending-review-1280")

        # Mixed currency switcher (PHP -> USD -> PHP)
        fx, fy = w.find(r"^From$")
        w.click(fx + 215, fy + 45)  # USD pill
        w.find(r"Cloud Hosting|\$50\.00")
        w.capture("rune-spending-review-usd")
        w.click(fx + 165, fy + 45)  # PHP pill
        w.find(r"Electricity")

        # Category filter -> Electricity (3+ measured months + gap + multi-month notice)
        w.press(r"^Electricity$")
        w.x("windowsize", w.id, 1280, 1150)
        time.sleep(0.35)
        w.find(r"Recorded usage by month")
        w.capture("rune-spending-review-electricity")

        # Date filter -> 2026-06-01..2026-06-30 to bring Old Utility into view & test date filter
        fx, fy = w.find(r"^From$")
        w.click(fx + 25, fy)
        w.type(f"{prev}-06-01")
        tx, ty = w.find(r"^To$")
        w.click(tx + 25, ty)
        w.type(f"{prev}-06-30")
        w.click(tx + 260, ty)  # Apply button
        w.find(r"Old U")

        # 3. Edit historical-budget expense from Review & verify untouched fields preserved
        hist_before = find_tx(ids["histTx"])
        assert hist_before["note"] == "Keep untouched memo"
        assert hist_before["destinationId"] == ids["destWallet"]
        assert hist_before["toDestinationId"] == ids["destSavings"]
        assert hist_before["budgetId"] == ids["priorBudget"]

        w.press(r"Old U")
        w.find(r"Cancel")
        ax, ay = w.find(r"180\.00", top=True)
        w.click(ax + 20, ay)
        w.key("ctrl+a", "BackSpace")
        w.type("195.00")
        ex, _ = w.find(r"^Edit$")
        _, ey = w.find(r"Payment method|Cancel|Hide details|This budget", top=True)
        w.click(ex + 60, ey - 48)

        hist_after = poll(lambda: find_tx(ids["histTx"]), lambda t: t["amount"] == 19500)
        assert hist_after["note"] == "Keep untouched memo", hist_after
        assert hist_after["destinationId"] == ids["destWallet"], hist_after
        assert hist_after["toDestinationId"] == ids["destSavings"], hist_after
        assert hist_after["currency"] == "PHP", hist_after
        assert hist_after["budgetId"] == ids["priorBudget"], hist_after
        assert hist_after["occurredOn"] == f"{prev}-06-15", hist_after
        assert hist_after.get("routeItemId") is None, hist_after
        assert hist_after["revision"] == hist_before["revision"] + 1, hist_after
        assert hist_after["quantity"] == "95.5", hist_after
        assert hist_after["unit"] == "kWh", hist_after
        assert hist_after["billingPeriodStart"] == f"{prev}-06-01", hist_after
        assert hist_after["billingPeriodEnd"] == f"{prev}-06-30", hist_after
        record("Edit Review expense preserves untouched fields", before)

        # Responsive Review at 900x720
        w.x("windowsize", w.id, 900, 720)
        time.sleep(0.4)
        w.find(r"Recorded expen|Spending review")
        w.capture("rune-spending-review-900")
        w.x("windowsize", w.id, 1280, 900)
        time.sleep(0.4)

        # 4. Two-user session isolation on Rune (logout phase4a -> login phase4b)
        w.press(r"Logout")
        w.relogin(proxy_url, ctx["usernameB"], ctx["passwordB"])
        w.find(r"Spending")
        w.press(r"\bSpending$")
        w.find(r"UserB Secret")
        w.assert_absent(r"Meralco|Old Utility")
        ex, _ = w.find(r"^Edit$")
        _, sy = w.find(r"^Spending$", top=True)
        w.click(ex + 50, sy)  # Review tab
        w.find(r"UserB Secret")
        w.assert_absent(r"Meralco|Old Utility")
        w.capture("rune-userb-isolation")

        (args.output / "http-trace.json").write_text(json.dumps(http_trace, indent=2) + "\n")
    finally:
        (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
        (args.output / "http-trace.json").write_text(json.dumps(http_trace, indent=2) + "\n")
        w.close()
        if proxy:
            proxy.shutdown()
            proxy.server_close()


if __name__ == "__main__":
    main()
