#!/usr/bin/env bash
set -euo pipefail

# Pin standard system paths first (keep user's node/nvm/homebrew after /usr/bin)
PATH="/usr/bin:/bin:/usr/sbin:/sbin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Hardcoded path; never allow env override of the deploy config location
ENV_FILE="$ROOT_DIR/.env.deploy"
TARGET="all"
BUMP="patch"
ASSUME_YES=false
DRY_RUN=false
WAIT_TIMEOUT_SEC=1200

SSH_OPTS=(
	-o BatchMode=yes
	-o StrictHostKeyChecking=yes
	-o ForwardAgent=no
	-o ForwardX11=no
	-o ClearAllForwardings=yes
	-o PermitLocalCommand=no
)

usage() {
	cat <<'EOF'
Usage: deploy/deploy.sh [options]

Secure release & deploy script for Kinsena.
Requires a clean tracked working tree on main, at least one commit
since the latest v* tag, and passing checks.

Options:
  --target <all|ssh|docker>        Target to deploy (default: all)
  --bump <patch|minor|major>       Semver bump type (default: patch)
  --yes                            Skip interactive confirmation prompt
  --dry-run                        Validate config, show changes, and print plan
  -h, --help                       Show this help

Local gate (default): lint, svelte-check, unit tests, cargo build + test.
Playwright e2e is skipped locally (runs on GitHub Actions). Set
DEPLOY_RUN_E2E=1 to force a full local e2e pass before tagging.
EOF
}

while [[ $# -gt 0 ]]; do
	case "$1" in
		--target)
			TARGET="${2:-}"
			shift 2
			;;
		--bump)
			BUMP="${2:-}"
			shift 2
			;;
		--yes)
			ASSUME_YES=true
			shift
			;;
		--dry-run)
			DRY_RUN=true
			shift
			;;
		-h|--help)
			usage
			exit 0
			;;
		*)
			echo "Unknown option: $1" >&2
			usage >&2
			exit 1
			;;
	esac
done

case "$TARGET" in
	all|ssh|docker) ;;
	*)
		echo "Invalid --target '$TARGET'. Expected: all, ssh, or docker." >&2
		exit 1
		;;
esac

case "$BUMP" in
	patch|minor|major) ;;
	*)
		echo "Invalid --bump '$BUMP'. Expected: patch, minor, or major." >&2
		exit 1
		;;
esac

if ! $DRY_RUN && ! $ASSUME_YES; then
	if [[ ! -t 0 || ! -t 1 ]]; then
		echo "Non-interactive terminal: pass --yes to confirm release, or run in an interactive terminal." >&2
		exit 1
	fi
fi

if [[ ! -f "$ENV_FILE" || -L "$ENV_FILE" ]]; then
	echo "Missing or symlinked $ENV_FILE. Copy .env.deploy.example to .env.deploy and chmod 600 it." >&2
	exit 1
fi

if ! git check-ignore -q "$ENV_FILE"; then
	echo "Refusing to use $ENV_FILE because it is not gitignored." >&2
	exit 1
fi

# Enforce owner and 600/400 permissions on .env.deploy
if command -v stat >/dev/null 2>&1; then
	owner_uid="$(stat -f '%u' "$ENV_FILE" 2>/dev/null || stat -c '%u' "$ENV_FILE" 2>/dev/null || echo '')"
	if [[ "$owner_uid" != "$(id -u)" ]]; then
		echo "Refusing $ENV_FILE not owned by current user." >&2
		exit 1
	fi
	perms="$(stat -f '%Lp' "$ENV_FILE" 2>/dev/null || stat -c '%a' "$ENV_FILE" 2>/dev/null || echo '')"
	if [[ "$perms" != "600" && "$perms" != "400" ]]; then
		echo "Refusing $ENV_FILE with permissions '$perms'. Run: chmod 600 $ENV_FILE" >&2
		exit 1
	fi
fi

