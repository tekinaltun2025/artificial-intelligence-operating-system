#!/usr/bin/env bash
set -euo pipefail

# AI-Native OS Compositor Surface Controller
# Wraps `niri msg` IPC + Flatpak launch + JSON-RPC socket notifications.

RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
AIOS_RUN_DIR="${RUNTIME_DIR}/aios"
AGENT_SOCK="${AIOS_RUN_DIR}/agent.sock"
VOICED_SOCK="${AIOS_RUN_DIR}/voiced.sock"

usage() {
  cat <<'EOF'
Usage:
  surface-ctl.sh mode <ambient|split|immersive> [left_70|right_70|fullscreen]
  surface-ctl.sh launch <flatpak-app-id> [target-path] [left_70|right_70|fullscreen]
  surface-ctl.sh close <app-id>
  surface-ctl.sh ptt-start
  surface-ctl.sh ptt-stop
  surface-ctl.sh ptt-toggle
  surface-ctl.sh palette-toggle
  surface-ctl.sh lock
  surface-ctl.sh status
EOF
}

require_niri() {
  if ! command -v niri >/dev/null 2>&1; then
    echo "error: niri binary not found in PATH" >&2
    return 1
  fi
}

send_uds_rpc() {
  local sock="$1"
  local method="$2"
  local params="$3"

  if [[ ! -S "$sock" ]]; then
    return 0
  fi

  local payload
  payload=$(printf '{"jsonrpc":"2.0","id":"ctl-%s","method":"%s","params":%s}\n' \
    "$(date +%s%N)" "$method" "$params")

  if command -v socat >/dev/null 2>&1; then
    printf '%s' "$payload" | socat - UNIX-CONNECT:"$sock" >/dev/null 2>&1 || true
  elif command -v python3 >/dev/null 2>&1; then
    python3 - "$sock" "$payload" <<'PY' >/dev/null 2>&1 || true
import socket, sys
sock_path, msg = sys.argv[1], sys.argv[2]
with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
    s.settimeout(1.0)
    s.connect(sock_path)
    s.sendall(msg.encode("utf-8"))
PY
  fi
}

set_mode() {
  local mode="$1"
  local layout="${2:-left_70}"
  local has_niri=false
  if [[ -n "${NIRI_SOCKET:-}" ]] && command -v niri >/dev/null 2>&1; then
    has_niri=true
  fi

  case "$mode" in
    ambient)
      if [[ "$has_niri" == "true" ]]; then
        niri msg action focus-workspace 2 >/dev/null 2>&1 || true
      fi
      send_uds_rpc "$AGENT_SOCK" "surface.command" '{"action":"set_mode","mode":"ambient"}'
      ;;
    split)
      if [[ "$has_niri" == "true" ]]; then
        niri msg action focus-workspace 1 >/dev/null 2>&1 || true
        if [[ "$layout" == "right_70" ]]; then
          niri msg action move-column-right >/dev/null 2>&1 || true
        else
          niri msg action move-column-left >/dev/null 2>&1 || true
        fi
        niri msg action set-column-width "70%" >/dev/null 2>&1 || true
      fi
      send_uds_rpc "$AGENT_SOCK" "surface.command" '{"action":"set_mode","mode":"split"}'
      ;;
    immersive)
      if [[ "$has_niri" == "true" ]]; then
        niri msg action focus-workspace 1 >/dev/null 2>&1 || true
        niri msg action set-column-width "100%" >/dev/null 2>&1 || true
        niri msg action fullscreen-window >/dev/null 2>&1 || true
      fi
      send_uds_rpc "$AGENT_SOCK" "surface.command" '{"action":"set_mode","mode":"immersive"}'
      ;;
    *)
      echo "error: unknown mode '$mode' (expected ambient|split|immersive)" >&2
      exit 2
      ;;
  esac
}

