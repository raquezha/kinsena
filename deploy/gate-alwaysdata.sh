#!/usr/bin/env bash
# Forced-command gate for AlwaysData (~/.ssh/authorized_keys: restrict,command="$HOME/kinsena-deploy-gate.sh")
set -euo pipefail

cmd="${SSH_ORIGINAL_COMMAND:-}"

case "$cmd" in
	backup\ v[0-9]*.[0-9]*.[0-9]*)
		ver="${cmd#backup }"
		if [[ ! "$ver" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
			echo "Invalid version tag" >&2
			exit 1
		fi
		umask 077
		cd "$HOME"
		if [[ -f data/kinsena.db ]]; then
			mkdir -p backups
			b="backups/kinsena-pre-${ver}-$(date -u +%Y%m%dT%H%M%SZ).db"
			p="$b.pending"
			sqlite3 -readonly data/kinsena.db ".backup '$p'"
			[[ "$(sqlite3 "$p" 'PRAGMA quick_check;')" == "ok" ]]
			mv "$p" "$b"
			ls -1t backups/kinsena-*.db 2>/dev/null | tail -n +15 | xargs -r rm -f
		fi
		;;
	update\ *)
		branch="${cmd#update }"
		if [[ ! "$branch" =~ ^[A-Za-z0-9][A-Za-z0-9._/-]*$ ]]; then
			echo "Invalid branch" >&2
			exit 1
		fi
		cd "$HOME/kinsena"
		git fetch -q --tags origin "$branch"
		git pull --ff-only origin "$branch"
		git describe --exact-match --tags --match 'v[0-9]*' HEAD >/dev/null
		npm ci --omit=dev --no-audit --no-fund
		;;
	upload-build)
		cd "$HOME/kinsena"
		git describe --exact-match --tags --match 'v[0-9]*' HEAD >/dev/null
		tmp="build.next.$$"
		old="build.old.$$"
		rm -rf "$tmp" "$old"
		mkdir -p "$tmp"
		tar --warning=no-unknown-keyword -xzf - -C "$tmp"
		if [[ ! -f "$tmp/index.js" ]]; then
			rm -rf "$tmp"
			echo "Refusing build archive missing index.js" >&2
			exit 1
		fi
		if [[ -d build ]]; then
			mv build "$old"
		fi
		mv "$tmp" build
		rm -rf "$old"
		;;
	restart)
		u="$(id -un)"
		if pgrep -u "$u" -f 'node server\.js' >/dev/null 2>&1; then
			pkill -u "$u" -TERM -f 'node server\.js' || true
			for _ in $(seq 1 30); do
				pgrep -u "$u" -f 'node server\.js' >/dev/null 2>&1 || exit 0
				sleep 0.5
			done
			echo "Old node server.js did not exit within 15s" >&2
			exit 1
		fi
		;;
	*)
		echo "Disallowed deploy command" >&2
		exit 1
		;;
esac
