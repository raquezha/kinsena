"""Drive the authenticated native Rune binary on an isolated X11 display for Phase 3."""

import argparse
from collections import defaultdict
import concurrent.futures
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
        self.profile = tempfile.TemporaryDirectory(prefix="kinsena-rune-p3-profile-")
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

    def assert_absent(self, pattern, *, right=False, left=False, split_x=800):
        lines = self.lines()
        matches = [
            (t, x, y)
            for t, x, y, _ in lines
            if (not right or x >= split_x) and (not left or x < split_x) and re.search(pattern, t, re.I)
        ]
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
            if self.command in ("POST", "PUT", "DELETE") and (
                self.path.startswith("/api/v1/transactions") or "/items/" in self.path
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
        endpt = f"/paydays/{pid}"

        def detail():
            return api.call("GET", endpt)

        def find_item(item_id):
            return next(i for i in detail()["items"] if i["id"] == item_id)

        def find_tx(tx_id):
            return next(t for t in api.call("GET", "/transactions") if t["id"] == tx_id)

        def find_tx_by_merchant(merchant):
            return [t for t in api.call("GET", "/transactions") if t.get("merchant") == merchant]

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
            time.sleep(0.3)

        def select_category(cat_text, max_clicks=15):
            # Cycle category pill in Spending until desired category appears
            for _ in range(max_clicks):
                lines = w.lines()
                if any(re.search(rf"^{re.escape(cat_text)}$", t, re.I) and y < 400 for t, x, y, _ in lines):
                    return
                # Category pill sits immediately to the left of the amount input (x~868, y~310)
                ax, ay = w.find(r"180\.00", top=True)
                w.click(ax - 45, ay)
            raise AssertionError(f"Could not select category {cat_text}")

        def ensure_details_open():
            if not any(re.search(r"Start YYYY-", t, re.I) for t, _, _, _ in w.lines()):
                dx, dy = w.find(r"^Additional details$")
                w.click(dx + 45, dy)
                w.find(r"Start YYYY-")

        def set_input(pattern, value):
            x, y = w.find(pattern, top=True)
            print(f"set_input({pattern!r}) -> ({x + 25}, {y})", flush=True)
            w.click(x + 25, y)
            w.key("ctrl+a", "BackSpace")
            if value:
                w.type(value)

        def submit_spending():
            ex, _ = w.find(r"^Edit$")
            _, ey = w.find(r"Payment method|Cancel|Additional details|Hide details|Auto budget|Excluded|This budget", top=True)
            w.click(ex + 60, ey - 48)

        proxy = http_spy_proxy(ctx["base"], http_trace)
        w.login(f"http://127.0.0.1:{proxy.server_port}", ctx["username"], ctx["password"])
        w.find("Phase3 payday")
        w.x("windowsize", w.id, 1280, 900)
        w.x("mousemove", "--window", w.id, 500, 300)
        w.press(r"^Phase3 payday$")
        w.find(r"^Water bill$", left=True)

        # =========================================================================
        # Scenario 6: One-tap check-off preserved & Optional measurement capture
        # =========================================================================
        before = snapshot(api)
        toggle_item("Water bill")
        poll(lambda: find_item(ids["oneTapItem"]), lambda v: v["isDone"])
        record("6a. One-tap Payday check-off preserved", before)
        assert len(results[-1]["after"]["transactions"]) == len(before["transactions"])
        assert find_item(ids["oneTapItem"]).get("linkedTransactionId") is None

        # Open Electricity bill sheet -> verify Additional details collapsed by default
        before = snapshot(api)
        open_sheet("Electricity bill")
        w.find(r"Additional details", right=True)
        w.assert_absent(r"Start YYYY-", right=True)
        w.press(r"Additional details", right=True)
        w.find(r"Start YYYY-", right=True)
        w.capture("rune-payday-details-expanded")

        # Enter payment method, quantity 142.75, unit kWh, billing period 2026-11-01..2026-11-30
        w.press(r"Card, Cash", right=True)
        w.type("GCash")
        w.press(r"Qty \(185\.5\)", right=True)
        w.type("142.75")
        w.press(r"No\s*unit", right=True)  # -> kWh
        w.press(r"Start YYYY-", right=True)
        w.type("2026-11-01")
        w.press(r"End YYYY-", right=True)
        w.type("2026-11-30")
        lx, ly = w.find(r"Link existing", right=True)
        w.click(lx + 40, ly - 44)  # Confirm payment button

        elec_after = poll(lambda: find_item(ids["elecBillItem"]), lambda v: v["isDone"] and v.get("linkedTransactionId") is not None)
        elec_tx_id = elec_after["linkedTransactionId"]
        elec_tx = find_tx(elec_tx_id)
        assert elec_after["fullAmount"] == 25000
        assert elec_after["actualPaidAmount"] == 25000
        assert elec_after["paymentMethod"] == "GCash"
        assert elec_tx["quantity"] == "142.75"
        assert elec_tx["unit"] == "kWh"
        assert elec_tx["billingPeriodStart"] == "2026-11-01"
        assert elec_tx["billingPeriodEnd"] == "2026-11-30"
        record("6b. Optional measurement capture from Payday", before)

        # =========================================================================
        # Scenario 7: Edit existing linked expense without changing planned allocation
        # =========================================================================
        before = snapshot(api)
        open_sheet("Electricity bill")
        w.press(r"^Edit expense$", right=True)
        w.find(r"Cancel")
        # Update actual amount 250.00 -> 260.00 and quantity 142.75 -> 150.25
        set_input(r"250\.00", "260.00")
        set_input(r"142\.75", "150.25")
        submit_spending()
        poll(lambda: find_tx(elec_tx_id), lambda t: t["amount"] == 26000 and t["quantity"] == "150.25")
        edited_elec_tx = find_tx(elec_tx_id)
        edited_elec_item = find_item(ids["elecBillItem"])
        assert edited_elec_tx["routeItemId"] == ids["elecBillItem"]
        assert edited_elec_item["fullAmount"] == 25000  # planned allocation unchanged!
        assert edited_elec_item["actualPaidAmount"] == 26000
        assert edited_elec_tx["unit"] == "kWh"
        record("7. Edit linked expense without changing planned allocation", before)

        # =========================================================================
        # Scenario 8: Preservation of legacy categories (while list has 3 items)
        # =========================================================================
        before = snapshot(api)
        w.press(r"Legacy Solar")
        w.find(r"Cancel")
        w.find(r"Utilities Legacy")
        set_input(r"120\.00", "130.00")
        submit_spending()
        tx_legacy = poll(lambda: find_tx(ids["legacyTx"]), lambda t: t["amount"] == 13000)
        assert tx_legacy["category"] == "Utilities Legacy"
        assert tx_legacy["quantity"] == "10.5"
        assert tx_legacy["unit"] == "kWh"
        record("8. Legacy category preserved on edit", before)

        # =========================================================================
        # Scenario 10: Stale expense edit returning 409 & concurrent writes
        # =========================================================================
        before = snapshot(api)
        w.press(r"Stale Target")
        w.find(r"Cancel")
        # Mutate Stale Target behind Rune's back (bumping revision 0 -> 1)
        stale_obj = find_tx(ids["staleTx"])
        newer = api.call(
            "PUT",
            f"/transactions/{ids['staleTx']}",
            {
                "type": "EXPENSE",
                "amount": 4500,
                "category": "Pet",
                "merchant": "Stale Target",
                "note": "",
                "paymentMethod": "Cash",
                "quantity": "99.5",
                "unit": "kg",
                "autoBudget": True,
                "occurredOn": stale_obj["occurredOn"],
                "expectedRevision": stale_obj["revision"],
            },
        )
        assert newer["revision"] == stale_obj["revision"] + 1
        trace_len_before = len(http_trace)
        set_input(r"40\.00", "48.00")
        submit_spending()
        poll(lambda: len(http_trace), lambda n: n > trace_len_before)
        stale_put = next(t for t in reversed(http_trace) if t["method"] == "PUT" and f"/transactions/{ids['staleTx']}" in t["path"])
        assert stale_put["status"] == 409, stale_put
        assert stale_put["requestBody"]["expectedRevision"] == stale_obj["revision"]
        # Verify newer values preserved!
        persisted_stale = find_tx(ids["staleTx"])
        assert persisted_stale["amount"] == 4500
        assert persisted_stale["quantity"] == "99.5"
        assert persisted_stale["revision"] == newer["revision"]
        w.find(r"409|Could not update|modified|Conflict")
        w.capture("rune-stale-edit-409")

        # Concurrent API write test: two simultaneous PUTs with same expectedRevision
        rev_now = persisted_stale["revision"]
        def put_concurrent(val):
            headers = {"Content-Type": "application/json", "Authorization": f"Bearer {api.token}"}
            from urllib.request import Request, urlopen
            from urllib.error import HTTPError
            req = Request(
                f"{ctx['base']}/api/v1/transactions/{ids['staleTx']}",
                json.dumps({
                    "type": "EXPENSE",
                    "amount": val,
                    "category": "Pet",
                    "merchant": "Stale Target",
                    "note": "",
                    "paymentMethod": "Cash",
                    "quantity": "99.5",
                    "unit": "kg",
                    "autoBudget": True,
                    "occurredOn": stale_obj["occurredOn"],
                    "expectedRevision": rev_now,
                }).encode(),
                headers,
                method="PUT",
            )
            try:
                with urlopen(req, timeout=10) as r:
                    return r.status
            except HTTPError as e:
                return e.code

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            statuses = sorted(pool.map(put_concurrent, [4600, 4700]))
        assert statuses == [200, 409], statuses
        record("10. Stale expense edit 409 & concurrent write revision guard", before)

        def refresh_rune():
            w.press(r"\bPayday$")
            w.find(r"^Water bill$", left=True)
            w.click(1052, 37)  # Refresh payday icon button
            poll(lambda: [t for t, _, _, _ in w.lines() if re.search(r"Could not confirm", t, re.I)], lambda xs: len(xs) == 0)
            w.press(r"\bSpending$")
            w.find(r"^Entries$")

        # Refresh Rune workspace after 409 so workspace_needs_refresh clears
        refresh_rune()

        # =========================================================================
        # Scenario 1 & 2: Ordinary expense & Collapsed Additional details behavior
        # =========================================================================
        # We are on Spending tab now. Verify Additional details is collapsed by default.
        w.find(r"^Additional details$")
        w.assert_absent(r"Start YYYY-")

        # 1. Ordinary expense entry without measurement details
        before = snapshot(api)
        set_input(r"Lunch or coffee", "Ordinary Coffee")
        set_input(r"180\.00", "120.00")
        submit_spending()
        ord_tx = poll(lambda: find_tx_by_merchant("Ordinary Coffee"), lambda xs: len(xs) == 1)[0]
        assert ord_tx.get("quantity") is None
        assert ord_tx.get("unit") is None
        assert ord_tx.get("billingPeriodStart") is None
        assert ord_tx.get("billingPeriodEnd") is None
        record("1. Ordinary expense without measurement details", before)

        # 2. Expand Additional details -> Hide details -> Expand again, leave blank, submit
        dx, dy = w.find(r"^Additional details$")
        w.click(dx + 45, dy)
        w.find(r"Start YYYY-")
        w.click(dx + 45, dy)
        w.assert_absent(r"Start YYYY-")
        w.click(dx + 45, dy)
        w.find(r"Start YYYY-")
        before = snapshot(api)
        set_input(r"Lunch or coffee", "Optional Blank")
        set_input(r"180\.00", "55.00")
        submit_spending()
        opt_tx = poll(lambda: find_tx_by_merchant("Optional Blank"), lambda xs: len(xs) == 1)[0]
        assert opt_tx.get("quantity") is None
        assert opt_tx.get("unit") is None
        assert opt_tx.get("billingPeriodStart") is None
        assert opt_tx.get("billingPeriodEnd") is None
        record("2. Collapsed/optional Additional details left blank", before)

        # =========================================================================
        # Scenario 3 & 4: Electricity, water, pet food, fuel + exact decimals + zero
        # =========================================================================
        # Ensure Additional details is open (it stays open or open it if needed)
        if not any(re.search(r"Start YYYY-", t, re.I) for t, _, _, _ in w.lines()):
            w.press(r"^Additional details$")
            w.find(r"Start YYYY-")

        # 3a. Electricity (185.5 kWh)
        before = snapshot(api)
        select_category("Electricity")
        set_input(r"Lunch or coffee", "Meralco Dec")
        set_input(r"180\.00", "245.00")
        set_input(r"Qty|aty|185\.5\)", "185.5")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)  # -> kWh
        submit_spending()
        tx_elec = poll(lambda: find_tx_by_merchant("Meralco Dec"), lambda xs: len(xs) == 1)[0]
        assert tx_elec["category"] == "Electricity"
        assert tx_elec["quantity"] == "185.5"
        assert tx_elec["unit"] == "kWh"
        record("3a. Electricity measurement entry (185.5 kWh)", before)

        # 3b. Water (explicit zero 0.000 -> "0" m³)
        before = snapshot(api)
        ensure_details_open()
        select_category("Water")
        set_input(r"Lunch or coffee", "Maynilad Zero")
        set_input(r"180\.00", "50.00")
        set_input(r"Qty|aty|185\.5\)", "0.000")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)
        w.click(ux, uy)  # -> m³
        submit_spending()
        tx_water = poll(lambda: find_tx_by_merchant("Maynilad Zero"), lambda xs: len(xs) == 1)[0]
        assert tx_water["category"] == "Water"
        assert tx_water["quantity"] == "0"
        assert tx_water["unit"] == "m³"
        record("3b & 4. Water explicit zero measurement (0 m³)", before)

        # 3c. Pet food (exact 3-decimal 2.375 kg)
        before = snapshot(api)
        ensure_details_open()
        select_category("Pet")
        set_input(r"Lunch or coffee", "Pet Kibble")
        set_input(r"180\.00", "85.00")
        set_input(r"Qty|aty|185\.5\)", "2.375")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)
        w.click(ux, uy)
        w.click(ux, uy)  # -> kg
        submit_spending()
        tx_pet = poll(lambda: find_tx_by_merchant("Pet Kibble"), lambda xs: len(xs) == 1)[0]
        assert tx_pet["category"] == "Pet"
        assert tx_pet["quantity"] == "2.375"
        assert tx_pet["unit"] == "kg"
        record("3c & 4. Pet food 3-decimal precision (2.375 kg)", before)

        # 3d. Fuel (32.5 L)
        before = snapshot(api)
        ensure_details_open()
        select_category("Fuel")
        set_input(r"Lunch or coffee", "Petron Gas")
        set_input(r"180\.00", "195.00")
        set_input(r"Qty|aty|185\.5\)", "32.5")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)
        w.click(ux, uy)
        w.click(ux, uy)
        w.click(ux, uy)  # -> L
        submit_spending()
        tx_fuel = poll(lambda: find_tx_by_merchant("Petron Gas"), lambda xs: len(xs) == 1)[0]
        assert tx_fuel["category"] == "Fuel"
        assert tx_fuel["quantity"] == "32.5"
        assert tx_fuel["unit"] == "L"
        record("3d. Fuel measurement entry (32.5 L)", before)

        # =========================================================================
        # Scenario 5: Billing period creation, editing and removal
        # =========================================================================
        before = snapshot(api)
        ensure_details_open()
        select_category("Electricity")
        set_input(r"Lunch or coffee", "Period Cycle")
        set_input(r"180\.00", "100.00")
        set_input(r"Qty|aty|185\.5\)", "75.0")
        set_input(r"Start YYYY-", "2026-12-01")
        set_input(r"End YYYY-", "2026-12-31")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)  # No unit -> kWh
        submit_spending()
        tx_period = poll(lambda: find_tx_by_merchant("Period Cycle"), lambda xs: len(xs) == 1)[0]
        assert tx_period["billingPeriodStart"] == "2026-12-01"
        assert tx_period["billingPeriodEnd"] == "2026-12-31"
        record("5a. Billing period creation", before)

        # Edit billing period
        before = snapshot(api)
        w.press(r"Period Cycle")
        w.find(r"Cancel")
        set_input(r"2026-12-01", "2026-12-05")
        set_input(r"2026-12-31", "2026-12-28")
        submit_spending()
        poll(lambda: find_tx(tx_period["id"]), lambda t: t.get("billingPeriodStart") == "2026-12-05" and t.get("billingPeriodEnd") == "2026-12-28")
        record("5b. Billing period editing", before)

        # Remove billing period while keeping quantity/unit
        before = snapshot(api)
        w.press(r"Period Cycle")
        w.find(r"Cancel")
        set_input(r"2026-12-05", "")
        set_input(r"2026-12-28", "")
        submit_spending()
        tx_period_cleared = poll(lambda: find_tx(tx_period["id"]), lambda t: t.get("billingPeriodStart") is None and t.get("billingPeriodEnd") is None)
        assert tx_period_cleared["quantity"] == "75"
        assert tx_period_cleared["unit"] == "kWh"
        record("5c. Billing period removal", before)

        # =========================================================================
        # Scenario 9: Invalid quantity, unit and billing period validation
        # =========================================================================
        if not any(re.search(r"Start YYYY-", t, re.I) for t, _, _, _ in w.lines()):
            dx, dy = w.find(r"^Additional details$")
            w.click(dx + 45, dy)
            w.find(r"Start YYYY-")
        count_before_invalid = len(api.call("GET", "/transactions"))

        # 9a. Quantity without unit
        ensure_details_open()
        set_input(r"Lunch or coffee", "Bad No Unit")
        set_input(r"180\.00", "50.00")
        set_input(r"Qty|aty|185\.5\)", "12.5")
        submit_spending()
        w.find(r"Select a unit|Could not save|400")
        assert len(api.call("GET", "/transactions")) == count_before_invalid
        refresh_rune()

        # 9b. >3 decimal places
        ensure_details_open()
        set_input(r"Lunch or coffee", "Bad Precision")
        set_input(r"180\.00", "50.00")
        set_input(r"Qty|aty|185\.5\)", "1.2345")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)  # -> kWh
        submit_spending()
        w.find(r"3 decimal places|Could not save|400")
        assert len(api.call("GET", "/transactions")) == count_before_invalid
        refresh_rune()

        # 9c. Reversed billing period
        ensure_details_open()
        set_input(r"Lunch or coffee", "Bad Period")
        set_input(r"180\.00", "50.00")
        set_input(r"Qty|aty|185\.5\)", "5")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy)  # -> kWh
        set_input(r"Start YYYY-", "2026-12-31")
        set_input(r"End YYYY-", "2026-12-01")
        submit_spending()
        w.find(r"cannot be after|Could not save|400")
        w.capture("rune-validation-error")
        assert len(api.call("GET", "/transactions")) == count_before_invalid
        refresh_rune()
        record("9. Invalid quantity, unit and billing period rejected (400)", before)

        # =========================================================================
        # Scenario 11: Financial refunds vs explicit quantity returns
        # =========================================================================
        # Refresh Spending so Rune has latest revisions
        w.press(r"\bPayday$")
        w.find(r"^Water bill$", left=True)
        w.press(r"\bSpending$")
        w.find(r"^Entries$")

        # 11a. Financial refund (no measurement)
        before = snapshot(api)
        set_input(r"Lunch or coffee", "Cashback Refund")
        set_input(r"180\.00", "15.00")
        w.press(r"^Expense$")
        submit_spending()
        fin_refund = poll(lambda: find_tx_by_merchant("Cashback Refund"), lambda xs: len(xs) == 1)[0]
        assert fin_refund["type"] == "REFUND"
        assert fin_refund["amount"] == 1500
        assert fin_refund.get("quantity") is None
        assert fin_refund.get("unit") is None
        record("11a. Financial refund without measurement", before)

        # 11b. Explicit quantity return (2.5 kg)
        if not any(re.search(r"Start YYYY-", t, re.I) for t, _, _, _ in w.lines()):
            w.press(r"^Additional details$")
            w.find(r"Start YYYY-")
        before = snapshot(api)
        set_input(r"Lunch or coffee", "Kibble Return")
        set_input(r"180\.00", "30.00")
        set_input(r"Qty|aty|185\.5\)", "2.5")
        ux, uy = w.find(r"No\s*unit")
        w.click(ux, uy); w.click(ux, uy); w.click(ux, uy)  # -> kg
        w.press(r"^Expense$")  # toggle to Refund
        submit_spending()
        qty_refund = poll(lambda: find_tx_by_merchant("Kibble Return"), lambda xs: len(xs) == 1)[0]
        assert qty_refund["type"] == "REFUND"
        assert qty_refund["amount"] == 3000
        assert qty_refund["quantity"] == "2.5"
        assert qty_refund["unit"] == "kg"
        w.capture("rune-spending-expanded-1280")
        record("11b. Explicit quantity return (2.5 kg)", before)

        # =========================================================================
        # Scenario 13: Responsive Rune layout (narrow window with expanded details)
        # =========================================================================
        w.x("windowsize", w.id, 900, 720)
        time.sleep(0.5)
        ensure_details_open()
        w.find(r"Start YYYY-")
        w.find(r"Entries")
        w.capture("rune-spending-responsive-900")

        # Restore 1280x900 for Payday scenarios
        w.x("windowsize", w.id, 1280, 900)
        time.sleep(0.4)

        # =========================================================================
        # Scenario 12: Quantity preservation through unlinking, relinking, reopening
        # =========================================================================
        w.press(r"\bPayday$")
        w.find(r"^Electricity bill$", left=True)

        # 12a. Unlink (Keep expense)
        before = snapshot(api)
        toggle_item("Electricity bill")
        lx, ly = w.find(r"Linked expense:", right=True)
        w.click(lx + 40, ly + 74)  # Keep expense (detach)
        poll(lambda: find_item(ids["elecBillItem"]), lambda v: not v["isDone"] and v["hasKeptExpense"])
        detached_tx = find_tx(elec_tx_id)
        assert detached_tx.get("routeItemId") is None
        assert detached_tx.get("detachedFromRouteItemId") == ids["elecBillItem"]
        assert detached_tx["quantity"] == "150.25"
        assert detached_tx["unit"] == "kWh"
        assert detached_tx["billingPeriodStart"] == "2026-11-01"
        assert detached_tx["billingPeriodEnd"] == "2026-11-30"
        record("12a. Unlink preserves quantity & billing period", before)

        # 12b. Relink kept expense
        before = snapshot(api)
        open_sheet("Electricity bill")
        w.find(r"Kept\s*item", right=True)
        w.press(r"Kept\s*item", right=True)
        poll(lambda: find_item(ids["elecBillItem"]), lambda v: v.get("linkedTransactionId") == elec_tx_id)
        relinked_tx = find_tx(elec_tx_id)
        assert relinked_tx["routeItemId"] == ids["elecBillItem"]
        assert relinked_tx.get("detachedFromRouteItemId") is None
        assert relinked_tx["quantity"] == "150.25"
        assert relinked_tx["unit"] == "kWh"
        assert relinked_tx["billingPeriodStart"] == "2026-11-01"
        assert relinked_tx["billingPeriodEnd"] == "2026-11-30"
        record("12b. Relink preserves quantity & billing period", before)

        # 12c. Finish -> Reopen -> Finish Payday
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

        before = snapshot(api)
        finish_payday()
        w.press(r"\bHistory$")
        w.press(r"^Phase.{1,2} payday$")
        kx, ky = w.find(r"^Kept free$", right=True)
        w.click(kx + 60, ky + 75)
        poll(detail, lambda v: not v["payday"]["isClosed"])
        reopened_tx = find_tx(elec_tx_id)
        assert reopened_tx["quantity"] == "150.25"
        assert reopened_tx["unit"] == "kWh"
        assert reopened_tx["billingPeriodStart"] == "2026-11-01"
        assert reopened_tx["billingPeriodEnd"] == "2026-11-30"
        assert find_item(ids["elecBillItem"])["linkedTransactionId"] == elec_tx_id
        finish_payday()
        w.capture("rune-reopen-finish-complete")
        record("12c. Finish -> Reopen -> Finish preserves quantity & links", before)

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