launch_app() {
  local app_id="$1"
  local target="${2:-}"
  local layout="${3:-left_70}"

  if [[ -n "${NIRI_SOCKET:-}" ]] && command -v niri >/dev/null 2>&1; then
    niri msg action focus-workspace 1 >/dev/null 2>&1 || true
  fi

  # Map known app IDs to native binaries when available, falling back to Flatpak.
  export PATH="${HOME}/.local/bin:/usr/local/bin:/usr/bin:/bin:${PATH}"
  local native_bin=""
  case "$app_id" in
    foot|terminal) native_bin="foot" ;;
    ghostty) native_bin="ghostty" ;;
    zed) native_bin="zed" ;;
    zen-browser|zen) native_bin="zen-browser" ;;
    yazi) native_bin="foot" ; target="-e yazi" ;;
    org.gnome.Evince|evince) native_bin="evince" ;;
    google-chrome|chrome) native_bin="google-chrome" ;;
    chromium) native_bin="chromium" ;;
    code|vscode) native_bin="code" ;;
    htop) native_bin="foot" ; target="-e htop" ;;
    org.remmina.Remmina|remmina) native_bin="remmina" ;;
    gparted) native_bin="gparted" ;;
    ghex|hex) native_bin="ghex" ;;
    lm-studio) native_bin="lm-studio" ;;
    jan) native_bin="jan" ;;
    anything-llm) native_bin="anything-llm" ;;
    pavucontrol|audio-settings) native_bin="pavucontrol" ;;
    wdisplays|display-settings) native_bin="wdisplays" ;;
    blueman-manager|bluetooth-settings) native_bin="blueman-manager" ;;
    nm-connection-editor|network-settings) native_bin="nm-connection-editor" ;;
    gnome-disks|disk-settings) native_bin="gnome-disks" ;;
    baobab|disk-usage) native_bin="baobab" ;;
    hardinfo2|hardware-info) native_bin="hardinfo2" ;;
    system-config-printer|printer-settings) native_bin="system-config-printer" ;;
    sandbox-terminal)
      if [[ -x /opt/aios/bin/aether-sandbox.sh && -n "$target" ]]; then
        nohup foot -e /opt/aios/bin/aether-sandbox.sh "$target" -- bash >/dev/null 2>&1 &
        return 0
      fi
      native_bin="foot"
      ;;
    *)
      if command -v "$app_id" >/dev/null 2>&1; then
        native_bin="$app_id"
      fi
      ;;
  esac

  if [[ -n "$native_bin" ]] && command -v "$native_bin" >/dev/null 2>&1; then
    if [[ "$app_id" == "htop" || "$app_id" == "yazi" ]]; then
      nohup foot -e "$app_id" >/dev/null 2>&1 &
    elif [[ -n "$target" ]]; then
      nohup "$native_bin" "$target" >/dev/null 2>&1 &
    else
      nohup "$native_bin" >/dev/null 2>&1 &
    fi
  elif command -v flatpak >/dev/null 2>&1; then
    if [[ -n "$target" ]]; then
      nohup flatpak run "$app_id" "$target" >/dev/null 2>&1 &
    else
      nohup flatpak run "$app_id" >/dev/null 2>&1 &
    fi
  else
    echo "error: app '$app_id' is not installed" >&2
    exit 1
  fi

  if [[ "$layout" == "fullscreen" ]]; then
    set_mode "immersive" "$layout"
  else
    set_mode "split" "$layout"
  fi
}

close_app() {
  local app_id="$1"
  if [[ -n "${NIRI_SOCKET:-}" ]] && command -v niri >/dev/null 2>&1; then
    niri msg action close-window >/dev/null 2>&1 || true
  fi
  send_uds_rpc "$AGENT_SOCK" "surface.command" \
    "$(printf '{"action":"close_embedded","app_id":"%s"}' "$app_id")"
}

lock_session() {
  if command -v swaylock >/dev/null 2>&1; then
    exec swaylock -f \
      --color edf3ff \
      --inside-color ffffffe6 \
      --ring-color 2563eb \
      --text-color 0f172a \
      --key-hl-color 059669 \
      --bs-hl-color dc2626 \
      --line-color 00000000 \
      --separator-color 00000000 \
      --ring-ver-color 059669 \
      --inside-ver-color ecfdf5e6 \
      --ring-wrong-color dc2626 \
      --inside-wrong-color fef2f2e6 \
      --indicator-radius 88 \
      --indicator-thickness 7
  fi
  echo "error: swaylock is not installed" >&2
  return 1
}

cmd="${1:-}"
case "$cmd" in
  mode)
    [[ $# -ge 2 ]] || { usage; exit 2; }
    set_mode "$2" "${3:-left_70}"
    ;;
  launch)
    [[ $# -ge 2 ]] || { usage; exit 2; }
    launch_app "$2" "${3:-}" "${4:-left_70}"
    ;;
  close)
    [[ $# -ge 2 ]] || { usage; exit 2; }
    close_app "$2"
    ;;
  ptt-start)
    send_uds_rpc "$VOICED_SOCK" "voice.ptt_start" '{}'
    ;;
  ptt-stop)
    send_uds_rpc "$VOICED_SOCK" "voice.ptt_stop" '{}'
    ;;
  ptt-toggle)
    send_uds_rpc "$VOICED_SOCK" "voice.ptt_start" '{}'
    ;;
  palette-toggle)
    send_uds_rpc "$AGENT_SOCK" "surface.command" '{"action":"set_mode","mode":"ambient"}'
    ;;
  lock)
    lock_session
    ;;
  status)
    require_niri
    niri msg -j workspaces
    niri msg -j windows
    ;;
  *)
    usage
    exit 2
    ;;
esac
