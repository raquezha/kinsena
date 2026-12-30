"""Start a disposable loopback server and seed a Phase 2 Linux acceptance workspace."""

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
    }


def seed(api):
    today = date.today()
    year = today.year
    prev = year - 1

    # Prior year closed payday for history sanity
    prior_id = api.call(
        "POST",
        "/paydays",
        {"title": "Prior closed", "cadence": "OTHER", "scheduledDate": f"{prev}-05-15", "payDate": f"{prev}-05-15"},
    )["id"]
    api.call("POST", f"/paydays/{prior_id}/incomes", {"amount": "1500", "source": "SALARY", "receivedAt": f"{prev}-05-15"})
    prior_bill = api.call("POST", f"/paydays/{prior_id}/items", {"name": "Prior bill", "fullAmount": "500"})
    api.call("PUT", f"/items/{prior_bill['id']}/done", {"isDone": True, "expectedRevision": prior_bill["revision"]})
    api.call("POST", f"/paydays/{prior_id}/finish")

    # Current open payday for Phase 2 acceptance gate
    pid = api.call(
        "POST",
        "/paydays",
        {"title": "Phase2 payday", "cadence": "MID_MONTH", "scheduledDate": f"{year}-01-15", "payDate": f"{year}-01-15"},
    )["id"]
    api.call("POST", f"/paydays/{pid}/incomes", {"amount": "5000", "source": "SALARY", "receivedAt": f"{year}-01-15"})

    init_bill = api.call("POST", f"/paydays/{pid}/items", {"name": "Initial rent", "fullAmount": "500"})
    api.call("PUT", f"/items/{init_bill['id']}/done", {"isDone": True, "expectedRevision": init_bill["revision"]})

    one_tap = api.call("POST", f"/paydays/{pid}/items", {"name": "Water bill", "fullAmount": "25"})
    link_keep = api.call("POST", f"/paydays/{pid}/items", {"name": "Coffee link", "fullAmount": "120"})
    link_excl = api.call("POST", f"/paydays/{pid}/items", {"name": "Lunch exclude", "fullAmount": "80"})
    detach_reuse = api.call("POST", f"/paydays/{pid}/items", {"name": "Internet reuse", "fullAmount": "50"})
    stale_link = api.call("POST", f"/paydays/{pid}/items", {"name": "Snack stale", "fullAmount": "40"})

    # Active Spending budget
    budget = api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "Phase2 budget",
            "amount": 50000,
            "startDate": (today - timedelta(days=2)).isoformat(),
            "endDate": (today + timedelta(days=12)).isoformat(),
        },
    )

    # Standalone budgeted expenses for linking & stale revision tests
    keep_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 12000,
            "category": "Food",
            "merchant": "Keep Coffee",
            "paymentMethod": "Visa",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    excl_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 8000,
            "category": "Food",
            "merchant": "Exclude Lunch",
            "paymentMethod": "Debit",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )
    stale_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 4000,
            "category": "Food",
            "merchant": "Stale Snack",
            "paymentMethod": "Cash",
            "autoBudget": True,
            "occurredOn": today.isoformat(),
        },
    )

    return {
        "priorPayday": prior_id,
        "payday": pid,
        "oneTapItem": one_tap["id"],
        "linkKeepItem": link_keep["id"],
        "linkExcludeItem": link_excl["id"],
        "detachReuseItem": detach_reuse["id"],
        "staleLinkItem": stale_link["id"],
        "budget": budget["id"],
        "keepTx": keep_tx["id"],
        "excludeTx": excl_tx["id"],
        "staleTx": stale_tx["id"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", type=Path)
    parser.add_argument("export", type=Path)
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", args.port))
        port = sock.getsockname()[1]
    root = Path(tempfile.mkdtemp(prefix="kinsena-phase2-runtime-"))
    print(root, flush=True)
    admin_password, password = secrets.token_hex(12), secrets.token_hex(12)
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
            api.call(
                "POST", "/users", {"username": "phase2", "password": password, "role": "user"}
            )
            api.sign_in("phase2", password)
            ids = seed(api)
            (root / "seed.json").write_text(json.dumps(snapshot(api), indent=2) + "\n")
            (root / "connection.json").write_text(
                json.dumps(
                    {
                        "base": base,
                        "username": "phase2",
                        "password": password,
                        "adminPassword": admin_password,
                        "ids": ids,
                    }
                )
            )
            print(f"Synthetic Phase 2 fixture ready on {base}", flush=True)
            server.wait()
        finally:
            server.terminate()


if __name__ == "__main__":
    main()
