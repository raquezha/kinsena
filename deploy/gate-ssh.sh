#!/usr/bin/env bash
# Forced-command gate for standalone binary + static SPA SSH hosts (~/.ssh/authorized_keys: restrict,command="$HOME/kinsena-deploy-gate.sh")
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
			if [[ -d data/kinsena.workspaces ]]; then
				wp="$b.workspaces.pending"
				mkdir "$wp"
				for source in data/kinsena.workspaces/*.db; do
					[[ -f "$source" ]] || continue
					target="$wp/$(basename "$source")"
					sqlite3 -readonly "$source" ".backup '$target'"
					[[ "$(sqlite3 "$target" 'PRAGMA quick_check;')" == "ok" ]]
				done
				mv "$wp" "$b.workspaces"
			fi
			mv "$p" "$b"
			ls -1t backups/kinsena-*.db 2>/dev/null | tail -n +15 | while IFS= read -r old; do
            rm -rf -- "${old}.workspaces"
            rm -f -- "$old"
        done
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
		;;
	install-binary\ v[0-9]*.[0-9]*.[0-9]*)
		ver="${cmd#install-binary }"
		if [[ ! "$ver" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
			echo "Invalid version tag" >&2
			exit 1
		fi
		cd "$HOME/kinsena"
		head_tag="$(git describe --exact-match --tags --match 'v[0-9]*' HEAD)"
		if [[ "$head_tag" != "$ver" ]]; then
			echo "HEAD tag ($head_tag) does not match $ver" >&2
			exit 1
		fi
		mkdir -p bin
		url="https://github.com/raquezha/kinsena/releases/download/${ver}/kinsena-server-linux-x86_64"
		curl -fSL --proto '=https' --tlsv1.2 -o "bin/kinsena-server.next" "$url"
		chmod 755 "bin/kinsena-server.next"
		mv -f "bin/kinsena-server.next" "bin/kinsena-server"
		;;
	upload-build)
		cd "$HOME/kinsena"
		git describe --exact-match --tags --match 'v[0-9]*' HEAD >/dev/null
		tmp="build.next.$$"
		old="build.old.$$"
		rm -rf "$tmp" "$old"
		mkdir -p "$tmp"
		tar --warning=no-unknown-keyword -xzf - -C "$tmp"
		if [[ ! -f "$tmp/index.html" ]]; then
			rm -rf "$tmp"
			echo "Refusing build archive missing index.html" >&2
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
		for pat in 'kinsena-server' 'node server\.js'; do
			if pgrep -u "$u" -f "$pat" >/dev/null 2>&1; then
				pkill -u "$u" -TERM -f "$pat" || true
				for _ in $(seq 1 30); do
					pgrep -u "$u" -f "$pat" >/dev/null 2>&1 || break
					sleep 0.5
				done
				if pgrep -u "$u" -f "$pat" >/dev/null 2>&1; then
					echo "Old process ($pat) did not exit within 15s" >&2
					exit 1
				fi
			fi
		done
		;;
	*)
		echo "Disallowed deploy command" >&2
		exit 1
		;;
esac
