"""Drive the authenticated native release window on an isolated X11 display."""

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
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-profile-")
        env = dict(os.environ, XDG_CONFIG_HOME=self.profile.name)
        env.pop("WAYLAND_DISPLAY", None)
        self.log = (output / "rune-window.log").open("w")
        self.process = subprocess.Popen([binary], env=env, stdout=self.log, stderr=self.log)
        self.id = self.x("search", "--sync", "--onlyvisible", "--pid", self.process.pid).splitlines()[0]
        self.x("windowfocus", self.id)
        self.capture("rune-login")

    def x(self, *args):
        return subprocess.check_output([self.xdotool, *map(str, args)], text=True, timeout=30)

    def click(self, x, y):
        self.x("mousemove", "--window", self.id, x, y, "click", 1)
        time.sleep(0.35)

    def type(self, value):
        self.x("type", "--clearmodifiers", "--delay", 65, value)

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
        for word in csv.DictReader(text.splitlines(), delimiter="\t"):
            if word["level"] == "5" and word["text"].strip():
                lines[tuple(word[k] for k in ("block_num", "par_num", "line_num"))].append(word)
        return [
            (
                " ".join(w["text"] for w in words),
                int(words[0]["left"]),
                int(words[0]["top"]),
                int(words[0]["height"]),
            )
            for words in lines.values()
        ]

    def find(self, pattern, *, right=False):
        end = time.monotonic() + 25
        while time.monotonic() < end:
            lines = self.lines()
            for text, x, y, h in lines:
                if (not right or x >= 800) and re.search(pattern, text, re.I):
                    return x + 7, y + h // 2
            time.sleep(0.15)
        raise AssertionError((pattern, lines))

    def press(self, pattern, **kwargs):
        self.click(*self.find(pattern, **kwargs))

    def login(self, ctx, username, password):
        self.click(869, 586)
        self.find("Server address")
        self.click(608, 618)
        self.type(ctx["base"])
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
    end = time.monotonic() + 15
    while True:
        value = read()
        if predicate(value):
            return value
        assert time.monotonic() < end, value


