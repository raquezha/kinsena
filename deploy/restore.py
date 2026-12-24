"""Restore a trusted backup.sh snapshot offline into a NEW directory."""
import argparse
import os
from pathlib import Path
import shutil
import sqlite3
from contextlib import closing


def copy_checked(source, target):
    if source.is_symlink() or not source.is_file():
        raise ValueError(f"Missing or unsafe snapshot: {source}")
    uri = source.absolute().as_uri() + "?mode=ro&immutable=1"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise ValueError(f"Integrity check failed: {source}")
        if db.execute("PRAGMA foreign_key_check").fetchone():
            raise ValueError(f"Invalid references: {source}")
        db.execute("SELECT token FROM sessions LIMIT 0")
        with closing(sqlite3.connect(target)) as restored:
            db.backup(restored)
            with restored:
                restored.execute("DELETE FROM sessions")


def restore(snapshot, destination):
    destination.mkdir(mode=0o700, exist_ok=False)
    try:
        primary = destination / "kinsena.db"
        copy_checked(snapshot, primary)
        with closing(sqlite3.connect(primary)) as db:
            required = db.execute(
                "SELECT id FROM users WHERE role='user' AND workspace_initialized=1"
            ).fetchall()
        directory = Path(str(snapshot) + ".workspaces")
        if directory.is_symlink():
            raise ValueError("Unsafe workspace directory")
        if required:
            workspaces = destination / "kinsena.workspaces"
            workspaces.mkdir(mode=0o700)
            for (user_id,) in required:
                name = f"{int(user_id)}.db"
                copy_checked(directory / name, workspaces / name)
    except BaseException:
        shutil.rmtree(destination)
        raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshot", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    restore(args.snapshot, args.destination)
    print(f"Restored to {args.destination}. Verify offline before switching servers.")
