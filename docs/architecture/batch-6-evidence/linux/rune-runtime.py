"""Drive the authenticated native Rune binary on Xvfb for Batch 6 final Linux acceptance."""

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
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-b6-profile-")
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
                or self.path.startswith("/api/v1/history/summary")
                or (self.command in ("POST", "PUT", "DELETE") and (
                    self.path.startswith("/api/v1/transactions")
                    or self.path.startswith("/api/v1/paydays")
                    or self.path.startswith("/api/v1/items")
                    or self.path.startswith("/api/v1/settings")
                ))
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
    try:
        api = API(ctx["base"])
        api.sign_in(ctx["username"], ctx["password"])
        ids = ctx["ids"]
        pid = ids["payday"]
        legacy_pid = ids["legacyPayday"]
        endpt = f"/paydays/{pid}"

        def detail(p=pid):
            return api.call("GET", f"/paydays/{p}")

        def find_item(item_id):
            return next(i for i in detail()["items"] if i["id"] == item_id)

        def find_tx(tx_id):
            return next(t for t in api.call("GET", "/transactions") if t["id"] == tx_id)

        def item_row(name):
            w.find(rf"^{re.escape(name)}$", left=True)
            rows = [(x, y, h) for text, x, y, h in w.lines() if re.fullmatch(name, text) and x < 800]
            assert len(rows) == 1, (name, rows)
            return rows[0]

        def toggle_item(name):
            x, y, _ = item_row(name)
            w.click(1040 if x > 430 else 957, y + 9)

        def record(action, before):
            results.append(
                {
                    "action": action,
                    "before": before,
                    "after": snapshot(api),
                }
            )
            (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
            time.sleep(0.3)

        proxy = http_spy_proxy(ctx["base"], http_trace)
        proxy_url = f"http://127.0.0.1:{proxy.server_port}"

        # 1. Login & navigation
        w.login(proxy_url, ctx["username"], ctx["password"])
        w.find(r"Batch6 payday|Legacy Unconfirmed")
        w.x("windowsize", w.id, 1280, 900)
        w.x("mousemove", "--window", w.id, 500, 300)

        # 2. Legacy unknown currency handling on Legacy Unconfirmed payday
        before = snapshot(api)
        w.press(r"Legacy Unconfirmed")
        w.find(r"Confirm currency for this legacy payday")
        w.capture("rune-legacy-payday-unconfirmed")
        cx, cy = w.find(r"Currency was not saved")
        w.click(cx + 30, cy + 36)  # Choose currency -> Change (1/19) + Confirm PHP + Cancel
        time.sleep(0.3)
        w.capture("rune-legacy-payday-selected")
        # Cancel first without mutating
        w.click(cx + 250, cy + 36)  # Cancel
        time.sleep(0.3)
        assert detail(legacy_pid)["payday"]["currency"] is None
        # Now choose and confirm PHP
        w.click(cx + 30, cy + 36)  # Choose currency
        time.sleep(0.3)
        w.click(cx + 155, cy + 36)  # Confirm PHP
        poll(lambda: detail(legacy_pid)["payday"]["currency"], lambda c: c == "PHP")
        w.assert_absent(r"Confirm currency for this legacy payday")
        w.capture("rune-legacy-payday-confirmed")
        record("Legacy payday currency confirmation (cancel then PHP)", before)

        # 3. Payday one-tap checking, finishing and reopening
        w.press(r"Batch.{1,2} payday")
        w.find(r"^Water bill$", left=True)
        before = snapshot(api)
        tx_count_before = len(before["transactions"])
        toggle_item("Water bill")
        poll(lambda: find_item(ids["waterBillItem"]), lambda v: v["isDone"])
        assert len(api.call("GET", "/transactions")) == tx_count_before
        assert find_item(ids["waterBillItem"]).get("linkedTransactionId") is None
        record("Payday one-tap check-off (Water bill)", before)

        # Finish -> Reopen -> Finish without duplicating linked transactions
        before_finish = snapshot(api)
        w.click(1012, 37)  # Finish button in top toolbar
        w.find(r"inish this payda", right=True)
        w.press(r"Confirm and", right=True)
        poll(lambda: detail()["payday"]["isClosed"], lambda c: c is True)
        w.capture("rune-payday-finished")
        assert len(api.call("GET", "/transactions")) == tx_count_before
        assert find_item(ids["coffeeBillItem"])["linkedTransactionId"] == ids["coffeeTx"]
        record("Payday finish", before_finish)

        before_reopen = snapshot(api)
        w.press(r"\bHistory$")
        w.press(r"Batch.{1,2} payday")
        kx, ky = w.find(r"^Unallocated$", right=True)
        w.click(kx + 60, ky + 75)
        poll(lambda: detail()["payday"]["isClosed"], lambda c: c is False)
        assert len(api.call("GET", "/transactions")) == tx_count_before
        assert find_item(ids["coffeeBillItem"])["linkedTransactionId"] == ids["coffeeTx"]
        record("Payday reopen", before_reopen)

        # 4. Linked expense preservation and editing (from Spending Entries)
        before_edit = snapshot(api)
        w.press(r"\bSpending$")
        w.find(r"^Entries$")
        coffee_before = find_tx(ids["coffeeTx"])
        w.press(r"Coffee bill")
        ax, ay = w.find(r"120\.00", top=True)
        w.click(ax + 20, ay)
        w.key("ctrl+a", "BackSpace")
        w.type("135.00")
        w.key("Return")
        coffee_after = poll(lambda: find_tx(ids["coffeeTx"]), lambda t: t["amount"] == 13500)
        assert coffee_after["note"] == coffee_before["note"], coffee_after
        assert coffee_after["destinationId"] == ids["destWallet"], coffee_after
        assert coffee_after["paymentMethod"] == "Visa", coffee_after
        assert coffee_after["routeItemId"] == ids["coffeeBillItem"], coffee_after
        assert coffee_after["currency"] == "PHP", coffee_after
        assert find_item(ids["coffeeBillItem"])["actualPaidAmount"] == 13500
        w.capture("rune-linked-expense-edited")
        record("Linked expense edit preserves note, destination, paymentMethod, routeItemId", before_edit)

        # 5. Spending Review, category filtering, refunds, measurements & case-insensitive grouping
        cx, cy = w.find(r"Categories|Cotagories|Catagories", top=True)
        w.click(cx + 80, cy)  # Review tab
        w.find(r"Recorded expen|Spending review")
        w.find(r"Budget spending")
        w.capture("rune-spending-review-php")

        # Verify case-insensitive category grouping in Review API & UI (both categories & availableCategories)
        review_php = api.call("GET", "/spending/review?currency=PHP")
        avail_elec = [c for c in review_php["availableCategories"] if c.lower() == "electricity"]
        assert len(avail_elec) == 1, avail_elec
        elec_cats = [c for c in review_php["categories"] if c["category"].lower() == "electricity"]
        assert len(elec_cats) == 1, elec_cats
        assert elec_cats[0]["recordCount"] == 3, elec_cats[0]
        assert elec_cats[0]["netRecorded"] == 47500, elec_cats[0]

        # Click Electricity category filter -> shows all 3 entries (Electricity, electricity, ELECTRICITY)
        w.press(r"^Electricity$")
        w.x("windowsize", w.id, 1280, 1150)
        time.sleep(0.35)
        w.find(r"Meralco Dec")
        w.find(r"Meralco Jan")
        w.find(r"Meralco Service Fee")
        w.capture("rune-spending-review-electricity-grouped")
        w.x("windowsize", w.id, 1280, 900)
        time.sleep(0.35)

        # Switch to USD in Spending Review -> isolated Cloud Hosting ($50.00)
        fx, fy = w.find(r"^From$")
        w.click(fx + 215, fy + 45)  # USD pill
        w.click(fx + 5, fy - 42)  # All category chip
        w.find(r"Cloud Hosting|\$50\.00")
        w.capture("rune-spending-review-usd")

        # 6. History financial accuracy and chart overflow (26+ paydays) + window resizing
        w.press(r"\bHistory$")
        w.find(r"Free rate")
        w.capture("rune-history-overview-1280")
        fx, fy = w.find(r"Free rate")
        w.click(fx + 140, fy - 42)  # Insights tab
        w.find(r"Payday trend|Monthly totals|Unallocated")
        w.capture("rune-history-insights-1280")

        # Resize window to 900x720 and back
        w.x("windowsize", w.id, 900, 720)
        time.sleep(0.45)
        w.find(r"Payday trend|Monthly totals")
        w.capture("rune-history-insights-900")
        w.x("windowsize", w.id, 1280, 900)
        time.sleep(0.45)

        # 7. Settings -> Currency isolation (switch global currency to USD, verify Destinations & 2026 History)
        before_curr = snapshot(api)
        w.press(r"\bSettings$")
        tx, ty = w.find(r"^Theme$")
        w.capture("rune-settings-dark")
        w.click(tx + 477, ty + 10)  # Sun icon (Light theme)
        w.find(r"Light|ght")
        w.capture("rune-settings-light")
        w.click(tx + 511, ty + 10)  # Moon icon (Dark theme)
        w.find(r"^Dark$")

        # Verify Destinations opening balance separation
        w.press(r"^Destinations$")
        w.find(r"Legacy Bank")
        w.find(r"unconfirmed")
        w.capture("rune-settings-destinations")

        # Switch settings currency to USD via API (testing currency isolation on 2026 PHP History)
        api.call("PATCH", "/settings", {"currency": "USD"})
        hist_2026 = api.call("GET", f"/history/summary?year={date.today().year - 1}")
        assert hist_2026["availableCurrencies"] == ["PHP"], hist_2026
        assert hist_2026["receivedTotal"] is not None, hist_2026
        w.press(r"\bHistory$")
        w.find(r"Free rate")
        w.capture("rune-history-under-usd-settings")
        record("Currency isolation after settings switch to USD", before_curr)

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