def delay_year(base, old_year, trace):
    watched = "/api/v1/history/summary?year="

    class Proxy(BaseHTTPRequestHandler):
        def forward(self):
            year = int(self.path.removeprefix(watched)) if self.path.startswith(watched) else None
            if year:
                trace.append({"year": year, "event": "request"})
            if year == old_year:
                time.sleep(3)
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
            self.send_response(response.status)
            self.send_header("Content-Type", response.getheader("Content-Type", "application/json"))
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            upstream.close()
            if year:
                trace.append({"year": year, "event": "response"})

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
    trace = []
    prev, current = date.today().year - 1, date.today().year
    proxy = None
    try:
        api = API(ctx["base"])
        api.sign_in(ctx["username"], ctx["password"])
        pid = ctx["ids"]["lifecycle"]
        endpt = f"/paydays/{pid}"
        initial = snapshot(api)
        proxy = delay_year(ctx["base"], prev, trace)
        w.login(dict(ctx, base=f"http://127.0.0.1:{proxy.server_port}"), ctx["username"], ctx["password"])
        w.find("Awaiting amount")
        w.x("windowsize", w.id, 1280, 900)
        w.x("mousemove", "--window", w.id, 500, 300)
        w.find("Awaiting amount")
        w.capture("rune-unknown-planned")
        after = snapshot(api)
        assert len(after["paydays"]) >= len(initial["paydays"])
        results.append({"action": "Scheduled creation on live sign-in", "before": initial, "after": after})
        w.press(r"^Fixture lifecycle$")
        assert not api.call("GET", endpt)["payday"]["isClosed"]

        def detail():
            return api.call("GET", endpt)

        def record(action, before):
            results.append({"action": action, "before": before, "after": snapshot(api), "payday": detail()})
            (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
            time.sleep(0.5)

        def finish():
            w.click(1241, 37)
            w.find(r"Finish this payda", right=True)
            rx, ry = w.find(r"routed,", right=True)
            w.click(rx + 40, ry + 48)
            poll(detail, lambda v: v["payday"]["isClosed"])

        def find_item(item_id):
            return next(i for i in detail()["items"] if i["id"] == item_id)

        def item_row(name):
            w.find(rf"^{name}$")
            rows = [(x, y, h) for text, x, y, h in w.lines() if re.fullmatch(name, text) and x < 800]
            assert len(rows) == 1, rows
            return rows[0]

        def toggle_item(name):
            x, y, _ = item_row(name)
            w.click(1040 if x > 430 else 957, y + 9)

        def ui_record_payment(name):
            x, y, h = item_row(name)
            w.click(x + 7, y + h // 2)
            w.find(r"Actual amount", right=True)
            sx, sy = w.find(r"^Skip", right=True)
            w.click(sx, sy - 75)

        def ui_add_item(name, amount):
            if not any(re.search(r"Bill or savings name", t, re.I) for t, _, _, _ in w.lines()):
                w.click(1184, 37)
                w.find(r"Bill or savings name")
            w.press(r"Bill or savings name")
            w.type(name)
            w.press(r"^Amount")
            w.type(amount)
            w.x("key", "Return")
            new = poll(detail, lambda v: any(i["name"] == name for i in v["items"]))
            return next(i for i in new["items"] if i["name"] == name)

        # 1. One-tap routing with Spending enabled
        before = snapshot(api)
        toggle_item("Fixture ordinary")
        poll(lambda: find_item(ctx["ids"]["ordinaryItem"]), lambda v: v["isDone"])
        record("One-tap check (Spending on)", before)
        assert len(results[-1]["after"]["transactions"]) == len(before["transactions"])

        # 2. Optional payment recording via Rune UI + Cancel / Keep / Recheck / Remove
        before = snapshot(api)
        pay_item = ui_add_item("Fixture native pay", "43")
        ui_record_payment("Fixture native pay")
        poll(lambda: find_item(pay_item["id"]), lambda v: v["isDone"] and v.get("linkedTransactionId"))
        record("Optional payment via Rune UI", before)

        before = snapshot(api)
        toggle_item("Fixture native pay")
        lx, ly = w.find(r"Linked expense:", right=True)
        w.capture("rune-linked-expense")
        w.click(lx + 40, ly + 175)
        assert find_item(pay_item["id"])["isDone"]
        record("Cancel linked-expense undo", before)

        toggle_item("Fixture native pay")
        lx, ly = w.find(r"Linked expense:", right=True)
        w.click(lx + 40, ly + 74)
        poll(lambda: find_item(pay_item["id"]), lambda v: not v["isDone"] and v["hasKeptExpense"])
        record("Keep linked expense", results[-1]["after"])

        toggle_item("Fixture native pay")
        poll(lambda: find_item(pay_item["id"]), lambda v: v["isDone"])
        record("Recheck without duplicate", results[-1]["after"])
        assert len(results[-1]["after"]["transactions"]) == len(results[-1]["before"]["transactions"])

        rem_item = ui_add_item("Fixture native remove", "75")
        ui_record_payment("Fixture native remove")
        poll(lambda: find_item(rem_item["id"]), lambda v: v["isDone"] and v.get("linkedTransactionId"))
        before = snapshot(api)
        expense_id = find_item(rem_item["id"])["linkedTransactionId"]
        toggle_item("Fixture native remove")
        lx, ly = w.find(r"Linked expense:", right=True)
        w.click(lx + 40, ly + 129)
        poll(lambda: find_item(rem_item["id"]), lambda v: not v["isDone"])
        record("Remove linked expense", before)
        assert expense_id not in {e["id"] for e in results[-1]["after"]["transactions"]}

        toggle_item("Fixture native remove")
        poll(lambda: find_item(rem_item["id"]), lambda v: v["isDone"])
        record("Check only after linked expense removal", results[-1]["after"])

        # 3. Installment advancement and reversal
        before = snapshot(api)
        toggle_item("Fixture installment")
        poll(
            lambda: api.call("GET", "/defaults"),
            lambda ds: next(d for d in ds if d["id"] == ctx["ids"]["installmentTemplate"])["installmentsCompleted"] == 1,
        )
        record("Installment advance", before)
        toggle_item("Fixture installment")
        poll(
            lambda: api.call("GET", "/defaults"),
            lambda ds: next(d for d in ds if d["id"] == ctx["ids"]["installmentTemplate"])["installmentsCompleted"] == 0,
        )
        record("Installment reverse", results[-1]["after"])
        toggle_item("Fixture installment")
        poll(
            lambda: api.call("GET", "/defaults"),
            lambda ds: next(d for d in ds if d["id"] == ctx["ids"]["installmentTemplate"])["installmentsCompleted"] == 1,
        )

        # 4. Finish -> Reopen -> Add forgotten item -> Check -> Finish again
        before = snapshot(api)
        finish()
        record("Finish", before)
        w.press(r"\bHistory$")
        w.press(r"^Fixture lifecycle$")
        kx, ky = w.find(r"^Kept free$", right=True)
        w.capture("rune-history-reopen")
        before = snapshot(api)
        w.click(kx + 60, ky + 75)
        poll(detail, lambda v: not v["payday"]["isClosed"])
        record("Reopen", before)
        assert results[-1]["after"]["history"]["receivedTotal"] == before["history"]["receivedTotal"]
        assert results[-1]["after"]["history"]["checkedAllocationTotal"] == before["history"]["checkedAllocationTotal"]
        before = snapshot(api)
        item = ui_add_item("Fixture forgotten", "25")
        record("Add forgotten item", before)
        toggle_item("Fixture forgotten")
        poll(detail, lambda v: any(i["id"] == item["id"] and i["isDone"] for i in v["items"]))
        record("Check forgotten item", results[-1]["after"])
        finish()
        record("Finish again", results[-1]["after"])

        # 5. History year switching + stale response + unknown/zero/negative
        w.press(r"\bHistory$")
        w.capture("rune-history-overview")
        w.find(r"Payday history")
        w.click(1026, 38)
        w.find(r"Monthly totals")
        older = w.find(rf"^{prev}$", right=True)
        newer = (older[0] - 60, older[1])
        w.click(*older)
        poll(lambda: list(trace), lambda events: {"year": prev, "event": "request"} in events)
        w.click(*newer)
        response = lambda year: {"year": year, "event": "response"}
        events = poll(lambda: list(trace), lambda events: all(response(y) in events for y in (prev, current)))
        assert events.index(response(current)) < events.index(response(prev)), events
        latest = api.call("GET", f"/history/summary?year={current}")
        w.find(re.escape(f"{latest['receivedTotal'] / 100:,.2f}"))
        w.capture("rune-history-current-year")
        w.click(*older)
        prior = api.call("GET", f"/history/summary?year={prev}")
        w.find(re.escape(f"{prior['receivedTotal'] / 100:,.2f}"))
        w.capture("rune-history-insights")
        results.append({"action": "Year switching", "prior": prior, "current": latest, "responseOrder": events})

        # 6. Native Spending entry, payment method, and tri-state budget participation
        w.press(r"\bSpending$")
        w.find(r"BUDGET LEFT")
        sp_before = snapshot(api)

        def add_spending(merchant, amount, mode_clicks, payment_method):
            w.press(r"Lunch or coffee")
            w.type(merchant)
            w.press(r"Payment method")
            w.type(payment_method)
            if mode_clicks > 0:
                bx, by = w.find(r"Auto budget", right=True)
                for _ in range(mode_clicks):
                    w.click(bx + 35, by)
            w.press(r"180\.00")
            w.type(amount)
            w.x("key", "Return")
            poll(
                lambda: api.call("GET", "/transactions"),
                lambda txs: any(t.get("merchant") == merchant for t in txs),
            )

        add_spending("Rune auto coffee", "120.00", 0, "Rune Visa")
        add_spending("Rune excluded snack", "50.00", 1, "Rune Cash")
        add_spending("Rune specific lunch", "80.00", 2, "Rune Debit")

        sp_after = snapshot(api)
        budget = next(b for b in sp_after["budgets"] if b["id"] == ctx["ids"]["budget"])
        assert budget["netSpent"] - sp_before["budgets"][0]["netSpent"] == 20000, budget
        excluded_tx = next(t for t in sp_after["transactions"] if t["merchant"] == "Rune excluded snack")
        assert excluded_tx["budgetId"] is None
        assert excluded_tx["paymentMethod"] == "Rune Cash"
        remaining = (budget["amount"] - budget["netSpent"]) / 100
        w.find(re.escape(f"{remaining:,.2f}"))
        w.find("Rune Visa")
        w.capture("rune-spending")
        results.append(
            {
                "action": "Spending entry + payment method + tri-state budget",
                "before": sp_before,
                "after": sp_after,
                "renderedRemaining": f"{remaining:.2f}",
            }
        )

        # 7. Spending off/on + one-tap check while disabled
        w.press(r"\bSettings$")
        w.find("Color palette")
        before = snapshot(api)
        w.click(1032, 339)
        poll(lambda: api.call("GET", "/settings"), lambda value: not value["spendingEnabled"])
        w.capture("rune-spending-disabled")
        record("Disable Spending", before)

        w.press(r"\bPayday$")
        w.press(r"^Fixture disabled$")
        toggle_item("Fixture disabled check")
        poll(
            lambda: next(i for i in api.call("GET", f"/paydays/{ctx['ids']['disabledPayday']}")["items"] if i["id"] == ctx["ids"]["disabledOrdinaryItem"]),
            lambda v: v["isDone"],
        )
        record("One-tap check (Spending off)", results[-1]["after"])

        w.press(r"\bSettings$")
        w.find("Color palette")
        w.click(1032, 339)
        poll(lambda: api.call("GET", "/settings"), lambda value: value["spendingEnabled"])
        record("Enable Spending", results[-1]["after"])

        # 8. Light & dark 42 palettes
        prefs = Path(w.profile.name) / "kinsena" / "appearance.json"

        def appearance():
            return json.loads(prefs.read_text()) if prefs.is_file() else {}

        w.click(560, 243)
        w.find(r"Page 1")
        catalog = Path(__file__).resolve().parents[6] / "desktop-rune/src/palettes.rs"
        ids = re.findall(r'^\s*id: "([^"]+)",', catalog.read_text(), re.M)
        assert len(ids) == 42
        for mode, button_x in (("dark", 1032), ("light", 998)):
            w.click(button_x, 175)
            poll(appearance, lambda value: value.get("theme") == mode)
            palettes = set()
            for page in range(6):
                for n in range(2 if page == 5 else 8):
                    w.click(560 + 310 * (n % 2), 536 + 48 * (n // 2))
                    expected = ids[page * 8 + n]
                    chosen = poll(appearance, lambda value: value.get("palette") == expected)
                    palettes.add(chosen["palette"])
                w.click(1045, 479)
            assert len(palettes) == 42
            w.capture(f"rune-palettes-{mode}")
            results.append({"action": "Palette sweep", "mode": mode, "palettes": sorted(palettes)})
    finally:
        (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
        w.close()
        if proxy:
            proxy.shutdown()
            proxy.server_close()


if __name__ == "__main__":
    main()
