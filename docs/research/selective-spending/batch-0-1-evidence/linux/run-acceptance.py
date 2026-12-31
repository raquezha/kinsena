"""Run full Batch 0 & 1 Linux acceptance suite (pre-0022 DB, Web Playwright, Rune Xvfb, and targeted financial verification)."""

from datetime import date
import json
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from fixture import setup_pre_0022_fixture

ROOT = Path("/home/raquezha/RQZ/personal/kinsena")
EVIDENCE = ROOT / "docs/research/selective-spending/batch-0-1-evidence/linux"
SERVER_BIN = ROOT / "backend/target/debug/kinsena-server"
RUNE_BIN = ROOT / "desktop-rune/target/debug/kinsena-rune"
WEB_DIR = ROOT / "web/out"


def verify_pre_confirmation_and_api(api, user_db):
    today = date.today().isoformat()
    results = {}

    # 1. Ordinary Payday still works before legacy budget confirmation
    item_done = api.call("PUT", "/items/1/done", {"isDone": True, "expectedRevision": 0})
    assert item_done["isDone"] is True, item_done
    results["ordinary_payday_before_confirm"] = True

    # 2. Independent expense recording works before legacy budget confirmation
    indep = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 12000,
            "currency": "PHP",
            "autoBudget": False,
            "category": "Transport",
            "merchant": "Grab",
            "occurredOn": today,
        },
    )
    assert indep["budgetId"] is None, indep
    results["independent_expense_auto_budget_false"] = True

    # Default autoBudget when only LEGACY_UNKNOWN budget exists: records without attaching
    indep_default = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 8000,
            "currency": "PHP",
            "category": "Food",
            "merchant": "Bakery",
            "occurredOn": today,
        },
    )
    assert indep_default["budgetId"] is None, indep_default
    results["independent_expense_when_only_legacy_budget"] = True

    # 3. Explicitly attaching to unconfirmed legacy budget (id=1) is rejected
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 5000,
            "currency": "PHP",
            "budgetId": 1,
            "category": "Food",
            "merchant": "Blocked",
            "occurredOn": today,
        },
        status=400,
    )
    results["reject_attach_to_unconfirmed_legacy_budget"] = True

    # Verify DB integrity
    conn = sqlite3.connect(str(user_db))
    assert conn.execute("PRAGMA integrity_check;").fetchone()[0] == "ok"
    conn.close()
    return results


