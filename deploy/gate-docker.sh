#!/usr/bin/env bash
# Forced-command gate for Docker Compose SSH hosts (~/.ssh/authorized_keys: restrict,command="$HOME/kinsena-deploy/deploy-gate.sh")
set -euo pipefail

IMAGE_REPO="${KINSENA_IMAGE_REPO:-ghcr.io/raquezha/kinsena}"
DEPLOY_DIR="${KINSENA_DEPLOY_DIR:-$HOME/kinsena-deploy}"
CONTAINER_NAME="${KINSENA_CONTAINER_NAME:-kinsena}"

cmd="${SSH_ORIGINAL_COMMAND:-}"

case "$cmd" in
	pull-tag\ [0-9]*.[0-9]*.[0-9]*)
		ver="${cmd#pull-tag }"
		if [[ ! "$ver" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
			echo "Invalid version" >&2
			exit 1
		fi
		docker pull -q "${IMAGE_REPO}:${ver}" >/dev/null 2>&1
		;;
	backup)
		cd "$DEPLOY_DIR"
		if [[ -f data/kinsena.db && -x ./backup.sh ]]; then
			./backup.sh
		fi
		;;
	deploy)
		cd "$DEPLOY_DIR"
		docker compose pull
		docker compose up -d --remove-orphans --wait --wait-timeout 120
		docker inspect "$CONTAINER_NAME" --format "{{.Image}} {{.State.Health.Status}}"
		;;
	*)
		echo "Disallowed deploy command" >&2
		exit 1
		;;
esac
