#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Bubblewrap (bwrap) Agent Workspace Sandbox
# Isolates AI coding agents (Claude Code, OpenCode, Codex, etc.) so they can ONLY write to
# the target project workspace and NEVER read ~/.ssh, ~/.gnupg, ~/.aws, or modify system files.
#
# Usage:
#   aether-sandbox.sh [--no-net] <workspace-dir> -- <command> [args...]

UNSHARE_NET=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-net)
      UNSHARE_NET=1
      shift
      ;;
    -h|--help)
      echo "Usage: aether-sandbox.sh [--no-net] <workspace-dir> -- <command> [args...]"
      exit 0
      ;;
    *)
      break
      ;;
  esac
done

if [[ $# -lt 3 || "$2" != "--" ]]; then
  echo "error: expected '<workspace-dir> -- <command> [args...]'" >&2
  exit 2
fi

WORKSPACE_DIR="$(realpath -m "$1")"
shift 2

if [[ ! -d "${WORKSPACE_DIR}" ]]; then
  echo "error: workspace directory does not exist: ${WORKSPACE_DIR}" >&2
  exit 1
fi

case "${WORKSPACE_DIR}" in
  /|/etc|/etc/*|/root|/root/*|*/.ssh|*/.ssh/*|*/.gnupg|*/.gnupg/*|*/.aws|*/.aws/*)
    echo "error: refused to mount sensitive directory in sandbox: ${WORKSPACE_DIR}" >&2
    exit 1
    ;;
esac

if ! command -v bwrap >/dev/null 2>&1; then
  echo "error: bubblewrap (bwrap) is not installed" >&2
  exit 1
fi

BWRAP_ARGS=(
  --die-with-parent
  --new-session
  --unshare-pid
  --unshare-ipc
  --unshare-uts
  --ro-bind /usr /usr
  --ro-bind /etc /etc
  --proc /proc
  --dev /dev
  --tmpfs /tmp
  --tmpfs /run
  --tmpfs "${HOME}"
  --bind "${WORKSPACE_DIR}" "${WORKSPACE_DIR}"
  --chdir "${WORKSPACE_DIR}"
  --setenv AIOS_SANDBOXED 1
  --setenv HOME "${HOME}"
)

for sysdir in /bin /sbin /lib /lib64 /opt/aios; do
  if [[ -e "${sysdir}" ]]; then
    BWRAP_ARGS+=(--ro-bind "${sysdir}" "${sysdir}")
  fi
done

if [[ "${UNSHARE_NET}" -eq 1 ]]; then
  BWRAP_ARGS+=(--unshare-net)
fi

exec bwrap "${BWRAP_ARGS[@]}" "$@"
