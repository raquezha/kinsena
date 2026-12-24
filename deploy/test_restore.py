import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from restore import restore


class Recovery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.source = Path(tmp.name) / "snapshot.db"
        self.target = Path(tmp.name) / "restored"
        self.workspace = Path(str(self.source) + ".workspaces") / "2.db"
        self.workspace.parent.mkdir()
        for path in [self.source, self.workspace]:
            with closing(sqlite3.connect(path)) as db:
                db.executescript("""
                    CREATE TABLE sessions(token TEXT);
                    INSERT INTO sessions VALUES ('expired');
                    CREATE TABLE users(id INTEGER, role TEXT, workspace_initialized INTEGER);
                    INSERT INTO users VALUES (2,'user',1),(3,'demo',1),(4,'user',0);
                """)

    def test_sessions_and_overwrite(self):
        restore(self.source, self.target)
        for name in ["kinsena.db", "kinsena.workspaces/2.db"]:
            with closing(sqlite3.connect(self.target / name)) as db:
                self.assertFalse(db.execute("SELECT * FROM sessions").fetchall())
        with closing(sqlite3.connect(self.source)) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM sessions").fetchone(), (1,))
        with self.assertRaises(FileExistsError):
            restore(self.source, self.target)

    def test_missing_corrupt_and_symlink(self):
        self.workspace.unlink()
        for state in ["missing", "symlink", "corrupt"]:
            if state == "symlink":
                self.workspace.symlink_to(self.source)
            if state == "corrupt":
                self.workspace.unlink()
                self.workspace.write_bytes(b"bad snapshot")
            with self.assertRaises((ValueError, sqlite3.DatabaseError)):
                restore(self.source, self.target)
            self.assertFalse(self.target.exists())
