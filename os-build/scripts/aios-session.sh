#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS Wayland Session Launcher (invoked by greetd).
# 1. Enforces pure Wayland + Light Liquid Glass theme defaults + gtk4-layer-shell preload.
# 2. Ensures core AIOS daemons (memoryd, voiced, os-agentd, aios-bridge) are live before shell connect.
# 3. Launches aios-shell-host on the `bottom` layer (100% fullscreen) so real apps open cleanly above it.

export XDG_SESSION_TYPE=wayland
export XDG_CURRENT_DESKTOP=aios
export GDK_BACKEND=wayland
export GTK_THEME=Adwaita:light
export QT_QPA_PLATFORM="wayland;xcb"
export ELECTRON_OZONE_PLATFORM_HINT=auto
export MOZ_ENABLE_WAYLAND=1
export AIOS_RUN_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aios"
export AIOS_AGENT_SOCK="${AIOS_RUN_DIR}/agent.sock"
export AIOS_VOICED_SOCK="${AIOS_RUN_DIR}/voiced.sock"
export AIOS_MEMORY_SOCK="${AIOS_RUN_DIR}/memory.sock"
export AIOS_BRIDGE_ADDR="${AIOS_BRIDGE_ADDR:-127.0.0.1:7420}"
export AIOS_SURFACE_CTL="/opt/aios/bin/surface-ctl.sh"

mkdir -p "${AIOS_RUN_DIR}"

# Export user's 0600 AI Secrets Vault into session environment for installed coding agents
if [[ -r "${HOME}/.config/aios/agent-env.sh" ]]; then
  # shellcheck disable=SC1091
  . "${HOME}/.config/aios/agent-env.sh"
fi

# Start core user daemons via systemd --user if available, else launch directly in background
if command -v systemctl >/dev/null 2>&1 && systemctl --user status >/dev/null 2>&1; then
  systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP GTK_THEME AIOS_RUN_DIR AIOS_AGENT_SOCK AIOS_VOICED_SOCK AIOS_MEMORY_SOCK AIOS_BRIDGE_ADDR AIOS_SURFACE_CTL 2>/dev/null || true
  systemctl --user start memoryd.service voiced.service os-agentd.service aios-bridge.service 2>/dev/null || true
else
  pgrep -x memoryd >/dev/null 2>&1 || /opt/aios/bin/memoryd >/tmp/aios-memoryd.log 2>&1 &
  pgrep -x voiced >/dev/null 2>&1 || /opt/aios/bin/voiced >/tmp/aios-voiced.log 2>&1 &
  pgrep -x os-agentd >/dev/null 2>&1 || /opt/aios/bin/os-agentd >/tmp/aios-agentd.log 2>&1 &
  pgrep -x aios-bridge >/dev/null 2>&1 || /opt/aios/bin/aios-bridge >/tmp/aios-bridge.log 2>&1 &
fi

LAYER_SO="/usr/lib/x86_64-linux-gnu/libgtk4-layer-shell.so.0"
if [[ -f "${LAYER_SO}" ]]; then
  export LD_PRELOAD="${LAYER_SO}${LD_PRELOAD:+:${LD_PRELOAD}}"
fi

if command -v niri >/dev/null 2>&1; then
  exec niri --config /etc/aios/niri/config.kdl
fi

exec labwc -C /etc/aios/labwc -s "/opt/aios/bin/aios-shell-host --dist-dir /opt/aios/shell --layer bottom --exclusive-zone -1"