def verify_post_confirmation_api(api, user_db):
    today = date.today().isoformat()
    results = {}

    # 1. Confirm persistence after backend restart
    budgets = api.call("GET", "/spending/budgets")
    assert budgets[0]["currency"] == "PHP", budgets[0]
    assert budgets[0]["currencyStatus"] == "CONFIRMED", budgets[0]
    assert budgets[0]["netSpent"] == 50000, budgets[0]
    assert budgets[0]["mismatchedCurrencyCount"] == 1, budgets[0]
    results["confirmed_persisted_after_restart"] = True

    # 2. Mixed currencies: USD expense does not auto-match PHP budget, and explicit attach to PHP budget is rejected
    usd_tx = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 1250,
            "currency": "USD",
            "category": "Software",
            "merchant": "Domain Renewal",
            "occurredOn": today,
        },
    )
    assert usd_tx["budgetId"] is None, usd_tx
    assert usd_tx["currency"] == "USD", usd_tx
    api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 1250,
            "currency": "USD",
            "budgetId": 1,
            "category": "Software",
            "merchant": "Blocked USD",
            "occurredOn": today,
        },
        status=400,
    )
    results["mixed_currency_isolation"] = True

    # 3. Budget exclusion: autoBudget=false on PHP expense excludes from active PHP budget
    excl = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 25000,
            "currency": "PHP",
            "autoBudget": False,
            "category": "Shopping",
            "merchant": "Excluded PHP",
            "occurredOn": today,
        },
    )
    assert excl["budgetId"] is None, excl
    results["auto_budget_opt_out"] = True

    # 4. Auto-matched PHP expense + edit preserving budgetId + rejecting currency change
    matched = api.call(
        "POST",
        "/transactions",
        {
            "type": "EXPENSE",
            "amount": 30000,
            "currency": "PHP",
            "category": "Food",
            "merchant": "Market",
            "occurredOn": today,
        },
    )
    assert matched["budgetId"] == 1, matched
    edited = api.call(
        "PUT",
        f"/transactions/{matched['id']}",
        {
            "type": "EXPENSE",
            "amount": 35000,
            "category": "Food",
            "merchant": "Market",
            "note": "updated note",
            "occurredOn": today,
            "expectedRevision": matched["revision"],
        },
    )
    assert edited["budgetId"] == 1, edited
    assert edited["amount"] == 35000, edited
    api.call(
        "PUT",
        f"/transactions/{edited['id']}",
        {
            "type": "EXPENSE",
            "amount": 35000,
            "currency": "USD",
            "category": "Food",
            "merchant": "Market",
            "occurredOn": today,
            "expectedRevision": edited["revision"],
        },
        status=400,
    )
    results["expense_edit_preserves_budget_and_blocks_currency_change"] = True

    # 5. Refunds: never auto-match; explicit budgetId refund reduces netSpent
    auto_ref = api.call(
        "POST",
        "/transactions",
        {
            "type": "REFUND",
            "amount": 5000,
            "currency": "PHP",
            "category": "Food",
            "merchant": "No Auto Refund",
            "occurredOn": today,
        },
    )
    assert auto_ref["budgetId"] is None, auto_ref
    bud_ref = api.call(
        "POST",
        "/transactions",
        {
            "type": "REFUND",
            "amount": 10000,
            "currency": "PHP",
            "budgetId": 1,
            "category": "Food",
            "merchant": "Budget Refund",
            "occurredOn": today,
        },
    )
    assert bud_ref["budgetId"] == 1, bud_ref
    after_budgets = api.call("GET", "/spending/budgets")
    # 50000 (legacy PHP) + 35000 (edited PHP) - 10000 (PHP refund) = 75000
    assert after_budgets[0]["netSpent"] == 75000, after_budgets[0]
    results["refund_isolation_and_net_spent"] = True

    # 6. Historical transaction preservation check
    conn = sqlite3.connect(str(user_db))
    row10 = conn.execute(
        "SELECT amount, currency, budget_id, revision, created_at, updated_at FROM transactions WHERE id = 10"
    ).fetchone()
    row11 = conn.execute(
        "SELECT amount, currency, budget_id, revision, created_at, updated_at FROM transactions WHERE id = 11"
    ).fetchone()
    assert row10 == (50000, "PHP", 1, 3, 1700000001000, 1700000002000), row10
    assert row11 == (1999, "USD", 1, 1, 1700000003000, 1700000004000), row11
    conn.close()
    results["historical_transactions_preserved"] = True

    return results


def verify_targeted_payday_variance(api):
    """Reproduce: Payday planned in PHP, associated with a USD budget, and a USD actual expense."""
    # Ensure workspace is PHP when planning the Payday
    api.call("PATCH", "/settings", {"currency": "PHP"})
    pid = api.call(
        "POST",
        "/paydays",
        {
            "title": "PHP Planned Payday",
            "cadence": "MONTH_END",
            "scheduledDate": "2026-08-30",
            "payDate": "2026-08-30",
        },
    )["id"]
    api.call("POST", f"/paydays/{pid}/incomes", {"amount": "5000", "source": "SALARY", "receivedAt": "2026-08-30"})
    item = api.call(
        "POST",
        f"/paydays/{pid}/items",
        {"name": "PHP Planned Bill", "fullAmount": "3000"},  # 300,000 PHP centavos
    )
    # Switch workspace currency to USD and create a USD budget linked to that Payday
    api.call("PATCH", "/settings", {"currency": "USD"})
    usd_budget = api.call(
        "POST",
        "/spending/budgets",
        {
            "paydayId": pid,
            "name": "USD Budget on PHP Payday",
            "amount": 50000,
            "currency": "USD",
            "startDate": "2026-08-01",
            "endDate": "2026-08-31",
        },
    )
    # Pay the bill with a USD actual expense ($50.00 = 5,000 cents)
    api.call(
        "POST",
        f"/items/{item['id']}/pay",
        {
            "actualAmount": 5000,
            "expectedRevision": item["revision"],
            "recordTransaction": True,
            "txType": "EXPENSE",
            "occurredOn": "2026-08-15",
        },
    )
    recap = api.call("GET", f"/spending/budgets/{usd_budget['id']}/recap")
    # Restore workspace currency to PHP
    api.call("PATCH", "/settings", {"currency": "PHP"})
    return {
        "scenario": "Payday planned in PHP (300000 centavos) linked to USD budget (currency='USD') with USD actual expense (5000 cents)",
        "paydayVariance": recap["paydayVariance"],
    }


