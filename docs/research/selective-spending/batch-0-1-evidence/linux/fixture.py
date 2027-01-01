"""Disposable loopback server + pre-0022 SQLite fixture for Batch 0 & 1 Linux acceptance."""

from datetime import date
import json
import os
from pathlib import Path
import sqlite3
import socket
import subprocess
import tempfile
import time
from urllib.error import HTTPError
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


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Server:
    def __init__(self, binary, web_dir, data_dir, log_path, port=None):
        self.binary = str(binary)
        self.web_dir = str(web_dir)
        self.data_dir = Path(data_dir)
        self.log_path = Path(log_path)
        self.port = port or free_port()
        self.base = f"http://127.0.0.1:{self.port}"
        self.admin_file = self.data_dir / "bootstrap"
        if not self.admin_file.exists():
            self.admin_file.write_text("admin-bootstrap-pass-123")
        self.proc = None
        self.log_file = None

    def start(self):
        env = dict(
            os.environ,
            HOST="127.0.0.1",
            PORT=str(self.port),
            DB_PATH=str(self.data_dir / "db.sqlite"),
            STATIC_DIR=self.web_dir,
            KINSENA_PASSWORD_FILE=str(self.admin_file),
        )
        self.log_file = self.log_path.open("a")
        self.proc = subprocess.Popen(
            [self.binary], env=env, stdout=self.log_file, stderr=self.log_file
        )
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                raise RuntimeError(f"Server exited early ({self.proc.returncode}); see {self.log_path}")
            try:
                with urlopen(self.base + "/api/v1/health", timeout=1) as r:
                    if r.status == 200:
                        return
            except Exception:
                time.sleep(0.1)
        raise RuntimeError(f"Server failed to start on {self.base}")

    def stop(self):
        if self.proc is not None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=5)
            self.proc = None
        if self.log_file is not None:
            self.log_file.close()
            self.log_file = None


def build_pre_0022_user_db(user_db_path: Path):
    """Downgrade a freshly initialized user DB to pre-0022 (v21) and populate legacy rows."""
    today = date.today()
    month_start = today.replace(day=1).isoformat()
    next_month = (today.replace(day=28) + __import__("datetime").timedelta(days=4)).replace(day=1)
    month_end = (next_month - __import__("datetime").timedelta(days=1)).isoformat()

    conn = sqlite3.connect(str(user_db_path))
    conn.executescript(
        f"""
        PRAGMA foreign_keys = OFF;
        DROP TABLE IF EXISTS spending_budgets_v21;
        CREATE TABLE spending_budgets_v21 (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            amount INTEGER NOT NULL CHECK (amount >= 0),
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            payday_id INTEGER REFERENCES paydays(id) ON DELETE SET NULL,
            CHECK (start_date <= end_date)
        );
        DROP TABLE spending_budgets;
        ALTER TABLE spending_budgets_v21 RENAME TO spending_budgets;
        DELETE FROM schema_migrations WHERE id = 22;

        UPDATE settings SET currency = 'PHP', spending_enabled = 1 WHERE id = 1;

        INSERT INTO spending_budgets (id, name, amount, start_date, end_date, created_at, payday_id)
        VALUES (1, 'Legacy Mixed Budget', 1000000, '{month_start}', '{month_end}', 1700000000000, NULL);

        INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, payment_method, source, occurred_on, revision, created_at, updated_at)
        VALUES (10, 'EXPENSE', 50000, 'PHP', 1, 'Food', 'Legacy Groceries', 'historical php', 'Cash', 'MANUAL', '{today.isoformat()}', 3, 1700000001000, 1700000002000);

        INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, payment_method, source, occurred_on, revision, created_at, updated_at)
        VALUES (11, 'EXPENSE', 1999, 'USD', 1, 'Bills', 'Legacy Cloud', 'historical usd', 'Card', 'MANUAL', '{today.isoformat()}', 1, 1700000003000, 1700000004000);

        INSERT INTO transactions (id, type, amount, currency, budget_id, category, merchant, note, source, occurred_on, revision, created_at, updated_at, deleted_at)
        VALUES (12, 'REFUND', 500, 'PHP', 1, 'Food', 'Deleted refund', '', 'MANUAL', '{today.isoformat()}', 0, 1700000005000, 1700000005000, 1700000006000);

        INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, created_at)
        VALUES (1, 'Current Payday', 'MID_MONTH', '{today.isoformat()}', '{today.isoformat()}', 0, 1700000007000);
        INSERT INTO payday_incomes (id, payday_id, amount, source, received_at, created_at)
        VALUES (1, 1, 500000, 'SALARY', '{today.isoformat()}', 1700000007000);
        INSERT INTO route_items (id, payday_id, name, full_amount, chosen_amount, decision, is_done, sort_order, revision)
        VALUES (1, 1, 'Internet Bill', 150000, 150000, 'FULL', 0, 0, 0);

        PRAGMA foreign_keys = ON;
        """
    )
    integrity = conn.execute("PRAGMA integrity_check;").fetchone()[0]
    assert integrity == "ok", integrity
    fk = conn.execute("PRAGMA foreign_key_check;").fetchall()
    assert not fk, fk
    ver = conn.execute("SELECT MAX(id) FROM schema_migrations;").fetchone()[0]
    assert ver == 21, f"Expected pre-0022 v21, got {ver}"
    cols = [r[1] for r in conn.execute("PRAGMA table_info(spending_budgets);").fetchall()]
    assert "currency" not in cols, f"Expected no currency col in v21, got {cols}"
    conn.close()


