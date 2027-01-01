"""Start a disposable loopback server and seed a Phase 4 Linux acceptance workspace (2 users)."""

import argparse
from datetime import date, timedelta
import json
import os
from pathlib import Path
import secrets
import socket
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
        "history": history,
        "paydays": api.call("GET", "/paydays"),
        "defaults": api.call("GET", "/defaults"),
        "destinations": api.call("GET", "/destinations"),
        "spendingEnabled": spending,
        "budgets": api.call("GET", "/spending/budgets") if spending else None,
        "transactions": api.call("GET", "/transactions") if spending else None,
        "review": api.call("GET", "/spending/review") if spending else None,
    }


def seed_user_a(api):
    today = date.today()
    year = today.year
    prev = year - 1

    # Destinations so we can verify destinationId / toDestinationId preservation
    dest_wallet = api.call("POST", "/destinations", {"name": "GCash Wallet", "kind": "ACCOUNT"})["id"]
    dest_savings = api.call("POST", "/destinations", {"name": "BPI Savings", "kind": "ACCOUNT"})["id"]

    # 26 closed paydays across prev and current year to verify Rune History 26+ bar overflow
    for idx in range(26):
        yr = prev if idx < 18 else year
        month = (idx % 12) + 1
        day = 15 if idx % 2 == 0 else 28
        d = f"{yr}-{month:02d}-{day:02d}"
        p_id = api.call(
            "POST",
            "/paydays",
            {"title": f"Payday {idx + 1}", "cadence": "MID_MONTH", "scheduledDate": d, "payDate": d},
        )["id"]
        api.call("POST", f"/paydays/{p_id}/incomes", {"amount": str(3000 + idx * 50), "source": "SALARY", "receivedAt": d})
        bill = api.call("POST", f"/paydays/{p_id}/items", {"name": f"Bill {idx + 1}", "fullAmount": str(1000 + idx * 20)})
        api.call("PUT", f"/items/{bill['id']}/done", {"isDone": True, "expectedRevision": bill["revision"]})
        api.call("POST", f"/paydays/{p_id}/finish")

    # Current open payday
    pid = api.call(
        "POST",
        "/paydays",
        {"title": "Phase4 payday", "cadence": "MID_MONTH", "scheduledDate": f"{year}-01-15", "payDate": f"{year}-01-15"},
    )["id"]
    api.call("POST", f"/paydays/{pid}/incomes", {"amount": "5000", "source": "SALARY", "receivedAt": f"{year}-01-15"})
    elec_bill = api.call("POST", f"/paydays/{pid}/items", {"name": "Electricity bill", "fullAmount": "250"})
    api.call(
        "POST",
        f"/items/{elec_bill['id']}/pay",
        {
            "actualAmount": 25000,
            "expectedRevision": elec_bill["revision"],
            "recordTransaction": True,
            "txType": "EXPENSE",
            "paymentMethod": "GCash",
            "quantity": "142.75",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-11-01",
            "billingPeriodEnd": f"{prev}-11-30",
            "occurredOn": today.isoformat(),
        },
    )

    # Prior historical budget (not active)
    prior_budget = api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "Prior budget",
            "amount": 300000,
            "startDate": f"{prev}-06-01",
            "endDate": f"{prev}-06-30",
        },
    )

    # Active Spending budget
    budget = api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "Phase4 budget",
            "amount": 500000,
            "startDate": (today - timedelta(days=2)).isoformat(),
            "endDate": (today + timedelta(days=12)).isoformat(),
        },
    )

    # Historical-budget expense (outside active budget) with untouched note + destinations + measurement
    hist_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 18000,
            "category": "Electricity",
            "merchant": "Old Utility",
            "note": "Keep untouched memo",
            "destinationId": dest_wallet,
            "toDestinationId": dest_savings,
            "paymentMethod": "GCash",
            "quantity": "95.5",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-06-01",
            "billingPeriodEnd": f"{prev}-06-30",
            "budgetId": prior_budget["id"],
            "occurredOn": f"{prev}-06-15",
        },
    )

    # 3+ distinct measured Electricity periods (Aug, Oct, Dec) with Sep gap + multi-month excluded
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 18000,
            "category": "Electricity",
            "merchant": "Meralco Aug",
            "quantity": "120.0",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-08-01",
            "billingPeriodEnd": f"{prev}-08-31",
            "occurredOn": f"{prev}-08-20",
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 21000,
            "category": "Electricity",
            "merchant": "Meralco Oct",
            "quantity": "150.0",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-10-01",
            "billingPeriodEnd": f"{prev}-10-31",
            "occurredOn": f"{prev}-10-20",
        },
    )
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 40000,
            "category": "Electricity",
            "merchant": "Meralco MultiMonth",
            "quantity": "300.0",
            "unit": "kWh",
            "billingPeriodStart": f"{prev}-07-01",
            "billingPeriodEnd": f"{prev}-09-15",
            "occurredOn": f"{prev}-09-20",
        },
    )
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
    # Cost-only Electricity entry
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 5000,
            "category": "Electricity",
            "merchant": "Meralco Service Fee",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )

    # Water explicit zero (0 -> "0" m³)
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 5000,
            "category": "Water",
            "merchant": "Maynilad Zero",
            "quantity": "0.000",
            "unit": "m³",
            "billingPeriodStart": f"{prev}-12-01",
            "billingPeriodEnd": f"{prev}-12-31",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )

    # Pet purchase + larger explicit quantity return -> diverging negative net (-0.625 kg)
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

    # Financial refund (no measurement)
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

    # Mixed currency (USD) entry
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
            "occurredOn": today.isoformat(),
        },
    )

    return {
        "payday": pid,
        "elecBillItem": elec_bill["id"],
        "budget": budget["id"],
        "priorBudget": prior_budget["id"],
        "destWallet": dest_wallet,
        "destSavings": dest_savings,
        "histTx": hist_tx["id"],
        "usdTx": usd_tx["id"],
    }


