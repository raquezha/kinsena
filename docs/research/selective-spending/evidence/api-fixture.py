"""Read-only repository audit. Creates only a disposable local server database."""
import json, os, sys, tempfile, subprocess, time, urllib.request, urllib.error, pathlib
binary = sys.argv[1]
with tempfile.TemporaryDirectory(prefix="kinsena-audit-") as d:
    password = "local-fixture-only-passphrase"
    pathlib.Path(d,"password").write_text(password)
    port = 4519
    proc = subprocess.Popen([binary], env={**os.environ,"HOST":"127.0.0.1","PORT":str(port),"DB_PATH":d+"/fixture.db","KINSENA_PASSWORD_FILE":d+"/password"}, stdout=subprocess.DEVNULL)
    root = f"http://127.0.0.1:{port}/api/v1"
    token = None
    def req(method,path,data=None,expected=None):
        headers = {"Content-Type":"application/json"}
        if token: headers["Authorization"]="Bearer "+token
        r = urllib.request.Request(root+path,data=json.dumps(data).encode() if data is not None else None,headers=headers,method=method)
        try:
            with urllib.request.urlopen(r,timeout=15) as res:
                status, body=res.status,res.read()
        except urllib.error.HTTPError as e: status,body=e.code,e.read()
        if expected is not None: assert status==expected,(method,path,status,body)
        else: assert status<300,(method,path,status,body)
        return json.loads(body) if body else None
    def out(label,value): print(label,json.dumps(value,ensure_ascii=False),flush=True)
    def tx(amount, date="2026-07-20", **kw):
        return req("POST","/transactions",{"type":"EXPENSE","amount":amount,"category":"Utilities","merchant":"Meralco","occurredOn":date,**kw})
    def gettx(id): return next((x for x in req("GET","/transactions") if x["id"]==id),None)
    def row(id): return next(x for x in req("GET",f"/paydays/{pid}")["items"] if x["id"]==id)
    def pay(item,amount): return req("POST",f"/items/{item['id']}/pay",{"actualAmount":amount,"expectedRevision":item["revision"],"occurredOn":"2026-07-20","recordTransaction":True})
    def check(item,done): return req("PUT",f"/items/{item['id']}/done",{"isDone":done,"expectedRevision":item["revision"]})
    def add(name,amount,dest=None): return req("POST",f"/paydays/{pid}/items",{"name":name,"fullAmount":str(amount),"destinationId":dest})
    try:
        for i in range(100):
            try:
                token=req("POST","/auth/login",{"username":"admin","passphrase":password})["token"];break
            except (urllib.error.URLError,ConnectionError):time.sleep(.15)
        req("POST","/users",{"username":"audit-fixture","password":password,"role":"user"})
        token=req("POST","/auth/login",{"username":"audit-fixture","passphrase":password})["token"]
        req("PATCH","/settings",{"spendingEnabled":True,"currency":"PHP"})
        cycle=req("POST","/paydays",{"title":"Audit July 20","cadence":"OTHER","scheduledDate":"2026-07-20","payDate":"2026-07-20"});pid=cycle["id"]
        req("POST",f"/paydays/{pid}/incomes",{"source":"SALARY","amount":"30000"})
        bank=req("POST","/destinations",{"name":"Savings","kind":"ACCOUNT","openingBalance":1000000})
        card=req("POST","/destinations",{"name":"Card statement","kind":"BILLER"})
        utility=add("Electricity",2500); savings=add("Savings",5000,bank["id"]); statement=add("Card payment",10000,card["id"])
        before=tx(11100,"2026-07-19",merchant="Before budget")
        budget=req("POST","/spending/budgets",{"paydayId":pid,"name":"Daily","amount":500000,"startDate":"2026-07-15","endDate":"2026-07-31"})["id"]
        card_exp=tx(250000,budgetId=None,paymentMethod="Credit card")
        assert card_exp["budgetId"]==budget and "paymentMethod" not in card_exp
        out("A payment method + null budget",{"paymentMethodInResponse":"paymentMethod" in card_exp,"budgetId":card_exp["budgetId"],"amount":card_exp["amount"],"beforeBudgetStillUnassigned":gettx(before["id"])["budgetId"] is None})
        updated=req("PUT",f"/transactions/{card_exp['id']}",{"type":"EXPENSE","amount":250000,"category":"Utilities","merchant":"Meralco","occurredOn":"2026-08-01","budgetId":budget})
        assert updated["budgetId"]==budget;out("B date edit with preserved budget",{"occurredOn":updated["occurredOn"],"budgetId":updated["budgetId"]})
        updated=req("PUT",f"/transactions/{card_exp['id']}",{"type":"EXPENSE","amount":250000,"category":"Utilities","merchant":"Meralco","occurredOn":"2026-07-20","budgetId":None})
        assert updated["budgetId"]==budget
        direct=pay(utility,245000); saved=pay(savings,500000); cc=pay(statement,1000000)
        assert all(t["type"]=="EXPENSE" and t["budgetId"] is None for t in (direct,saved,cc))
        balances=req("GET","/destinations"); sb=next(x for x in balances if x["id"]==bank["id"])
        out("C check/pay classification + destination balance",{"utility":direct["type"],"savings":saved["type"],"card":cc["type"],"savingsOpening":sb["openingBalance"],"savingsCurrent":sb["currentBalance"],"linkedBudget":direct["budgetId"],"utilityPlan":row(utility["id"])["chosenAmount"],"utilityActual":direct["amount"]})
        recap=req("GET",f"/spending/budgets/{budget}/recap");out("D recap",{"netSpent":recap["netSpent"],"paydayVariance":recap["paydayVariance"]})
        refund=tx(45000,type="REFUND",merchant="Electricity refund")
        assert refund["budgetId"]==budget
        out("E standalone refund against linked utility",{"refundBudgetId":refund["budgetId"],"budgetNet":req("GET",f"/spending/budgets/{budget}/recap")["netSpent"]})
        req("POST",f"/paydays/{pid}/finish")
        req("POST",f"/items/{utility['id']}/undo-pay",{"expectedRevision":row(utility["id"])["revision"]},expected=400)
        req("POST",f"/paydays/{pid}/reopen")
        assert gettx(direct["id"]) and row(utility["id"])["isDone"]
        out("F reopen",{"checked":row(utility["id"])["isDone"],"linkedExists":bool(gettx(direct["id"]))})
        req("PATCH","/settings",{"spendingEnabled":False})
        req("GET","/transactions",expected=403)
        check(row(utility["id"]),False)
        req("PATCH","/settings",{"spendingEnabled":True})
        assert not row(utility["id"])["isDone"] and gettx(direct["id"])
        out("G Spending off then uncheck",{"checked":row(utility["id"])["isDone"],"activeLinked":bool(gettx(direct["id"])),"varianceStillIncludes":any(x["routeItemId"]==utility["id"] for x in req("GET",f"/spending/budgets/{budget}/recap")["paydayVariance"]["bills"])})
        # On subsequent recheck recording causes uniqueness conflict.
        req("POST",f"/items/{utility['id']}/pay",{"actualAmount":245000,"expectedRevision":row(utility["id"])["revision"],"occurredOn":"2026-07-20","recordTransaction":True},expected=409)
        req("POST",f"/items/{utility['id']}/undo-pay",{"expectedRevision":row(utility["id"])["revision"]},expected=204)
        assert not gettx(direct["id"])
        restored=pay(row(utility["id"]),245000)
        out("H explicit undo-pay and re-pay",{"oldActive":bool(gettx(direct["id"])),"newActive":bool(gettx(restored["id"]))})
        req("DELETE",f"/items/{statement['id']}",expected=204)
        detached=gettx(cc["id"])
        assert detached["routeItemId"] is None and detached["budgetId"] is None
        out("I route deletion keeps and detaches evidence",{"type":detached["type"],"amount":detached["amount"],"routeItemId":detached["routeItemId"],"budgetId":detached["budgetId"],"matchesDailySpendingFilter":detached["type"] in ("EXPENSE","REFUND") and detached["routeItemId"] is None})
        print("ALL API ASSERTIONS PASSED")
    finally:
        proc.terminate();proc.wait(timeout=10)