def main():
    (EVIDENCE / "logs").mkdir(parents=True, exist_ok=True)
    web_out = EVIDENCE / "web-run"
    rune_out = EVIDENCE / "rune-run"
    web_out.mkdir(parents=True, exist_ok=True)
    rune_out.mkdir(parents=True, exist_ok=True)

    # --- WEB ACCEPTANCE ---
    with tempfile.TemporaryDirectory(prefix="kinsena-b01-web-") as tmp:
        tmp_path = Path(tmp)
        srv, api, user_db = setup_pre_0022_fixture(SERVER_BIN, WEB_DIR, tmp_path)
        try:
            pre_res = verify_pre_confirmation_and_api(api, user_db)
            subprocess.run(
                ["node", str(EVIDENCE / "web-runtime.cjs"), "phase1", srv.base, "acceptuser", "accept-password-123", str(web_out)],
                check=True,
            )
            # Restart backend to verify persistence across restarts
            srv.stop()
            srv.start()
            api.sign_in("acceptuser", "accept-password-123")
            post_res = verify_post_confirmation_api(api, user_db)
            subprocess.run(
                ["node", str(EVIDENCE / "web-runtime.cjs"), "phase2", srv.base, "acceptuser", "accept-password-123", str(web_out)],
                check=True,
            )
            targeted = verify_targeted_payday_variance(api)
        finally:
            srv.stop()
        (EVIDENCE / "logs/web-backend.log").write_text((tmp_path / "backend.log").read_text())
        (EVIDENCE / "api-verification.json").write_text(
            json.dumps({"preConfirmation": pre_res, "postConfirmation": post_res, "targetedFinancial": targeted}, indent=2)
        )

    # --- RUNE XVFB ACCEPTANCE ---
    with tempfile.TemporaryDirectory(prefix="kinsena-b01-rune-") as tmp:
        tmp_path = Path(tmp)
        srv, api, user_db = setup_pre_0022_fixture(SERVER_BIN, WEB_DIR, tmp_path)
        try:
            subprocess.run(
                [
                    "xvfb-run", "-a", "-s", "-screen 0 1440x900x24",
                    "python3", str(EVIDENCE / "rune-runtime.py"),
                    "phase1", str(RUNE_BIN), srv.base, "acceptuser", "accept-password-123", str(rune_out),
                ],
                check=True,
            )
            # Restart backend AND launch a fresh Rune instance in phase2
            srv.stop()
            srv.start()
            subprocess.run(
                [
                    "xvfb-run", "-a", "-s", "-screen 0 1440x900x24",
                    "python3", str(EVIDENCE / "rune-runtime.py"),
                    "phase2", str(RUNE_BIN), srv.base, "acceptuser", "accept-password-123", str(rune_out),
                ],
                check=True,
            )
        finally:
            srv.stop()
        (EVIDENCE / "logs/rune-backend.log").write_text((tmp_path / "backend.log").read_text())

    print("ALL ACCEPTANCE CHECKS COMPLETED")


if __name__ == "__main__":
    main()