# Safe key=value parser (never executes shell syntax in .env.deploy)
load_env_file() {
	local line key val lineno=0
	while IFS= read -r line || [[ -n "$line" ]]; do
		lineno=$((lineno + 1))
		line="${line%$'\r'}"
		[[ -z "$line" || "$line" =~ ^[[:space:]]*# ]] && continue
		if [[ ! "$line" =~ ^([A-Z0-9_]+)=(.*)$ ]]; then
			echo "Invalid syntax in $ENV_FILE at line $lineno" >&2
			exit 1
		fi
		key="${BASH_REMATCH[1]}"
		val="${BASH_REMATCH[2]}"
		if [[ "$val" =~ [\$\`\;\&\|\<\>\(\)\{\}\'\"\\[:space:]] ]]; then
			echo "Disallowed character in $ENV_FILE ($key)" >&2
			exit 1
		fi
		case "$key" in
			DEPLOY_BRANCH|SSH_HOST|SSH_APP_DIR|SSH_DATA_DIR|SSH_HEALTH_URL|DOCKER_SSH_HOST|DOCKER_DEPLOY_DIR|DOCKER_CONTAINER_NAME|DOCKER_IMAGE|DOCKER_HEALTH_URL)
				printf -v "$key" '%s' "$val"
				;;
			*)
				echo "Unknown config key '$key' in $ENV_FILE" >&2
				exit 1
				;;
		esac
	done < "$ENV_FILE"
}

load_env_file

DEPLOY_BRANCH="${DEPLOY_BRANCH:-main}"

validate_re() {
	local name="$1" val="$2" pattern="$3"
	[[ -z "$val" ]] && return 0
	if [[ ! "$val" =~ $pattern ]]; then
		echo "Invalid value for $name: '$val'" >&2
		exit 1
	fi
}

# Leading-char rules prevent option injection (e.g. -oProxyCommand=...)
validate_re "DEPLOY_BRANCH" "$DEPLOY_BRANCH" '^[A-Za-z0-9][A-Za-z0-9._/-]*$'
validate_re "SSH_HOST" "${SSH_HOST:-}" '^[A-Za-z0-9][A-Za-z0-9._@-]*$'
validate_re "SSH_APP_DIR" "${SSH_APP_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "SSH_DATA_DIR" "${SSH_DATA_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "SSH_HEALTH_URL" "${SSH_HEALTH_URL:-}" '^https?://[A-Za-z0-9.:-]+(/[A-Za-z0-9._/-]*)?$'
validate_re "DOCKER_SSH_HOST" "${DOCKER_SSH_HOST:-}" '^[A-Za-z0-9][A-Za-z0-9._@-]*$'
validate_re "DOCKER_DEPLOY_DIR" "${DOCKER_DEPLOY_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "DOCKER_CONTAINER_NAME" "${DOCKER_CONTAINER_NAME:-}" '^[A-Za-z0-9][A-Za-z0-9._-]*$'
validate_re "DOCKER_IMAGE" "${DOCKER_IMAGE:-}" '^[A-Za-z0-9][A-Za-z0-9._:/-]*$'
validate_re "DOCKER_HEALTH_URL" "${DOCKER_HEALTH_URL:-}" '^https?://[A-Za-z0-9.:-]+(/[A-Za-z0-9._/-]*)?$'

if [[ "${SSH_APP_DIR:-}" == *".."* || "${SSH_DATA_DIR:-}" == *".."* || "${DOCKER_DEPLOY_DIR:-}" == *".."* ]]; then
	echo "Path traversal ('..') is not allowed in deploy directories." >&2
	exit 1
fi

current_branch="$(git rev-parse --abbrev-ref HEAD)"
if [[ "$current_branch" != "$DEPLOY_BRANCH" ]]; then
	echo "Current branch is '$current_branch'; switch to '$DEPLOY_BRANCH' before deploying." >&2
	exit 1
fi

if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
	echo "Tracked working tree is dirty. Commit or stash your changes before deploying." >&2
	exit 1
fi

git fetch -q --tags origin "$DEPLOY_BRANCH"
if ! git merge-base --is-ancestor "origin/$DEPLOY_BRANCH" HEAD; then
	echo "Local HEAD is behind origin/$DEPLOY_BRANCH. Pull/rebase before deploying." >&2
	exit 1
fi

last_tag="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)"
if [[ -z "$last_tag" ]]; then
	echo "No existing v* release tag found." >&2
	exit 1
fi

commit_count="$(git rev-list --count "${last_tag}..HEAD")"
if ((commit_count == 0)); then
	echo "No new commits since $last_tag. Make changes before deploying." >&2
	exit 1
fi

current_version="$(node -p "require('./package.json').version")"
if [[ ! "$current_version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
	echo "Unsupported package.json version '$current_version' (expected X.Y.Z)." >&2
	exit 1
fi
maj="${BASH_REMATCH[1]}"
min="${BASH_REMATCH[2]}"
pat="${BASH_REMATCH[3]}"
case "$BUMP" in
	major) next_version="$((maj + 1)).0.0" ;;
	minor) next_version="${maj}.$((min + 1)).0" ;;
	patch) next_version="${maj}.${min}.$((pat + 1))" ;;
esac
release_tag="v${next_version}"

if git rev-parse -q --verify "refs/tags/$release_tag" >/dev/null; then
	echo "Tag $release_tag already exists." >&2
	exit 1
fi

changes="$(git log --no-merges --pretty=format:'- %s (%h)' "${last_tag}..HEAD")"

echo "Release plan:"
echo "  Branch:  $DEPLOY_BRANCH"
echo "  Version: $current_version -> $next_version ($release_tag)"
echo "  Target:  $TARGET"
echo "  Changes since $last_tag ($commit_count commit(s)):"
printf '%s\n' "$changes" | sed 's/^/    /'

run_cmd() {
	if $DRY_RUN; then
		printf '[dry-run] %s\n' "$*"
	else
		"$@"
	fi
}

echo "==> Running local checks (lint, check, test, cargo build, cargo test)"
run_cmd npm run lint
run_cmd npm run check
run_cmd npm test
run_cmd cargo build --manifest-path backend/Cargo.toml
run_cmd cargo test --manifest-path backend/Cargo.toml
if [[ "${DEPLOY_RUN_E2E:-}" == "1" ]]; then
	echo "==> DEPLOY_RUN_E2E=1 — running Playwright e2e locally"
	run_cmd npm run test:e2e
else
	echo "==> Skipping local Playwright e2e (runs on GitHub Actions). Set DEPLOY_RUN_E2E=1 to force."
fi

if ! $DRY_RUN && ! $ASSUME_YES; then
	printf '\nType "%s" to bump, tag, push, and deploy: ' "$release_tag"
	read -r confirmation
	if [[ "$confirmation" != "$release_tag" ]]; then
		echo "Aborted." >&2
		exit 1
	fi
fi

echo "==> Bumping version to $next_version and creating release commit"
run_cmd npm version "$next_version" --no-git-tag-version --ignore-scripts
if $DRY_RUN; then
	printf '[dry-run] bump backend/Cargo.toml version to %s\n' "$next_version"
else
	node -e '
		const fs = require("node:fs");
		const p = "backend/Cargo.toml";
		const src = fs.readFileSync(p, "utf8");
		const next = src.replace(/^version = "[^"]+"/m, `version = "${process.argv[1]}"`);
		if (next === src) throw new Error("Could not update backend/Cargo.toml version");
		fs.writeFileSync(p, next);
	' "$next_version"
	cargo check --manifest-path backend/Cargo.toml --quiet || true
fi
run_cmd git add package.json package-lock.json backend/Cargo.toml
if [[ -f backend/Cargo.lock ]] && ! git check-ignore -q backend/Cargo.lock; then
	run_cmd git add backend/Cargo.lock
fi
if $DRY_RUN; then
	printf '[dry-run] git commit -m "Release %s"\n' "$release_tag"
else
	git commit -m "Release $release_tag" -m "$changes"
fi
run_cmd git tag -a "$release_tag" -m "Release $release_tag"
run_cmd git push --atomic origin "$DEPLOY_BRANCH" "$release_tag"

release_short_sha="$(git rev-parse --short=7 HEAD)"

deploy_ssh() {
	if [[ -z "${SSH_HOST:-}" ]]; then
		echo "==> Skipping SSH binary host (SSH_HOST is empty)"
		return 0
	fi

	echo "==> Waiting for GitHub Release binary kinsena-server-linux-x86_64 ($release_tag)"
	local bin_url="https://github.com/raquezha/kinsena/releases/download/${release_tag}/kinsena-server-linux-x86_64"
	if ! $DRY_RUN; then
		local deadline=$((SECONDS + WAIT_TIMEOUT_SEC))
		while ! (unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY && curl -fsSIL --max-time 15 "$bin_url" >/dev/null 2>&1); do
			if ((SECONDS >= deadline)); then
				echo "Timed out waiting for $bin_url" >&2
				exit 1
			fi
			sleep 20
		done
	fi

	echo "==> Building static bundle locally for SSH host"
	run_cmd npm run build

	echo "==> Backing up SQLite database on SSH host before update"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$SSH_HOST" "backup $release_tag"

	echo "==> Updating repo on SSH host"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$SSH_HOST" "update $DEPLOY_BRANCH"

	echo "==> Installing Rust server binary on SSH host"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$SSH_HOST" "install-binary $release_tag"

	echo "==> Uploading build/ archive atomically to SSH host"
	if $DRY_RUN; then
		printf '[dry-run] COPYFILE_DISABLE=1 tar -czf - -C %s/build . | ssh %s -- %s "upload-build"\n' "$ROOT_DIR" "${SSH_OPTS[*]}" "$SSH_HOST"
	else
		COPYFILE_DISABLE=1 tar -czf - -C "$ROOT_DIR/build" . | ssh "${SSH_OPTS[@]}" -- "$SSH_HOST" "upload-build"
	fi

	echo "==> Restarting remote server process and waiting for old PID to exit"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$SSH_HOST" "restart"

	if [[ -n "${SSH_HEALTH_URL:-}" ]]; then
		echo "==> Verifying SSH host HTTP response"
		if $DRY_RUN; then
			printf '[dry-run] curl -sS -L -o /dev/null %s\n' "$SSH_HEALTH_URL"
		else
			local code
			code="$(unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY && curl -sS -L --proto '=http,https' --proto-redir '=http,https' --max-redirs 5 --max-time 20 -o /dev/null -w '%{http_code}' "$SSH_HEALTH_URL")"
			echo "SSH host responded with HTTP $code"
			[[ "$code" == "200" ]] || { echo "SSH host health check failed ($code)" >&2; exit 1; }
		fi
	fi
}

deploy_docker() {
	if [[ -z "${DOCKER_SSH_HOST:-}" ]]; then
		echo "==> Skipping Docker host (DOCKER_SSH_HOST is empty)"
		return 0
	fi

	local image_repo="${DOCKER_IMAGE:-}"

	if [[ -n "$image_repo" ]]; then
		local tag="${image_repo}:${next_version}"
		echo "==> Waiting for tagged release image $tag on GHCR (timeout ${WAIT_TIMEOUT_SEC}s)"
		if ! $DRY_RUN; then
			local deadline=$((SECONDS + WAIT_TIMEOUT_SEC))
			while ! ssh "${SSH_OPTS[@]}" -- "$DOCKER_SSH_HOST" "pull-tag $next_version"; do
				if ((SECONDS >= deadline)); then
					echo "Timed out waiting for $tag" >&2
					exit 1
				fi
				sleep 20
			done
		fi
	fi

	echo "==> Backing up SQLite database on Docker host before update"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$DOCKER_SSH_HOST" "backup"

	echo "==> Pulling :stable and recreating container on Docker host"
	if $DRY_RUN; then
		printf '[dry-run] ssh %s -- %s "deploy"\n' "${SSH_OPTS[*]}" "$DOCKER_SSH_HOST"
	else
		local status_line
		status_line="$(ssh "${SSH_OPTS[@]}" -- "$DOCKER_SSH_HOST" "deploy")"
		echo "$status_line"
		[[ "$status_line" == *" healthy" ]] || { echo "Docker container is not healthy: $status_line" >&2; exit 1; }
	fi

	if [[ -n "${DOCKER_HEALTH_URL:-}" ]]; then
		echo "==> Verifying Docker host HTTP response"
		if $DRY_RUN; then
			printf '[dry-run] curl -sS -L -o /dev/null %s\n' "$DOCKER_HEALTH_URL"
		else
			local code
			code="$(unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY && curl -sS -L --proto '=http,https' --proto-redir '=http,https' --max-redirs 5 --max-time 20 -o /dev/null -w '%{http_code}' "$DOCKER_HEALTH_URL")"
			echo "Docker host responded with HTTP $code"
			[[ "$code" == "200" ]] || { echo "Docker host health check failed ($code)" >&2; exit 1; }
		fi
	fi
}

if [[ "$TARGET" == "all" || "$TARGET" == "ssh" ]]; then
	deploy_ssh
fi

if [[ "$TARGET" == "all" || "$TARGET" == "docker" ]]; then
	deploy_docker
fi

echo "Released and deployed $release_tag ($release_short_sha)."
