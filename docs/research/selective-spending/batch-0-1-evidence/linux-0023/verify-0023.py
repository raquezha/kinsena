"""Authenticated runtime verification for migration 0023_payday_currency & cross-currency variance isolation."""

from datetime import date
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

ROOT = Path("/home/raquezha/RQZ/personal/kinsena")
sys.path.insert(0, str(ROOT / "docs/research/selective-spending/batch-0-1-evidence/linux"))

from fixture import API, Server  # noqa: E402

EVIDENCE_0023 = ROOT / "docs/research/selective-spending/batch-0-1-evidence/linux-0023"
SERVER_BIN = ROOT / "backend/target/debug/kinsena-server"
RUNE_BIN = ROOT / "desktop-rune/target/debug/kinsena-rune"
WEB_DIR = ROOT / "web/out"


def setup_pre_0022_0023_fixture(work_dir: Path, username="acceptuser", password="accept-password-123"):
    data_dir = work_dir / "data"
    data_dir.mkdir(parents=True, exist_ok=True)
    srv = Server(SERVER_BIN, WEB_DIR, data_dir, work_dir / "backend.log")
    srv.start()
    api = API(srv.base)
    api.sign_in("admin", "admin-bootstrap-pass-123")
    created = api.call("POST", "/users", {"username": username, "password": password, "role": "user"})
    user_id = created["id"]
    api.sign_in(username, password)
    api.call("GET", "/settings")
    srv.stop()

    candidates = list(data_dir.rglob(f"*u_{user_id}*.db")) + list(data_dir.rglob(f"*{user_id}*.db"))
    user_db = candidates[0]
    today = date.today()
    month_start = today.replace(day=1).isoformat()
    next_month = (today.replace(day=28) + __import__("datetime").timedelta(days=4)).replace(day=1)
    month_end = (next_month - __import__("datetime").timedelta(days=1)).isoformat()

    conn = sqlite3.connect(str(user_db))
    conn.executescript(
        f"""
        PRAGMA foreign_keys = OFF;
        CREATE TABLE spending_budgets_v21 (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
            amount INTEGER NOT NULL CHECK (amount >= 0), start_date TEXT NOT NULL,
            end_date TEXT NOT NULL, created_at INTEGER NOT NULL,
            payday_id INTEGER REFERENCES paydays(id) ON DELETE SET NULL,
            CHECK (start_date <= end_date)
        );
        DROP TABLE spending_budgets;
        ALTER TABLE spending_budgets_v21 RENAME TO spending_budgets;
        CREATE TABLE paydays_v21 (
            id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, title TEXT NOT NULL,
            cadence TEXT NOT NULL, scheduled_date TEXT NOT NULL, pay_date TEXT NOT NULL,
            expected_amount INTEGER, received_amount INTEGER, received_at TEXT,
            note TEXT, is_closed INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL
        );
        DROP TABLE paydays;
        ALTER TABLE paydays_v21 RENAME TO paydays;
        DELETE FROM schema_migrations WHERE id IN (22, 23);
        UPDATE settings SET currency = 'PHP', spending_enabled = 1 WHERE id = 1;
        INSERT INTO spending_budgets (id, name, amount, start_date, end_date, created_at, payday_id)
        VALUES (1, 'Legacy Mixed Budget', 1000000, '{month_start}', '{month_end}', 1700000000000, NULL);
        INSERT INTO paydays (id, title, cadence, scheduled_date, pay_date, is_closed, created_at)
        VALUES (1, 'Legacy Payday', 'MID_MONTH', '{today.isoformat()}', '{today.isoformat()}', 0, 1700000007000);
        PRAGMA foreign_keys = ON;
        """
    )
    assert conn.execute("SELECT MAX(id) FROM schema_migrations;").fetchone()[0] == 21
    conn.close()

    srv.start()
    api.sign_in(username, password)
    conn = sqlite3.connect(str(user_db))
    assert conn.execute("SELECT MAX(id) FROM schema_migrations;").fetchone()[0] == 23
    assert conn.execute("SELECT currency FROM spending_budgets WHERE id = 1;").fetchone()[0] is None
    assert conn.execute("SELECT currency FROM paydays WHERE id = 1;").fetchone()[0] is None
    conn.close()
    return srv, api, user_db


