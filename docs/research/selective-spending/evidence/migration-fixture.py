"""Run migration 0012 on a disposable database with legacy spending data."""
import tempfile, subprocess, os, time, sqlite3, pathlib, sys
exe=sys.argv[1]
with tempfile.TemporaryDirectory(prefix="kinsena-migration-audit-") as d:
    path=pathlib.Path(d)/"test.db"
    def boot():
        p=subprocess.Popen([exe],env={**os.environ,"HOST":"127.0.0.1","PORT":"4521","DB_PATH":str(path)},stdout=subprocess.PIPE,text=True)
        try:
            assert "listening" in p.stdout.readline()
        finally:p.terminate();p.wait()
    boot()
    with sqlite3.connect(path) as conn:
        conn.execute("INSERT INTO spending_budgets(name,amount,start_date,end_date,created_at) VALUES('June budget',500000,'2026-06-01','2026-06-30',0)")
        conn.execute("INSERT INTO spending_entries(kind,amount,category,merchant,payment_method,note,occurred_on,created_at) VALUES('EXPENSE',250000,'Utilities','Meralco','BPI Credit','185 kWh','2026-06-18',1)")
        conn.execute("DELETE FROM schema_migrations WHERE id=12")
    boot()
    boot()
    with sqlite3.connect(path) as conn:
        legacy=conn.execute("SELECT id,payment_method,note FROM spending_entries").fetchone()
        migrated=conn.execute("SELECT type,amount,source,budget_id,legacy_spending_entry_id,note FROM transactions WHERE source='MIGRATION'").fetchall()
        cols=[c[1] for c in conn.execute("PRAGMA table_info(transactions)")]
        assert len(migrated)==1 and migrated[0][3] is None and migrated[0][4]==legacy[0] and "payment_method" not in cols
        print("legacy",legacy)
        print("migrated",migrated)
        print("payment_method column in current transactions:", "payment_method" in cols)
        print("ALL MIGRATION ASSERTIONS PASSED (legacy method survives only in old table; budget unassigned)")
