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
        text = subprocess.check_output(["tesseract", self.capture("last-frame"), "stdout", "--psm", "11", "tsv"],
                                       env=dict(os.environ, OMP_THREAD_LIMIT="1"),
                                       stderr=subprocess.DEVNULL, text=True, timeout=15)
        lines = defaultdict(list)
        for word in csv.DictReader(text.splitlines(), delimiter="\t"):
            if word["level"] == "5" and word["text"].strip():
                lines[tuple(word[k] for k in ("block_num", "par_num", "line_num"))].append(word)
        return [
            (" ".join(w["text"] for w in words),
             int(words[0]["left"]), int(words[0]["top"]), int(words[0]["height"]))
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
        time.sleep(0.2)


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
            upstream.request(self.command, self.path, body, {
                name: self.headers[name] for name in ("Authorization", "Content-Type") if name in self.headers
            })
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
    parser.add_argument("--admin", action="store_true")
    parser.add_argument("--lifecycle-only", action="store_true")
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
        if args.admin:
            w.login(ctx, "admin", ctx["adminPassword"])
            w.find(r"^Users$")
            w.capture("rune-admin")
            return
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
            time.sleep(0.7)

        def finish():
            w.click(1121, 33)
            w.find(r"Finish this payday", right=True)
            w.click(1145, 247)
            poll(detail, lambda v: v["payday"]["isClosed"])

        def find_item(item_id):
            return next(i for i in detail()["items"] if i["id"] == item_id)

        def toggle_item(name):
            w.find(rf"^{name}$")
            rows = [(x, y) for text, x, y, _ in w.lines() if re.fullmatch(name, text) and x < 800]
            assert len(rows) == 1, rows
            x, y = rows[0]
            w.click(1040 if x > 430 else 957, y + 9)

        def linked_payment(name):
            existing = next((item for item in detail()["items"] if item["name"] == name and item.get("linkedTransactionId")), None)
            if existing:
                w.find(rf"^{name}$")
                return existing["id"]
            item = api.call("POST", f"{endpt}/items", {"name": name, "fullAmount": "43"})
            api.call("POST", f"/items/{item['id']}/pay", {
                "expectedRevision": item["revision"], "recordTransaction": True, "actualAmount": 4500,
                "txType": "EXPENSE", "paymentMethod": "Fixture card", "occurredOn": date.today().isoformat(),
            })
            w.click(1162, 33)
            w.find(rf"^{name}$")
            return item["id"]

        if not args.lifecycle_only:
            linked_id = linked_payment("Fixture native undo")
            before = snapshot(api)
            toggle_item("Fixture native undo")
            w.find("Uncheck Fixture native undo", right=True)
            w.capture("rune-linked-expense")
            w.press(r"Cancel$", right=True)
            assert find_item(linked_id)["isDone"]
            record("Cancel linked-expense undo", before)
            toggle_item("Fixture native undo")
            w.find("Uncheck Fixture native undo", right=True)
            w.click(1145, 361)
            poll(lambda: find_item(linked_id), lambda v: not v["isDone"] and v["hasKeptExpense"])
            record("Keep linked expense", results[-1]["after"])
            toggle_item("Fixture native undo")
            poll(lambda: find_item(linked_id), lambda v: v["isDone"])
            record("Recheck without duplicate", results[-1]["after"])
            assert len(results[-1]["after"]["transactions"]) == len(results[-1]["before"]["transactions"])
            remove_id = linked_payment("Fixture native remove")
            before = snapshot(api)
            expense_id = find_item(remove_id)["linkedTransactionId"]
            toggle_item("Fixture native remove")
            w.find("Uncheck Fixture native remove", right=True)
            w.click(1145, 416)
            poll(lambda: find_item(remove_id), lambda v: not v["isDone"])
            record("Remove linked expense", before)
            assert expense_id not in {e["id"] for e in results[-1]["after"]["transactions"]}
            toggle_item("Fixture native remove")
            poll(lambda: find_item(remove_id), lambda v: v["isDone"])
            record("Check only after linked expense removal", results[-1]["after"])

        before = snapshot(api)
        finish()
        record("Finish", before)
        w.press(r"\bHistory$")
        w.press(r"^Fixture lifecycle$")
        w.find(r"^Kept free$", right=True)
        w.capture("rune-history-reopen")
        before = snapshot(api)
        w.click(1000, 310)
        poll(detail, lambda v: not v["payday"]["isClosed"])
        record("Reopen", before)
        assert results[-1]["after"]["history"]["receivedTotal"] == before["history"]["receivedTotal"]
        assert results[-1]["after"]["history"]["checkedAllocationTotal"] == before["history"]["checkedAllocationTotal"]
        w.click(1095, 33)
        w.press(r"Bill or savings name")
        w.type("Fixture forgotten")
        w.click(910, 270)
        w.type("25")
        before = snapshot(api)
        w.click(1030, 270)
        new = poll(detail, lambda v: any(i["name"] == "Fixture forgotten" for i in v["items"]))
        record("Add forgotten item", before)
        item = next(i for i in new["items"] if i["name"] == "Fixture forgotten")
        toggle_item("Fixture forgotten")
        poll(detail, lambda v: any(i["id"] == item["id"] and i["isDone"] for i in v["items"]))
        record("Check forgotten item", results[-1]["after"])
        finish()
        record("Finish again", results[-1]["after"])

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
        w.press(r"\bSpending$")
        w.find(r"Fixture budget")
        budget = next(b for b in api.call("GET", "/spending/budgets") if b["id"] == ctx["ids"]["budget"])
        remaining = (budget["amount"] - budget["netSpent"]) / 100
        w.find(re.escape(f"{remaining:,.2f}"))
        w.find("Fixture card")
        w.capture("rune-spending")
        results.append({"action": "Spending totals", "apiBudget": budget, "renderedRemaining": f"{remaining:.2f}"})

        w.click(78, 303)
        w.find("Color palette")
        before = snapshot(api)
        w.click(1032, 339)
        poll(lambda: api.call("GET", "/settings"), lambda value: not value["spendingEnabled"])
        w.capture("rune-spending-disabled")
        record("Disable Spending", before)
        w.click(1032, 339)
        poll(lambda: api.call("GET", "/settings"), lambda value: value["spendingEnabled"])
        record("Enable Spending", results[-1]["after"])

        prefs = Path(w.profile.name) / "kinsena" / "appearance.json"

        def appearance():
            return json.loads(prefs.read_text()) if prefs.is_file() else {}

        w.click(560, 243)
        w.find(r"Page 1 of 6")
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
