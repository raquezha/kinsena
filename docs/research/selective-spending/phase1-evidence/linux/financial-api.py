"""Verify financial mutations through the release backend on the disposable fixture."""

from datetime import date
import json
from pathlib import Path
import re
import sys

from fixture import API, snapshot


def main(connection, output):
    conf = json.loads(connection.read_text())
    assert re.fullmatch(r"http://127\.0\.0\.1:\d+", conf["base"])
    api = API(conf["base"])
    api.sign_in(conf["username"], conf["password"])
    today = date.today().isoformat()
    ids = conf["ids"]
    results = []

    def mutate(name, method, endpoint, data):
        before = snapshot(api)
        value = api.call(method, endpoint, data)
        results.append({"name": name, "before": before, "after": snapshot(api), "response": value})
        return value

    def cashflow(kind, merchant, amount, **kwargs):
        return mutate(merchant, "POST", "/transactions", {
            "type": kind, "merchant": merchant, "amount": amount, "occurredOn": today, **kwargs,
        })

    try:
        original = next(b["netSpent"] for b in api.call("GET", "/spending/budgets") if b["id"] == ids["budget"])
        automatic = cashflow("EXPENSE", "Fixture automatic", 8700, paymentMethod="Fixture card")
        excluded = cashflow("EXPENSE", "Fixture excluded", 3800, budgetId=None, paymentMethod="Fixture cash")
        refund = cashflow("REFUND", "Fixture refund", 100, paymentMethod="Fixture card")
        assert automatic["budgetId"] == ids["budget"]
        assert excluded["budgetId"] is None and refund["budgetId"] is None
        budgets = api.call("GET", "/spending/budgets")
        assert next(b["netSpent"] for b in budgets if b["id"] == ids["budget"]) - original == 8700
        entries = api.call("GET", "/transactions")
        assert {tx["id"]: tx["paymentMethod"] for tx in entries if tx["id"] in (automatic["id"], excluded["id"])} == {
            automatic["id"]: "Fixture card", excluded["id"]: "Fixture cash",
        }

        before = {d["id"]: d["currentBalance"] for d in api.call("GET", "/destinations")}
        sale = cashflow("EXPENSE", "Fixture credit purchase", 14000, destinationId=ids["Fixture Credit"], budgetId=None)
        settlement = cashflow("TRANSFER", "Fixture card settlement", 14000, destinationId=ids["Fixture Cash"], toDestinationId=ids["Fixture Credit"])
        transfer = cashflow("TRANSFER", "Fixture internal transfer", 500, destinationId=ids["Fixture Credit"], toDestinationId=ids["Fixture Cash"])
        assert sale["type"] == "EXPENSE" and settlement["budgetId"] is None and transfer["budgetId"] is None
        after = {d["id"]: d["currentBalance"] for d in api.call("GET", "/destinations")}
        assert after[ids["Fixture Cash"]] == before[ids["Fixture Cash"]] - 13500
        assert after[ids["Fixture Credit"]] == before[ids["Fixture Credit"]] - 500
        assert next(b["netSpent"] for b in api.call("GET", "/spending/budgets") if b["id"] == ids["budget"]) == original + 8700

        mutate("Disable Spending", "PATCH", "/settings", {"spendingEnabled": False})
        api.call("GET", "/transactions", status=403)
        api.call("GET", "/spending/budgets", status=403)
        mutate("Enable Spending", "PATCH", "/settings", {"spendingEnabled": True})
        assert next(b["netSpent"] for b in api.call("GET", "/spending/budgets") if b["id"] == ids["budget"]) == original + 8700
    finally:
        output.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
