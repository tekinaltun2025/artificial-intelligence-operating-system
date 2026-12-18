#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS Wayland Session Launcher (invoked by greetd).
# Enforces native Wayland + Light Liquid Glass theme defaults across all GUI apps.

export XDG_SESSION_TYPE=wayland
export XDG_CURRENT_DESKTOP=aios
export GDK_BACKEND=wayland,x11
export GTK_THEME=Adwaita:light
export QT_QPA_PLATFORM="wayland;xcb"
export ELECTRON_OZONE_PLATFORM_HINT=auto
export MOZ_ENABLE_WAYLAND=1
export AIOS_BRIDGE_ADDR="${AIOS_BRIDGE_ADDR:-127.0.0.1:7420}"

if command -v niri >/dev/null 2>&1; then
  exec niri --config /etc/aios/niri/config.kdl
fi

exec labwc -s "/opt/aios/bin/aios-shell-host --dist-dir /opt/aios/shell --layer overlay"
