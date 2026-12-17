#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

WITH_SHELL=false
for arg in "$@"; do
  case "$arg" in
    --with-shell)
      WITH_SHELL=true
      ;;
    -h|--help)
      cat <<'EOF'
Usage: scripts/dev-up.sh [--with-shell]

Builds the AI-Native OS Rust workspace and starts:
  - memoryd     (/tmp/aios-memory.sock)
  - voiced      (/tmp/aios-voiced.sock)
  - os-agentd   (/tmp/aios-agent.sock)
  - aios-bridge (ws://127.0.0.1:7420/rpc)

Options:
  --with-shell  Also launch the Vite ai-shell frontend on http://127.0.0.1:5173
EOF
      exit 0
      ;;
    *)
      echo "Unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

export AIOS_MEMORY_SOCK="${AIOS_MEMORY_SOCK:-/tmp/aios-memory.sock}"
export AIOS_VOICED_SOCK="${AIOS_VOICED_SOCK:-/tmp/aios-voiced.sock}"
export AIOS_AGENT_SOCK="${AIOS_AGENT_SOCK:-/tmp/aios-agent.sock}"
export AIOS_BRIDGE_ADDR="${AIOS_BRIDGE_ADDR:-127.0.0.1:7420}"
export AIOS_SURFACE_CTL="${AIOS_SURFACE_CTL:-$ROOT_DIR/compositor/scripts/surface-ctl.sh}"
export RUST_LOG="${RUST_LOG:-info}"

PIDS=()

cleanup() {
  local exit_code=$?
  trap - EXIT INT TERM
  if [[ ${#PIDS[@]} -gt 0 ]]; then
    echo ""
    echo "[dev-up] Shutting down AI-Native OS services..."
    for pid in "${PIDS[@]}"; do
      if kill -0 "$pid" 2>/dev/null; then
        kill "$pid" 2>/dev/null || true
      fi
    done
    wait "${PIDS[@]}" 2>/dev/null || true
  fi
  exit "$exit_code"
}

trap cleanup EXIT INT TERM

wait_for_socket() {
  local sock="$1"
  local label="$2"
  for _ in $(seq 1 50); do
    if [[ -S "$sock" ]]; then
      return 0
    fi
    sleep 0.1
  done
  echo "[dev-up] Warning: timed out waiting for $label socket at $sock" >&2
}

echo "[dev-up] Building workspace binaries..."
cargo build --workspace

BIN_DIR="$ROOT_DIR/target/debug"

rm -f "$AIOS_MEMORY_SOCK" "$AIOS_VOICED_SOCK" "$AIOS_AGENT_SOCK"

echo "[dev-up] Starting memoryd..."
"$BIN_DIR/memoryd" &
PIDS+=($!)
wait_for_socket "$AIOS_MEMORY_SOCK" "memoryd"

echo "[dev-up] Starting voiced..."
"$BIN_DIR/voiced" &
PIDS+=($!)
wait_for_socket "$AIOS_VOICED_SOCK" "voiced"

echo "[dev-up] Starting os-agentd..."
"$BIN_DIR/os-agentd" &
PIDS+=($!)
wait_for_socket "$AIOS_AGENT_SOCK" "os-agentd"

echo "[dev-up] Starting aios-bridge..."
"$BIN_DIR/aios-bridge" &
PIDS+=($!)

if [[ "$WITH_SHELL" == "true" ]]; then
  if command -v npm >/dev/null 2>&1; then
    echo "[dev-up] Starting ai-shell frontend..."
    (cd "$ROOT_DIR/shell/ai-shell" && npm run dev) &
    PIDS+=($!)
  else
    echo "[dev-up] Warning: npm not found; skipping --with-shell" >&2
  fi
fi

echo ""
echo "=========================================="
echo " AI-Native OS Dev Stack Running"
echo "=========================================="
echo " WebSocket Bridge : ws://${AIOS_BRIDGE_ADDR}/rpc"
echo " os-agentd UDS    : ${AIOS_AGENT_SOCK}"
echo " voiced UDS       : ${AIOS_VOICED_SOCK}"
echo " memoryd UDS      : ${AIOS_MEMORY_SOCK}"
if [[ "$WITH_SHELL" == "true" ]]; then
  echo " ai-shell UI      : http://127.0.0.1:5173"
fi
echo " Press Ctrl-C to stop all services."
echo "=========================================="
echo ""

wait "${PIDS[@]}"