def seed_user_b(api):
    today = date.today()
    api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "UserB Budget",
            "amount": 200000,
            "startDate": (today - timedelta(days=2)).isoformat(),
            "endDate": (today + timedelta(days=12)).isoformat(),
        },
    )
    b_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 99900,
            "category": "Food",
            "merchant": "UserB Secret",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    return {"userBTx": b_tx["id"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", type=Path)
    parser.add_argument("export", type=Path)
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", args.port))
        port = sock.getsockname()[1]
    root = Path(tempfile.mkdtemp(prefix="kinsena-phase4-runtime-"))
    print(root, flush=True)
    admin_password = secrets.token_hex(12)
    pass_a = secrets.token_hex(12)
    pass_b = secrets.token_hex(12)
    admin_file = root / "bootstrap"
    admin_file.write_text(admin_password)
    env = dict(
        os.environ,
        HOST="127.0.0.1",
        PORT=str(port),
        DB_PATH=str(root / "db.sqlite"),
        STATIC_DIR=str(args.export.resolve(strict=True)),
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
            api.call("POST", "/users", {"username": "phase4a", "password": pass_a, "role": "user"})
            api.call("POST", "/users", {"username": "phase4b", "password": pass_b, "role": "user"})

            api.sign_in("phase4a", pass_a)
            ids_a = seed_user_a(api)
            (root / "seed-a.json").write_text(json.dumps(snapshot(api), indent=2) + "\n")

            api.sign_in("phase4b", pass_b)
            ids_b = seed_user_b(api)
            (root / "seed-b.json").write_text(json.dumps(snapshot(api), indent=2) + "\n")

            (root / "connection.json").write_text(
                json.dumps(
                    {
                        "base": base,
                        "username": "phase4a",
                        "password": pass_a,
                        "usernameB": "phase4b",
                        "passwordB": pass_b,
                        "adminPassword": admin_password,
                        "ids": ids_a,
                        "idsB": ids_b,
                    }
                )
            )
            print(f"Synthetic Phase 4 fixture ready on {base}", flush=True)
            server.wait()
        finally:
            server.terminate()


if __name__ == "__main__":
    main()
