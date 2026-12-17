#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS Wayland Session Launcher (invoked by greetd).
# Uses Niri when installed, otherwise falls back cleanly to wlroots-based labwc
# launching the native GTK4 wlr-layer-shell Ambient AI Shell.

export XDG_SESSION_TYPE=wayland
export XDG_CURRENT_DESKTOP=aios
export AIOS_BRIDGE_ADDR="${AIOS_BRIDGE_ADDR:-127.0.0.1:7420}"

if command -v niri >/dev/null 2>&1; then
  exec niri --config /etc/aios/niri/config.kdl
fi

exec labwc -s "/opt/aios/bin/aios-shell-host --dist-dir /opt/aios/shell --layer overlay"