def run_web_recap_check(base_url, username, password, output_png: Path):
    script = f"""
const {{ chromium }} = require("/home/raquezha/RQZ/personal/kinsena/node_modules/playwright/index.js");
(async () => {{
  const browser = await chromium.launch();
  const page = await browser.newPage({{ viewport: {{ width: 1440, height: 1000 }}, reducedMotion: "reduce" }});
  await page.goto("{base_url}/login");
  await page.locator('[autocomplete="username"]').fill("{username}");
  await page.locator('[autocomplete="current-password"]').fill("{password}");
  await page.getByRole("button", {{ name: "Sign in", exact: true }}).click();
  await page.waitForURL((u) => u.pathname.replace(/\\/$/, "") === "");
  await page.goto("{base_url}/spending");
  // Select the Aug 1 - Aug 31 USD budget
  const select = page.locator("select").first();
  const opts = await select.locator("option").allTextContents();
  const idx = opts.findIndex((t) => t.includes("Aug"));
  if (idx >= 0) {{
    const val = await select.locator("option").nth(idx).getAttribute("value");
    await select.selectOption(val);
  }}
  await page.getByRole("button", {{ name: "Recap", exact: true }}).click();
  await page.getByText("Currency mismatch").first().waitFor();
  await page.screenshot({{ path: "{output_png}", animations: "disabled" }});
  await browser.close();
}})().catch((e) => {{ console.error(e); process.exit(1); }});
"""
    subprocess.run(["node", "-e", script], check=True)


def main():
    EVIDENCE_0023.mkdir(parents=True, exist_ok=True)
    (EVIDENCE_0023 / "logs").mkdir(exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="kinsena-0023-") as tmp:
        tmp_path = Path(tmp)
        srv, api, user_db = setup_pre_0022_0023_fixture(tmp_path)
        try:
            # Verify existing budget confirmation workflow + restart persistence
            api.call("POST", "/spending/budgets/1/confirm-currency", {"currency": "PHP"})
            srv.stop()
            srv.start()
            api.sign_in("acceptuser", "accept-password-123")
            budgets = api.call("GET", "/spending/budgets")
            assert budgets[0]["currency"] == "PHP", budgets[0]

            # Delete legacy budget 1 after confirming persistence so active budget on /spending is the USD budget
            api.call("DELETE", "/spending/budgets/1")

            # Create PHP-planned Payday (300,000 centavos)
            today_iso = date.today().isoformat()
            month_start = date.today().replace(day=1).isoformat()
            next_month = (date.today().replace(day=28) + __import__("datetime").timedelta(days=4)).replace(day=1)
            month_end = (next_month - __import__("datetime").timedelta(days=1)).isoformat()

            api.call("PATCH", "/settings", {"currency": "PHP"})
            pid = api.call(
                "POST",
                "/paydays",
                {
                    "title": "PHP Planned Payday",
                    "cadence": "MONTH_END",
                    "scheduledDate": today_iso,
                    "payDate": today_iso,
                },
            )["id"]
            api.call("POST", f"/paydays/{pid}/incomes", {"amount": "5000", "source": "SALARY", "receivedAt": today_iso})
            item = api.call("POST", f"/paydays/{pid}/items", {"name": "PHP Planned Bill", "fullAmount": "3000"})

            # Switch settings to USD, create USD budget linked to PHP payday, pay with USD $50.00
            api.call("PATCH", "/settings", {"currency": "USD"})
            usd_budget = api.call(
                "POST",
                "/spending/budgets",
                {
                    "paydayId": pid,
                    "name": "USD Budget on PHP Payday",
                    "amount": 50000,
                    "currency": "USD",
                    "startDate": month_start,
                    "endDate": month_end,
                },
            )
            api.call(
                "POST",
                f"/items/{item['id']}/pay",
                {
                    "actualAmount": 5000,
                    "expectedRevision": item["revision"],
                    "recordTransaction": True,
                    "txType": "EXPENSE",
                    "occurredOn": today_iso,
                },
            )
            recap = api.call("GET", f"/spending/budgets/{usd_budget['id']}/recap")
            pv = recap["paydayVariance"]
            assert pv["paydayCurrency"] == "PHP", pv
            assert pv["plannedTotal"] is None, pv
            assert pv["actualTotal"] is None, pv
            assert pv["variance"] is None, pv
            assert pv["mismatchedCurrencyCount"] == 1, pv
            assert pv["bills"][0]["isCurrencyMismatch"] is True, pv
            assert pv["bills"][0]["variance"] is None, pv

            # Verify Web Playwright Recap shows Currency mismatch & unavailable variance
            run_web_recap_check(
                srv.base,
                "acceptuser",
                "accept-password-123",
                EVIDENCE_0023 / "web-cross-currency-recap-unavailable.png",
            )

            # Verify Rune Xvfb Recap shows Currency mismatch & unavailable variance
            subprocess.run(
                [
                    "xvfb-run", "-a", "-s", "-screen 0 1440x900x24",
                    "python3", str(EVIDENCE_0023 / "rune_runtime_0023.py"),
                    str(RUNE_BIN), srv.base, "acceptuser", "accept-password-123",
                    str(EVIDENCE_0023 / "rune-cross-currency-recap-unavailable.png"),
                ],
                check=True,
            )

            (EVIDENCE_0023 / "api-verification-0023.json").write_text(
                json.dumps({"paydayVariance": pv, "budgetCurrencyConfirmedPersisted": True}, indent=2)
            )
        finally:
            srv.stop()
        (EVIDENCE_0023 / "logs/runtime-backend.log").write_text((tmp_path / "backend.log").read_text())

    print("0023 RUNTIME VERIFICATION PASSED")


if __name__ == "__main__":
    main()