def setup_pre_0022_fixture(server_bin, web_dir, work_dir: Path, username="acceptuser", password="accept-password-123"):
    """Initialize server, create user, downgrade user DB to pre-0022, and restart server to run migration 0022."""
    data_dir = work_dir / "data"
    data_dir.mkdir(parents=True, exist_ok=True)
    log_path = work_dir / "backend.log"
    srv = Server(server_bin, web_dir, data_dir, log_path)
    srv.start()
    api = API(srv.base)
    api.sign_in("admin", "admin-bootstrap-pass-123")
    created = api.call(
        "POST",
        "/users",
        {"username": username, "password": password, "role": "user"},
    )
    user_id = created["id"]
    api.sign_in(username, password)
    # Trigger user DB creation
    api.call("GET", "/settings")
    srv.stop()

    candidates = list(data_dir.rglob(f"*u_{user_id}*.db")) + list(data_dir.rglob(f"*{user_id}*.db"))
    user_db = candidates[0] if candidates else (data_dir / "users" / f"u_{user_id}.db")
    assert user_db.exists(), f"Missing user DB under {data_dir}: {list(data_dir.rglob('*.db'))}"
    build_pre_0022_user_db(user_db)

    # Restart server: triggers migration 0022 on first user DB access
    srv.start()
    api.sign_in(username, password)
    budgets = api.call("GET", "/spending/budgets")
    assert len(budgets) == 1
    assert budgets[0]["currency"] is None, budgets[0]
    assert budgets[0]["currencyStatus"] == "LEGACY_UNKNOWN", budgets[0]
    assert budgets[0]["netSpent"] is None, budgets[0]
    assert budgets[0]["remaining"] is None, budgets[0]

    # Verify DB integrity and historical row preservation
    conn = sqlite3.connect(str(user_db))
    assert conn.execute("PRAGMA integrity_check;").fetchone()[0] == "ok"
    assert not conn.execute("PRAGMA foreign_key_check;").fetchall()
    assert conn.execute("SELECT MAX(id) FROM schema_migrations;").fetchone()[0] == 22
    row10 = conn.execute(
        "SELECT amount, currency, budget_id, revision, created_at, updated_at FROM transactions WHERE id = 10"
    ).fetchone()
    assert row10 == (50000, "PHP", 1, 3, 1700000001000, 1700000002000), row10
    conn.close()

    return srv, api, user_db
