"""Start a disposable loopback server and seed a Batch 6 Linux acceptance workspace."""

import argparse
from datetime import date, timedelta
import json
import os
from pathlib import Path
import secrets
import socket
import sqlite3
import subprocess
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen


class API:
    def __init__(self, base):
        self.base = base
        self.token = None

    def call(self, method, path, body=None, *, status=None):
        headers = {"Content-Type": "application/json"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        request = Request(
            self.base + "/api/v1" + path,
            None if body is None else json.dumps(body).encode(),
            headers,
            method=method,
        )
        try:
            with urlopen(request, timeout=10) as response:
                data = response.read()
                code = response.status
        except HTTPError as error:
            data = error.read()
            code = error.code
        if status is not None:
            assert code == status, (method, path, code, data)
        else:
            assert 200 <= code < 300, (method, path, code, data)
        return json.loads(data) if data else None

    def sign_in(self, username, password):
        self.token = self.call(
            "POST", "/auth/login", {"username": username, "passphrase": password}
        )["token"]


def snapshot(api):
    history = api.call("GET", "/history/summary")
    spending = api.call("GET", "/settings")["spendingEnabled"]
    return {
        "settings": api.call("GET", "/settings"),
        "history": history,
        "paydays": api.call("GET", "/paydays"),
        "destinations": api.call("GET", "/destinations"),
        "spendingEnabled": spending,
        "budgets": api.call("GET", "/spending/budgets") if spending else None,
        "transactions": api.call("GET", "/transactions") if spending else None,
        "review": api.call("GET", "/spending/review") if spending else None,
    }


def seed_workspace(api, db_path: Path):
    today = date.today()
    year = today.year
    prev = year - 1

    # Destinations: one zero opening balance, one nonzero legacy opening balance
    dest_wallet = api.call("POST", "/destinations", {"name": "GCash Wallet", "kind": "ACCOUNT"})["id"]
    dest_legacy = api.call(
        "POST",
        "/destinations",
        {"name": "Legacy Bank", "kind": "ACCOUNT", "openingBalance": 150000},
    )["id"]

    # 26 closed paydays in prev year (PHP) for History 26+ bar overflow & currency isolation
    for idx in range(26):
        month = (idx % 12) + 1
        day = 15 if idx % 2 == 0 else 28
        d = f"{prev}-{month:02d}-{day:02d}"
        p_id = api.call(
            "POST",
            "/paydays",
            {"title": f"Payday {idx + 1}", "cadence": "MID_MONTH", "scheduledDate": d, "payDate": d},
        )["id"]
        api.call("POST", f"/paydays/{p_id}/incomes", {"amount": str(3000 + idx * 50), "source": "SALARY", "receivedAt": d})
        bill = api.call("POST", f"/paydays/{p_id}/items", {"name": f"Bill {idx + 1}", "fullAmount": str(1000 + idx * 20)})
        api.call("PUT", f"/items/{bill['id']}/done", {"isDone": True, "expectedRevision": bill["revision"]})
        api.call("POST", f"/paydays/{p_id}/finish")

    # Legacy payday (we will set currency = NULL in SQLite to simulate pre-Batch-6 legacy row)
    legacy_pid = api.call(
        "POST",
        "/paydays",
        {
            "title": "Legacy Unconfirmed",
            "cadence": "OTHER",
            "scheduledDate": f"{prev - 1}-11-15",
            "payDate": f"{prev - 1}-11-15",
        },
    )["id"]
    api.call(
        "POST",
        f"/paydays/{legacy_pid}/incomes",
        {"amount": "2000", "source": "SALARY", "receivedAt": f"{prev - 1}-11-15"},
    )
    api.call("POST", f"/paydays/{legacy_pid}/items", {"name": "Legacy rent", "fullAmount": "1000"})

    # Current open payday (PHP)
    pid = api.call(
        "POST",
        "/paydays",
        {"title": "Batch6 payday", "cadence": "MID_MONTH", "scheduledDate": f"{year}-01-15", "payDate": f"{year}-01-15"},
    )["id"]
    api.call("POST", f"/paydays/{pid}/incomes", {"amount": "5000", "source": "SALARY", "receivedAt": f"{year}-01-15"})
    water_bill = api.call("POST", f"/paydays/{pid}/items", {"name": "Water bill", "fullAmount": "25"})
    coffee_bill = api.call("POST", f"/paydays/{pid}/items", {"name": "Coffee bill", "fullAmount": "120"})

    # Active Spending budget (PHP)
    budget = api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "Batch6 budget",
            "amount": 500000,
            "startDate": (today - timedelta(days=2)).isoformat(),
            "endDate": (today + timedelta(days=12)).isoformat(),
        },
    )

    # Linked expense on Coffee bill (paid + linked) so we can edit it and verify preservation
    coffee_pay = api.call(
        "POST",
        f"/items/{coffee_bill['id']}/pay",
        {
            "actualAmount": 12000,
            "expectedRevision": coffee_bill["revision"],
            "recordTransaction": True,
            "txType": "EXPENSE",
            "category": "Food",
            "merchant": "Keep Coffee",
            "note": "Keep coffee note",
            "destinationId": dest_wallet,
            "paymentMethod": "Visa",
            "occurredOn": today.isoformat(),
        },
    )
    coffee_tx_id = coffee_pay["id"]

    # Case-insensitive category grouping regression: "Electricity", "electricity", "ELECTRICITY"
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 24500,
            "category": "Electricity",
            "merchant": "Meralco Dec",
            "quantity": "185.5",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-12-01",
            "billingPeriodEnd": f"{prev}-12-31",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 18000,
            "category": "electricity",
            "merchant": "Meralco Jan",
            "quantity": "120.0",
            "unit": "kWh",
            "billingPeriodStart": f"{year}-01-01",
            "billingPeriodEnd": f"{year}-01-31",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 5000,
            "category": "ELECTRICITY",
            "merchant": "Meralco Service Fee",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )

    # Measurements + Refund (net -0.625 kg) + Financial refund
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 8500,
            "category": "Pet",
            "merchant": "Pet Kibble",
            "quantity": "2.375",
            "unit": "kg",
            "billingPeriodStart": f"{prev}-12-01",
            "billingPeriodEnd": f"{prev}-12-31",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "REFUND",
            "amount": 10000,
            "category": "Pet",
            "merchant": "Kibble Return",
            "quantity": "3.000",
            "unit": "kg",
            "billingPeriodStart": f"{prev}-12-01",
            "billingPeriodEnd": f"{prev}-12-31",
            "autoBudget": False,
            "occurredOn": today.isoformat(),
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "REFUND",
            "amount": 1500,
            "category": "Food",
            "merchant": "Cashback Refund",
            "autoBudget": False,
            "occurredOn": today.isoformat(),
        },
    )

    # USD transactions (for currency isolation & destination multi-currency balance)
    usd_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 5000,
            "currency": "USD",
            "category": "Shopping",
            "merchant": "Cloud Hosting",
            "note": "USD billing",
            "destinationId": dest_legacy,
            "occurredOn": today.isoformat(),
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 20000,
            "currency": "PHP",
            "category": "Food",
            "merchant": "Legacy Bank PHP",
            "destinationId": dest_legacy,
            "occurredOn": today.isoformat(),
        },
    )

    # Simulate legacy payday with currency = NULL directly in SQLite user workspace DB
    ws_dir = db_path.with_suffix(".workspaces")
    updated = 0
    for ws_db in ws_dir.glob("*.db"):
        with sqlite3.connect(ws_db) as conn:
            cur = conn.execute(
                "UPDATE paydays SET currency = NULL WHERE id = ? AND title = 'Legacy Unconfirmed'",
                (legacy_pid,),
            )
            conn.commit()
            updated += cur.rowcount
    assert updated == 1, f"Expected 1 legacy payday updated, got {updated}"

    return {
        "payday": pid,
        "legacyPayday": legacy_pid,
        "waterBillItem": water_bill["id"],
        "coffeeBillItem": coffee_bill["id"],
        "coffeeTx": coffee_tx_id,
        "budget": budget["id"],
        "destWallet": dest_wallet,
        "destLegacy": dest_legacy,
        "usdTx": usd_tx["id"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", type=Path)
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", args.port))
        port = sock.getsockname()[1]
    root = Path(tempfile.mkdtemp(prefix="kinsena-batch6-runtime-"))
    print(root, flush=True)
    db_path = root / "db.sqlite"
    admin_password = secrets.token_hex(12)
    pass_a = secrets.token_hex(12)
    admin_file = root / "bootstrap"
    admin_file.write_text(admin_password)
    env = dict(
        os.environ,
        HOST="127.0.0.1",
        PORT=str(port),
        DB_PATH=str(db_path),
        KINSENA_PASSWORD_FILE=str(admin_file),
    )
    with (
        (root / "backend.log").open("w") as log,
        subprocess.Popen(
            [args.backend.resolve(strict=True)], env=env, stdout=log, stderr=log
        ) as server,
    ):
        try:
            base = f"http://127.0.0.1:{port}"
            api = API(base)
            for _ in range(50):
                try:
                    api.call("GET", "/health")
                    break
                except URLError:
                    assert server.poll() is None, (server.returncode, log.name)
                    time.sleep(0.1)
            api.sign_in("admin", admin_password)
            api.call("POST", "/users", {"username": "batch6a", "password": pass_a, "role": "user"})

            api.sign_in("batch6a", pass_a)
            ids = seed_workspace(api, db_path)
            (root / "seed.json").write_text(json.dumps(snapshot(api), indent=2) + "\n")

            (root / "connection.json").write_text(
                json.dumps(
                    {
                        "base": base,
                        "username": "batch6a",
                        "password": pass_a,
                        "adminPassword": admin_password,
                        "ids": ids,
                    }
                )
            )
            print(f"Batch 6 fixture ready on {base}", flush=True)
            server.wait()
        finally:
            server.terminate()


if __name__ == "__main__":
    main()
