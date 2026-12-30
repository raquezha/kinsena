"""Start a disposable loopback server and seed a canonical Phase 1 workspace."""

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
    def payday(title, when, amount, bill=None, finish=True, cadence="OTHER"):
        pid = api.call(
            "POST",
            "/paydays",
            {"title": title, "cadence": cadence, "scheduledDate": when, "payDate": when},
        )["id"]
        api.call(
            "POST",
            f"/paydays/{pid}/incomes",
            {"amount": str(amount), "source": "SALARY", "receivedAt": when},
        )
        if bill is not None:
            item = api.call(
                "POST",
                f"/paydays/{pid}/items",
                {"name": title + " bill", "fullAmount": str(bill)},
            )
            api.call(
                "PUT",
                f"/items/{item['id']}/done",
                {"isDone": True, "expectedRevision": item["revision"]},
            )
        if finish:
            api.call("POST", f"/paydays/{pid}/finish")
        return pid

    prev = date.today().year - 1
    placeholders = {
        "priorIncomeOnly": payday("Fixture prior income only", f"{prev}-01-15", 1500),
        "zeroFree": payday("Fixture zero free", f"{prev}-02-15", 1000, 1000),
        "negativeFree": payday("Fixture negative free", f"{prev}-03-15", 1000, 1200),
        "unknownPlan": payday("Fixture unknown plan", f"{prev}-04-15", 2000, finish=False),
    }
    api.call(
        "POST",
        f"/paydays/{placeholders['unknownPlan']}/items",
        {"name": "Fixture varying amount"},
    )
    year = prev + 1
    placeholders["lifecycle"] = payday(
        "Fixture lifecycle", f"{year}-01-15", 3000, 500, finish=False, cadence="MID_MONTH"
    )
    placeholders["installmentTemplate"] = api.call(
        "POST",
        "/defaults",
        {
            "name": "Fixture installment",
            "defaultAmount": "100",
            "fundFrom": "BEFORE_DUE",
            "dueDay": 15,
            "installmentCount": 3,
            "installmentsCompleted": 0,
            "installmentPerPayday": True,
            "applyToOpen": True,
        },
    )["id"]
    placeholders["ordinaryItem"] = api.call(
        "POST",
        f"/paydays/{placeholders['lifecycle']}/items",
        {"name": "Fixture ordinary", "fullAmount": "25"},
    )["id"]
    placeholders["disabledPayday"] = payday(
        "Fixture disabled", f"{year}-02-15", 1000, finish=False
    )
    placeholders["disabledOrdinaryItem"] = api.call(
        "POST",
        f"/paydays/{placeholders['disabledPayday']}/items",
        {"name": "Fixture disabled check", "fullAmount": "15"},
    )["id"]
    for label, amount in (("Fixture Cash", 100000), ("Fixture Credit", 0)):
        placeholders[label] = api.call(
            "POST",
            "/destinations",
            {"name": label, "kind": "ACCOUNT", "openingBalance": amount},
        )["id"]
    today = date.today()
    placeholders["budget"] = api.call(
        "POST",
        "/spending/budgets",
        {
            "name": "Fixture budget",
            "amount": 50000,
            "startDate": today.isoformat(),
            "endDate": (today + timedelta(days=14)).isoformat(),
        },
    )["id"]
    rows = {r["id"]: r for r in api.call("GET", "/history/summary")["paydays"]}
    assert rows[placeholders["priorIncomeOnly"]]["routingStatus"] == "INCOME_ONLY"
    assert [rows[placeholders[key]]["free"] for key in ("zeroFree", "negativeFree")] == [
        0,
        -20000,
    ]
    lifecycle_detail = api.call("GET", f"/paydays/{placeholders['lifecycle']}")
    assert any(
        i["name"] == "Fixture installment" for i in lifecycle_detail["items"]
    ), lifecycle_detail["items"]
    return placeholders


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", type=Path)
    parser.add_argument("export", type=Path)
    parser.add_argument("--port", type=int, default=0)
    args = parser.parse_args()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", args.port))
        port = sock.getsockname()[1]
    root = Path(tempfile.mkdtemp(prefix="kinsena-phase1-runtime-"))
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
                "POST", "/users", {"username": "phase1", "password": password, "role": "user"}
            )
            api.sign_in("phase1", password)
            ids = seed(api)
            (root / "seed.json").write_text(json.dumps(snapshot(api), indent=2) + "\n")
            (root / "connection.json").write_text(
                json.dumps(
                    {
                        "base": base,
                        "username": "phase1",
                        "password": password,
                        "adminPassword": admin_password,
                        "ids": ids,
                    }
                )
            )
            print(f"Synthetic fixture ready on {base}", flush=True)
            server.wait()
        finally:
            server.terminate()


if __name__ == "__main__":
    main()
