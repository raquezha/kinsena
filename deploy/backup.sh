#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")"
if [ ! -f data/kinsena.db ]; then
	echo "No database to back up" >&2
	exit 1
fi
mkdir -p backups
backup="backups/kinsena-$(date -u +%Y%m%dT%H%M%SZ).db"
if [ -e "$backup" ]; then
	echo "Backup already exists: $backup" >&2
	exit 1
fi
pending="$backup.pending"
sqlite3 -readonly data/kinsena.db ".backup '$pending'"
[ "$(sqlite3 "$pending" 'PRAGMA quick_check;')" = ok ]
# User databases live alongside the primary database. Back up every one with
# SQLite's online backup API so WAL contents are included.
if [ -d data/kinsena.workspaces ]; then
    workspace_pending="$backup.workspaces.pending"
    mkdir "$workspace_pending"
    for source in data/kinsena.workspaces/*.db; do
        [ -f "$source" ] || continue
        target="$workspace_pending/$(basename "$source")"
        sqlite3 -readonly "$source" ".backup '$target'"
        [ "$(sqlite3 "$target" 'PRAGMA quick_check;')" = ok ]
    done
    mv "$workspace_pending" "$backup.workspaces"
fi
mv "$pending" "$backup"
# Keep the 14 most recent successful copies.
ls -1t backups/kinsena-*.db 2>/dev/null | tail -n +15 | while IFS= read -r old; do
            rm -rf -- "${old}.workspaces"
            rm -f -- "$old"
        done
