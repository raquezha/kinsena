"""Drive the authenticated native Rune binary on an isolated X11 display for Phase 2."""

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

from fixture import API, snapshot


class Window:
    def __init__(self, binary, output):
        self.output = output
        self.xdotool = os.getenv("XDOTOOL", "xdotool")
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-p2-profile-")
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

    def find(self, pattern, *, right=False, left=False):
        end = time.monotonic() + 25
        while time.monotonic() < end:
            lines = self.lines()
            for text, x, y, h in lines:
                if (not right or x >= 800) and (not left or x < 800) and re.search(pattern, text, re.I):
                    return x + 7, y + h // 2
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


def poll(read, predicate):
    end = time.monotonic() + 20
    while True:
        value = read()
        if predicate(value):
            return value
        assert time.monotonic() < end, value
        time.sleep(0.15)


def link_spy_proxy(base, trace):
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
            if self.command == "POST" and self.path.endswith("/link-transaction"):
                trace.append(
                    {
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
    link_trace = []
    proxy = None
    try:
        api = API(ctx["base"])
        api.sign_in(ctx["username"], ctx["password"])
        ids = ctx["ids"]
        pid = ids["payday"]
        endpt = f"/paydays/{pid}"

        def detail():
            return api.call("GET", endpt)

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

        def open_sheet(name):
            x, y, h = item_row(name)
            w.click(x + 7, y + h // 2)
            w.find(r"Link existing|Tracked expense:|Linked expense:|Track an expense|Record in transactions", right=True)

        def record(action, before):
            results.append(
                {
                    "action": action,
                    "before": before,
                    "after": snapshot(api),
                    "payday": detail(),
                }
            )
            (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
            time.sleep(0.35)

        proxy = link_spy_proxy(ctx["base"], link_trace)
        w.login(f"http://127.0.0.1:{proxy.server_port}", ctx["username"], ctx["password"])
        w.find("Phase2 payday")
        w.x("windowsize", w.id, 1280, 900)
        w.x("mousemove", "--window", w.id, 500, 300)
        w.press(r"^Phase2 payday$")
        w.find(r"^Water bill$", left=True)

        # 1. One-tap Payday check-off
        before = snapshot(api)
        toggle_item("Water bill")
        poll(lambda: find_item(ids["oneTapItem"]), lambda v: v["isDone"])
        record("1. One-tap Payday check-off", before)
        assert len(results[-1]["after"]["transactions"]) == len(before["transactions"])
        assert find_item(ids["oneTapItem"]).get("linkedTransactionId") is None

        # 2. Optional expense capture after check-off (planned 25.00 vs actual 32.50, GCash)
        before = snapshot(api)
        open_sheet("Water bill")
        ax, ay = w.find(r"Actual amount", right=True)
        w.click(ax + 20, ay + 35)
        w.key("ctrl+a", "BackSpace")
        w.type("32.50")
        w.press(r"Card, Cash", right=True)
        w.type("GCash")
        w.find(r"more than planned", right=True)
        w.capture("rune-post-check-capture")
        lx, ly = w.find(r"Link existing", right=True)
        w.click(lx + 40, ly - 44)  # Save expense button
        one_tap_after = poll(lambda: find_item(ids["oneTapItem"]), lambda v: v.get("linkedTransactionId") is not None)
        record("2. Optional expense capture after check-off", before)
        assert one_tap_after["fullAmount"] == 2500
        assert one_tap_after["actualPaidAmount"] == 3250
        assert one_tap_after["paymentMethod"] == "GCash"
        one_tap_tx = find_tx(one_tap_after["linkedTransactionId"])
        assert one_tap_tx["amount"] == 3250
        assert one_tap_tx.get("paymentMethod") == "GCash"
        assert one_tap_tx.get("budgetId") is None

        # 3. Linking existing expenses with Keep budget & Exclude budget options
        # 3a. Keep budget (Keep Coffee, 12000, Visa, budgeted)
        before = snapshot(api)
        open_sheet("Coffee link")
        w.find(r"Keep budget", right=True)
        w.press(r"Keep Coffee", right=True)
        keep_item_after = poll(lambda: find_item(ids["linkKeepItem"]), lambda v: v.get("linkedTransactionId") == ids["keepTx"])
        record("3a. Link existing expense (Keep budget)", before)
        keep_tx_after = find_tx(ids["keepTx"])
        assert keep_tx_after["budgetId"] == ids["budget"]
        assert keep_tx_after["routeItemId"] == ids["linkKeepItem"]
        assert keep_tx_after["paymentMethod"] == "Visa"
        assert keep_item_after["actualPaidAmount"] == 12000
        assert "expectedRevision" in link_trace[-1]["requestBody"]
        assert "expectedTxRevision" in link_trace[-1]["requestBody"]

        # 3b. Exclude budget (Exclude Lunch, 8000, Debit, excluded from budget)
        before = snapshot(api)
        open_sheet("Lunch exclude")
        w.press(r"Keep budget", right=True)
        w.find(r"Will exclude", right=True)
        w.capture("rune-link-exclude-toggle")
        w.press(r"Exclude Lunch", right=True)
        excl_item_after = poll(lambda: find_item(ids["linkExcludeItem"]), lambda v: v.get("linkedTransactionId") == ids["excludeTx"])
        record("3b. Link existing expense (Exclude budget)", before)
        excl_tx_after = find_tx(ids["excludeTx"])
        assert excl_tx_after.get("budgetId") is None
        assert excl_tx_after.get("routeItemId") == ids["linkExcludeItem"]
        assert excl_tx_after.get("paymentMethod") == "Debit"
        assert excl_item_after["actualPaidAmount"] == 8000
        b_before = next(b for b in before["budgets"] if b["id"] == ids["budget"])
        b_after = next(b for b in results[-1]["after"]["budgets"] if b["id"] == ids["budget"])
        assert b_before["netSpent"] - b_after["netSpent"] == 8000

        # 4. Reusing previously detached expenses
        # Record payment on Internet reuse (65.00, Maya) -> Undo Keep -> Recheck (no dup) -> Link kept expense
        before = snapshot(api)
        open_sheet("Internet reuse")
        ax, ay = w.find(r"Actual amount", right=True)
        w.click(ax + 20, ay + 35)
        w.key("ctrl+a", "BackSpace")
        w.type("65.00")
        w.press(r"Card, Cash", right=True)
        w.type("Maya")
        lx, ly = w.find(r"Link existing", right=True)
        w.click(lx + 40, ly - 44)  # Confirm payment button
        reuse_paid = poll(lambda: find_item(ids["detachReuseItem"]), lambda v: v["isDone"] and v.get("linkedTransactionId"))
        kept_tx_id = reuse_paid["linkedTransactionId"]
        record("4a. Pay Internet reuse", before)

        toggle_item("Internet reuse")
        lx, ly = w.find(r"Linked expense:", right=True)
        w.click(lx + 40, ly + 74)  # Keep expense (detach)
        poll(lambda: find_item(ids["detachReuseItem"]), lambda v: not v["isDone"] and v["hasKeptExpense"])
        kept_tx = find_tx(kept_tx_id)
        assert kept_tx.get("routeItemId") is None
        assert kept_tx.get("detachedFromRouteItemId") == ids["detachReuseItem"]
        assert kept_tx.get("paymentMethod") == "Maya"
        record("4b. Detach kept expense", results[-1]["after"])

        # Recheck without creating duplicate
        before_recheck = snapshot(api)
        toggle_item("Internet reuse")
        poll(lambda: find_item(ids["detachReuseItem"]), lambda v: v["isDone"] and v.get("linkedTransactionId") is None)
        record("4c. Recheck without duplicate", before_recheck)
        assert len(results[-1]["after"]["transactions"]) == len(before_recheck["transactions"])

        # Reuse/relink the previously detached expense from the item sheet
        before_relink = snapshot(api)
        open_sheet("Internet reuse")
        w.find(r"Kept\s*item", right=True)
        w.capture("rune-reuse-detached")
        w.press(r"Kept\s*item", right=True)
        relinked_item = poll(lambda: find_item(ids["detachReuseItem"]), lambda v: v.get("linkedTransactionId") == kept_tx_id)
        record("4d. Reuse previously detached expense", before_relink)
        relinked_tx = find_tx(kept_tx_id)
        assert relinked_tx.get("routeItemId") == ids["detachReuseItem"]
        assert relinked_tx.get("detachedFromRouteItemId") is None
        assert relinked_item.get("actualPaidAmount") == 6500
        assert relinked_item.get("paymentMethod") == "Maya"

        # 5. Stale revision handling on link-transaction (verify Rune sends both revisions & rejects 409)
        before_stale = snapshot(api)
        open_sheet("Snack stale")
        w.find(r"Stale Snack", right=True)
        # Mutate Stale Snack behind Rune's back so tx.revision bumps
        stale_tx_obj = find_tx(ids["staleTx"])
        api.call(
            "PUT",
            f"/transactions/{ids['staleTx']}",
            {
                "type": "EXPENSE",
                "amount": 4200,
                "category": stale_tx_obj["category"],
                "merchant": stale_tx_obj["merchant"],
                "note": "",
                "paymentMethod": "Cash",
                "autoBudget": True,
                "occurredOn": stale_tx_obj["occurredOn"],
            },
        )
        link_count_before = len(link_trace)
        w.press(r"Stale Snack", right=True)
        poll(lambda: len(link_trace), lambda n: n > link_count_before)
        stale_attempt = link_trace[-1]
        assert stale_attempt["status"] == 409, stale_attempt
        assert "expectedRevision" in stale_attempt["requestBody"]
        assert "expectedTxRevision" in stale_attempt["requestBody"]
        assert find_item(ids["staleLinkItem"]).get("linkedTransactionId") is None
        assert find_tx(ids["staleTx"]).get("routeItemId") is None
        w.find(r"Could not confirm current data|Refresh")
        w.capture("rune-stale-revision-error")
        record("5a. Stale revision rejected (409) on link", before_stale)

        # Refresh Rune workspace and retry link with fresh revisions
        w.click(1052, 37)  # Refresh payday icon button
        poll(lambda: [t for t, _, _, _ in w.lines() if re.search(r"Could not confirm", t, re.I)], lambda xs: len(xs) == 0)
        w.find(r"^Snack stale$", left=True)
        open_sheet("Snack stale")
        w.press(r"Stale Snack", right=True)
        poll(lambda: find_item(ids["staleLinkItem"]), lambda v: v.get("linkedTransactionId") == ids["staleTx"])
        retry_attempt = link_trace[-1]
        assert retry_attempt["status"] == 200, retry_attempt
        record("5b. Retry link after refresh succeeds (200)", results[-1]["after"])

        # 6. Editing linked expense + recording refund + Spending visibility & budget totals
        before_edit = snapshot(api)
        open_sheet("Water bill")
        w.press(r"^Edit expense$", right=True)
        w.find(r"Cancel", right=True)
        w.press(r"32\.50")
        w.key("ctrl+a", "BackSpace")
        w.type("35.00")
        w.key("Return")
        poll(lambda: find_tx(one_tap_after["linkedTransactionId"]), lambda t: t["amount"] == 3500)
        edited_tx = find_tx(one_tap_after["linkedTransactionId"])
        assert edited_tx["routeItemId"] == ids["oneTapItem"]
        assert edited_tx["paymentMethod"] == "GCash"
        edited_item = find_item(ids["oneTapItem"])
        assert edited_item["fullAmount"] == 2500
        assert edited_item["actualPaidAmount"] == 3500
        record("6a. Edit linked expense preserves link & updates actual", before_edit)

        # Record a refund in Spending
        before_refund = snapshot(api)
        w.press(r"Lunch or coffee")
        w.type("Phase2 Refund")
        w.press(r"Payment method")
        w.type("BPI")
        w.press(r"^Expense$")
        w.click(1000, 359)
        w.click(1000, 359)
        w.press(r"180\.00")
        w.type("15.00")
        w.key("Return")
        refund_tx = poll(
            lambda: [t for t in api.call("GET", "/transactions") if t.get("merchant") == "Phase2 Refund"],
            lambda xs: len(xs) == 1,
        )[0]
        assert refund_tx["type"] == "REFUND"
        assert refund_tx["amount"] == 1500
        assert refund_tx["paymentMethod"] == "BPI"
        record("6b. Record refund & verify Spending budget totals", before_refund)
        b_refund_before = next(b for b in before_refund["budgets"] if b["id"] == ids["budget"])
        b_refund_after = next(b for b in results[-1]["after"]["budgets"] if b["id"] == ids["budget"])
        assert b_refund_before["netSpent"] - b_refund_after["netSpent"] == 1500
        # Linked-excluded and linked-budgeted entries visible in Spending
        w.find("Exclude Lunch")
        w.find("Keep Coffee")
        w.find("Phase2 Refund")
        w.capture("rune-spending-visibility")

        def finish_payday():
            w.click(1012, 37)  # Finish payday icon button
            w.find(r"Finish anyway|Finish this payda", right=True)
            if any(re.search(r"Finish anyway|left to allocate", t, re.I) for t, x, _, _ in w.lines() if x >= 800):
                fx, fy = w.find(r"Finish anyway", right=True)
                w.click(fx + 140, fy + 38)  # Continue ->
                w.find(r"Finish without skipping", right=True)
                w.press(r"Finish without skipping", right=True)
            else:
                rx, ry = w.find(r"routed,", right=True)
                w.click(rx + 40, ry + 48)
            poll(detail, lambda v: v["payday"]["isClosed"])

        # 7. Finish -> Reopen -> Finish Payday without duplication
        w.press(r"\bPayday$")
        w.find(r"^Water bill$", left=True)
        before_finish = snapshot(api)
        finish_payday()
        record("7a. Finish Payday", before_finish)
        assert len(results[-1]["after"]["transactions"]) == len(before_finish["transactions"])

        w.press(r"\bHistory$")
        w.press(r"^Phase.{1,2} payday$")
        kx, ky = w.find(r"^Kept free$", right=True)
        before_reopen = snapshot(api)
        w.click(kx + 60, ky + 75)
        poll(detail, lambda v: not v["payday"]["isClosed"])
        record("7b. Reopen Payday without duplication", before_reopen)
        assert len(results[-1]["after"]["transactions"]) == len(before_reopen["transactions"])
        assert find_item(ids["linkKeepItem"])["linkedTransactionId"] == ids["keepTx"]

        finish_payday()
        w.capture("rune-reopen-finish-complete")
        record("7c. Finish Payday again without duplication", results[-1]["after"])
        assert len(results[-1]["after"]["transactions"]) == len(before_reopen["transactions"])

        (args.output / "link-trace.json").write_text(json.dumps(link_trace, indent=2) + "\n")
    finally:
        (args.output / "rune-results.json").write_text(json.dumps(results, indent=2) + "\n")
        w.close()
        if proxy:
            proxy.shutdown()
            proxy.server_close()


if __name__ == "__main__":
    main()
