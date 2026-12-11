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
DRY_RUN=false
WAIT_TIMEOUT_SEC=600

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
Requires an interactive terminal, a clean tracked working tree,
at least one commit since the latest v* tag, and passing checks.

Options:
  --target <all|alwaysdata|linux>  Target to deploy (default: all)
  --bump <patch|minor|major>       Semver bump type (default: patch)
  --dry-run                        Validate config, show changes, and print plan
  -h, --help                       Show this help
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
	all|alwaysdata|linux) ;;
	*)
		echo "Invalid --target '$TARGET'. Expected: all, alwaysdata, or linux." >&2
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

if ! $DRY_RUN; then
	if [[ ! -t 0 || ! -t 1 || -n "${CI:-}" || -n "${GITHUB_ACTIONS:-}" ]]; then
		echo "Refusing non-interactive or CI deploy: run deploy/deploy.sh directly in a human terminal." >&2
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
			DEPLOY_BRANCH|ALWAYSDATA_SSH_HOST|ALWAYSDATA_APP_DIR|ALWAYSDATA_DATA_DIR|ALWAYSDATA_URL|LINUX_SSH_HOST|LINUX_DEPLOY_DIR|LINUX_CONTAINER_NAME|LINUX_IMAGE|LINUX_HEALTH_URL)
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
validate_re "ALWAYSDATA_SSH_HOST" "${ALWAYSDATA_SSH_HOST:-}" '^[A-Za-z0-9][A-Za-z0-9._@-]*$'
validate_re "ALWAYSDATA_APP_DIR" "${ALWAYSDATA_APP_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "ALWAYSDATA_DATA_DIR" "${ALWAYSDATA_DATA_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "ALWAYSDATA_URL" "${ALWAYSDATA_URL:-}" '^https?://[A-Za-z0-9.:-]+(/[A-Za-z0-9._/-]*)?$'
validate_re "LINUX_SSH_HOST" "${LINUX_SSH_HOST:-}" '^[A-Za-z0-9][A-Za-z0-9._@-]*$'
validate_re "LINUX_DEPLOY_DIR" "${LINUX_DEPLOY_DIR:-}" '^[A-Za-z0-9_/][A-Za-z0-9._/-]*$'
validate_re "LINUX_CONTAINER_NAME" "${LINUX_CONTAINER_NAME:-}" '^[A-Za-z0-9][A-Za-z0-9._-]*$'
validate_re "LINUX_IMAGE" "${LINUX_IMAGE:-}" '^[A-Za-z0-9][A-Za-z0-9._:/-]*$'
validate_re "LINUX_HEALTH_URL" "${LINUX_HEALTH_URL:-}" '^https?://[A-Za-z0-9.:-]+(/[A-Za-z0-9._/-]*)?$'

if [[ "${ALWAYSDATA_APP_DIR:-}" == *".."* || "${ALWAYSDATA_DATA_DIR:-}" == *".."* || "${LINUX_DEPLOY_DIR:-}" == *".."* ]]; then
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

echo "==> Running local checks (lint, check, test)"
run_cmd npm run lint
run_cmd npm run check
run_cmd npm test

if ! $DRY_RUN; then
	printf '\nType "%s" to bump, tag, push, and deploy: ' "$release_tag"
	read -r confirmation
	if [[ "$confirmation" != "$release_tag" ]]; then
		echo "Aborted." >&2
		exit 1
	fi
fi

echo "==> Bumping version to $next_version and creating release commit"
run_cmd npm version "$next_version" --no-git-tag-version --ignore-scripts
run_cmd git add package.json package-lock.json
if $DRY_RUN; then
	printf '[dry-run] git commit -m "Release %s"\n' "$release_tag"
else
	git commit -m "Release $release_tag" -m "$changes"
fi
run_cmd git tag -a "$release_tag" -m "Release $release_tag"
run_cmd git push --atomic origin "$DEPLOY_BRANCH" "$release_tag"

release_short_sha="$(git rev-parse --short=7 HEAD)"

deploy_alwaysdata() {
	if [[ -z "${ALWAYSDATA_SSH_HOST:-}" ]]; then
		echo "==> Skipping AlwaysData (ALWAYSDATA_SSH_HOST is empty)"
		return 0
	fi

	local app_dir="${ALWAYSDATA_APP_DIR:-kinsena}"
	local data_dir="${ALWAYSDATA_DATA_DIR:-data}"
	local q_dir q_data_dir q_branch q_ver
	printf -v q_dir '%q' "$app_dir"
	printf -v q_data_dir '%q' "$data_dir"
	printf -v q_branch '%q' "$DEPLOY_BRANCH"
	printf -v q_ver '%q' "$release_tag"

	echo "==> Building production bundle locally for AlwaysData"
	run_cmd npm run build

	echo "==> Backing up SQLite database on AlwaysData before update"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$ALWAYSDATA_SSH_HOST" \
		"set -eu; umask 077; db=$q_data_dir/kinsena.db; if [ -f \"\$db\" ]; then mkdir -p backups; b=\"backups/kinsena-pre-${q_ver}-\$(date -u +%Y%m%dT%H%M%SZ).db\"; p=\"\$b.pending\"; sqlite3 -readonly \"\$db\" \".backup '\$p'\"; [ \"\$(sqlite3 \"\$p\" 'PRAGMA quick_check;')\" = ok ]; mv \"\$p\" \"\$b\"; ls -1t backups/kinsena-*.db 2>/dev/null | tail -n +15 | xargs -r rm -f; fi"

	echo "==> Updating repo and production dependencies on AlwaysData"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$ALWAYSDATA_SSH_HOST" \
		"cd $q_dir && git pull --ff-only origin $q_branch && npm ci --omit=dev --no-audit --no-fund"

	echo "==> Syncing build/ to AlwaysData"
	run_cmd rsync -az --delete -e "ssh ${SSH_OPTS[*]}" -- "$ROOT_DIR/build/" "$ALWAYSDATA_SSH_HOST:$app_dir/build/"

	echo "==> Restarting AlwaysData node process and waiting for old PID to exit"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$ALWAYSDATA_SSH_HOST" \
		"u=\"\$(id -un)\"; if pgrep -u \"\$u\" -f 'node server\.js' >/dev/null 2>&1; then pkill -u \"\$u\" -TERM -f 'node server\.js' || true; for _ in \$(seq 1 30); do pgrep -u \"\$u\" -f 'node server\.js' >/dev/null 2>&1 || exit 0; sleep 0.5; done; echo 'Old node server.js did not exit within 15s' >&2; exit 1; fi"

	if [[ -n "${ALWAYSDATA_URL:-}" ]]; then
		echo "==> Verifying AlwaysData HTTP response"
		if $DRY_RUN; then
			printf '[dry-run] curl -sS -L -o /dev/null %s\n' "$ALWAYSDATA_URL"
		else
			local code
			code="$(unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY && curl -sS -L --proto '=http,https' --proto-redir '=http,https' --max-redirs 5 --max-time 20 -o /dev/null -w '%{http_code}' "$ALWAYSDATA_URL")"
			echo "AlwaysData responded with HTTP $code"
			[[ "$code" == "200" ]] || { echo "AlwaysData health check failed ($code)" >&2; exit 1; }
		fi
	fi
}

deploy_linux() {
	if [[ -z "${LINUX_SSH_HOST:-}" ]]; then
		echo "==> Skipping Linux host (LINUX_SSH_HOST is empty)"
		return 0
	fi

	local deploy_dir="${LINUX_DEPLOY_DIR:-kinsena-deploy}"
	local container_name="${LINUX_CONTAINER_NAME:-kinsena}"
	local image_repo="${LINUX_IMAGE:-}"
	local q_dir q_container
	printf -v q_dir '%q' "$deploy_dir"
	printf -v q_container '%q' "$container_name"

	if [[ -n "$image_repo" ]]; then
		local tag="${image_repo}:${next_version}"
		local q_tag
		printf -v q_tag '%q' "$tag"
		echo "==> Waiting for tagged release image $tag on GHCR (timeout ${WAIT_TIMEOUT_SEC}s)"
		if ! $DRY_RUN; then
			local deadline=$((SECONDS + WAIT_TIMEOUT_SEC))
			while ! ssh "${SSH_OPTS[@]}" -- "$LINUX_SSH_HOST" "docker pull -q $q_tag >/dev/null 2>&1"; do
				if ((SECONDS >= deadline)); then
					echo "Timed out waiting for $tag" >&2
					exit 1
				fi
				sleep 20
			done
		fi
	fi

	echo "==> Backing up SQLite database on Linux host before update"
	run_cmd ssh "${SSH_OPTS[@]}" -- "$LINUX_SSH_HOST" \
		"cd $q_dir && if [ -f data/kinsena.db ] && [ -x ./backup.sh ]; then ./backup.sh; fi"

	echo "==> Pulling :stable and recreating container on Linux host"
	if $DRY_RUN; then
		printf '[dry-run] ssh %s -- %s "cd %s && docker compose pull && docker compose up -d --remove-orphans --wait --wait-timeout 120 && test healthy"\n' "${SSH_OPTS[*]}" "$LINUX_SSH_HOST" "$q_dir"
	else
		local status_line
		status_line="$(ssh "${SSH_OPTS[@]}" -- "$LINUX_SSH_HOST" \
			"cd $q_dir && docker compose pull && docker compose up -d --remove-orphans --wait --wait-timeout 120 && docker inspect $q_container --format '{{.Image}} {{.State.Health.Status}}'")"
		echo "$status_line"
		[[ "$status_line" == *" healthy" ]] || { echo "Linux container is not healthy: $status_line" >&2; exit 1; }
	fi

	if [[ -n "${LINUX_HEALTH_URL:-}" ]]; then
		echo "==> Verifying Linux HTTP response"
		if $DRY_RUN; then
			printf '[dry-run] curl -sS -L -o /dev/null %s\n' "$LINUX_HEALTH_URL"
		else
			local code
			code="$(unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY && curl -sS -L --proto '=http,https' --proto-redir '=http,https' --max-redirs 5 --max-time 20 -o /dev/null -w '%{http_code}' "$LINUX_HEALTH_URL")"
			echo "Linux host responded with HTTP $code"
			[[ "$code" == "200" ]] || { echo "Linux host health check failed ($code)" >&2; exit 1; }
		fi
	fi
}

if [[ "$TARGET" == "all" || "$TARGET" == "alwaysdata" ]]; then
	deploy_alwaysdata
fi

if [[ "$TARGET" == "all" || "$TARGET" == "linux" ]]; then
	deploy_linux
fi

echo "Released and deployed $release_tag ($release_short_sha)."
