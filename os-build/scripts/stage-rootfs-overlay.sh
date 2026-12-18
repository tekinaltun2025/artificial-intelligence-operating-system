#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Reproducible Rootfs Overlay Staging Script
# Populates os-build/staging/rootfs/ with compiled Rust daemons, AI-Shell bundle,
# Niri compositor config, PipeWire AEC config, greetd auto-login, branding, and systemd user units.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${OS_BUILD_DIR}/.." && pwd)"
STAGE_ROOT="${OS_BUILD_DIR}/staging/rootfs"
PROFILE="${AIOS_BUILD_PROFILE:-auto}"

usage() {
  cat <<'EOF'
Usage: stage-rootfs-overlay.sh [--profile auto|release|debug]

Populates os-build/staging/rootfs/ with the target Aether AI OS filesystem overlay.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      PROFILE="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument '$1'" >&2
      usage >&2
      exit 2
      ;;
  esac
done

case "$PROFILE" in
  auto|release|debug) ;;
  *)
    echo "error: invalid profile '$PROFILE' (expected auto|release|debug)" >&2
    exit 2
    ;;
esac

resolve_binary() {
  local bin_name="$1"
  local rel_path="${REPO_ROOT}/target/release/${bin_name}"
  local dbg_path="${REPO_ROOT}/target/debug/${bin_name}"

  case "$PROFILE" in
    release)
      [[ -x "$rel_path" ]] && { printf '%s\n' "$rel_path"; return 0; }
      ;;
    debug)
      [[ -x "$dbg_path" ]] && { printf '%s\n' "$dbg_path"; return 0; }
      ;;
    auto)
      if [[ -x "$rel_path" ]]; then
        printf '%s\n' "$rel_path"
        return 0
      elif [[ -x "$dbg_path" ]]; then
        printf '%s\n' "$dbg_path"
        return 0
      fi
      ;;
  esac

  echo "error: compiled binary '$bin_name' not found for profile '$PROFILE'." >&2
  echo "Build Rust workspace first: (cd ${REPO_ROOT} && cargo build --release)" >&2
  return 1
}

SHELL_DIST="${REPO_ROOT}/shell/ai-shell/dist"
if [[ ! -f "${SHELL_DIST}/index.html" ]]; then
  echo "error: ai-shell dist bundle not found at '${SHELL_DIST}'." >&2
  echo "Build it first: (cd ${REPO_ROOT}/shell/ai-shell && npm run build)" >&2
  exit 1
fi

NIRI_CFG="${REPO_ROOT}/compositor/niri/config.kdl"
LABWC_RC="${REPO_ROOT}/compositor/labwc/rc.xml"
LABWC_AUTOSTART="${REPO_ROOT}/compositor/labwc/autostart"
SURFACE_CTL="${REPO_ROOT}/compositor/scripts/surface-ctl.sh"
SESSION_BIN="${OS_BUILD_DIR}/scripts/aios-session.sh"
RUN_LLAMA_BIN="${OS_BUILD_DIR}/scripts/run-llama-server.sh"
FETCH_MODELS_BIN="${OS_BUILD_DIR}/scripts/fetch-models.sh"
CLIPBOARD_WATCH_BIN="${OS_BUILD_DIR}/scripts/aios-clipboard-watch.sh"
SANDBOX_BIN="${OS_BUILD_DIR}/scripts/aether-sandbox.sh"
SNAPSHOT_BIN="${OS_BUILD_DIR}/scripts/aether-snapshot.sh"
SEMANTIC_FS_BIN="${OS_BUILD_DIR}/scripts/aether-semantic-fs.sh"
INSTALL_DISK_BIN="${OS_BUILD_DIR}/scripts/install-to-disk.sh"
LOGIND_CONF="${OS_BUILD_DIR}/theme/logind/10-aether-laptop.conf"
PKG_CATALOG="${OS_BUILD_DIR}/catalog/packages.json"
PKG_INSTALLER="${OS_BUILD_DIR}/scripts/aether-pkg-installer.sh"
PIPEWIRE_AEC="${OS_BUILD_DIR}/pipewire/99-aios-aec.conf"
GREETD_CFG="${OS_BUILD_DIR}/greetd/config.toml"
OS_RELEASE="${OS_BUILD_DIR}/branding/os-release"
OS_ISSUE="${OS_BUILD_DIR}/branding/issue"
SYSTEMD_DIR="${OS_BUILD_DIR}/systemd"
SYSUPDATE_DIR="${OS_BUILD_DIR}/sysupdate"
THEME_DIR="${OS_BUILD_DIR}/theme"

APPARMOR_DIR="${OS_BUILD_DIR}/apparmor"
APPARMOR_PROFILES=(
  opt.aios.bin.voiced
  opt.aios.bin.memoryd
  opt.aios.bin.os-agentd
  opt.aios.bin.aios-bridge
  opt.aios.bin.aios-shell-host
)

REQUIRED_FILES=(
  "$NIRI_CFG"
  "$LABWC_RC"
  "$LABWC_AUTOSTART"
  "$SURFACE_CTL"
  "$SESSION_BIN"
  "$RUN_LLAMA_BIN"
  "$FETCH_MODELS_BIN"
  "$CLIPBOARD_WATCH_BIN"
  "$SANDBOX_BIN"
  "$SNAPSHOT_BIN"
  "$SEMANTIC_FS_BIN"
  "$INSTALL_DISK_BIN"
  "$LOGIND_CONF"
  "$PKG_CATALOG"
  "$PKG_INSTALLER"
  "$PIPEWIRE_AEC"
  "$GREETD_CFG"
  "$OS_RELEASE"
  "$OS_ISSUE"
  "${SYSTEMD_DIR}/voiced.service"
  "${SYSTEMD_DIR}/memoryd.service"
  "${SYSTEMD_DIR}/os-agentd.service"
  "${SYSTEMD_DIR}/aios-bridge.service"
  "${SYSTEMD_DIR}/ai-shell.service"
  "${SYSTEMD_DIR}/llama-server.service"
  "${SYSTEMD_DIR}/aether-compositor.service"
  "${APPARMOR_DIR}/opt.aios.bin.voiced"
  "${APPARMOR_DIR}/opt.aios.bin.memoryd"
  "${APPARMOR_DIR}/opt.aios.bin.os-agentd"
  "${APPARMOR_DIR}/opt.aios.bin.aios-bridge"
  "${APPARMOR_DIR}/opt.aios.bin.aios-shell-host"
  "${SYSUPDATE_DIR}/10-aether-root.conf"
  "${SYSUPDATE_DIR}/20-aether-uki.conf"
  "${THEME_DIR}/gtk-3.0/settings.ini"
  "${THEME_DIR}/gtk-3.0/gtk.css"
  "${THEME_DIR}/gtk-4.0/settings.ini"
  "${THEME_DIR}/gtk-4.0/gtk.css"
  "${THEME_DIR}/fontconfig/65-aether-fonts.conf"
  "${THEME_DIR}/foot/foot.ini"
  "${THEME_DIR}/ghostty/config"
  "${THEME_DIR}/vscode/settings.json"
  "${THEME_DIR}/chrome/aether-light-policy.json"
  "${THEME_DIR}/dconf/01-aether-light"
  "${THEME_DIR}/dconf/user-profile"
)

for req in "${REQUIRED_FILES[@]}"; do
  if [[ ! -f "$req" ]]; then
    echo "error: required overlay source file missing: '$req'" >&2
    exit 1
  fi
done

# Start from a clean reproducible staging tree
rm -rf "${STAGE_ROOT}"
install -d -m 0755 \
  "${STAGE_ROOT}/opt/aios/bin" \
  "${STAGE_ROOT}/opt/aios/shell" \
  "${STAGE_ROOT}/etc/aios/niri" \
  "${STAGE_ROOT}/etc/aios/labwc" \
  "${STAGE_ROOT}/etc/apparmor.d" \
  "${STAGE_ROOT}/etc/pipewire/pipewire.conf.d" \
  "${STAGE_ROOT}/etc/greetd" \
  "${STAGE_ROOT}/etc/systemd/logind.conf.d" \
  "${STAGE_ROOT}/etc/profile.d" \
  "${STAGE_ROOT}/usr/lib/systemd/user" \
  "${STAGE_ROOT}/usr/lib/sysupdate.d" \
  "${STAGE_ROOT}/etc/gtk-3.0" \
  "${STAGE_ROOT}/etc/gtk-4.0" \
  "${STAGE_ROOT}/etc/fonts/conf.d" \
  "${STAGE_ROOT}/etc/xdg/foot" \
  "${STAGE_ROOT}/etc/dconf/profile" \
  "${STAGE_ROOT}/etc/dconf/db/local.d" \
  "${STAGE_ROOT}/etc/opt/chrome/policies/managed" \
  "${STAGE_ROOT}/etc/chromium/policies/managed" \
  "${STAGE_ROOT}/etc/skel/.config/gtk-3.0" \
  "${STAGE_ROOT}/etc/skel/.config/gtk-4.0" \
  "${STAGE_ROOT}/etc/skel/.config/foot" \
  "${STAGE_ROOT}/etc/skel/.config/ghostty" \
  "${STAGE_ROOT}/etc/skel/.config/Code/User"

# 1. Compiled Rust daemon & shell-host binaries
BINARIES=(voiced memoryd os-agentd aios-bridge aios-shell-host aetherctl aether-compositor)
declare -A BINARY_SOURCES=()
for bin in "${BINARIES[@]}"; do
  src_bin="$(resolve_binary "$bin")"
  BINARY_SOURCES["$bin"]="$src_bin"
  install -m 0755 "$src_bin" "${STAGE_ROOT}/opt/aios/bin/${bin}"
done

# 2. Frontend AI-Shell static bundle (/opt/aios/shell/)
cp -a "${SHELL_DIST}/." "${STAGE_ROOT}/opt/aios/shell/"

# 3. Compositor, session launcher & surface control
install -m 0644 "$NIRI_CFG" "${STAGE_ROOT}/etc/aios/niri/config.kdl"
install -m 0644 "$LABWC_RC" "${STAGE_ROOT}/etc/aios/labwc/rc.xml"
install -m 0755 "$LABWC_AUTOSTART" "${STAGE_ROOT}/etc/aios/labwc/autostart"
install -m 0755 "$SURFACE_CTL" "${STAGE_ROOT}/opt/aios/bin/surface-ctl.sh"
install -m 0755 "$SESSION_BIN" "${STAGE_ROOT}/opt/aios/bin/aios-session"
install -m 0755 "$RUN_LLAMA_BIN" "${STAGE_ROOT}/opt/aios/bin/run-llama-server.sh"
install -m 0755 "$FETCH_MODELS_BIN" "${STAGE_ROOT}/opt/aios/bin/fetch-models.sh"
install -m 0755 "$CLIPBOARD_WATCH_BIN" "${STAGE_ROOT}/opt/aios/bin/aios-clipboard-watch.sh"
install -m 0755 "$SANDBOX_BIN" "${STAGE_ROOT}/opt/aios/bin/aether-sandbox.sh"
install -m 0755 "$SNAPSHOT_BIN" "${STAGE_ROOT}/opt/aios/bin/aether-snapshot.sh"
install -m 0755 "$SEMANTIC_FS_BIN" "${STAGE_ROOT}/opt/aios/bin/aether-semantic-fs.sh"
install -m 0755 "$INSTALL_DISK_BIN" "${STAGE_ROOT}/opt/aios/bin/install-to-disk.sh"
install -m 0755 "$PKG_INSTALLER" "${STAGE_ROOT}/opt/aios/bin/aether-pkg-installer.sh"
install -m 0644 "$PKG_CATALOG" "${STAGE_ROOT}/etc/aios/packages.json"
install -m 0644 "$LOGIND_CONF" "${STAGE_ROOT}/etc/systemd/logind.conf.d/10-aether-laptop.conf"
cat <<'EOF' > "${STAGE_ROOT}/etc/profile.d/aether-vault-env.sh"
# Aether AI OS — Source user's 0600 AI Secrets Vault exports if present
if [ -n "${HOME:-}" ] && [ -r "${HOME}/.config/aios/agent-env.sh" ]; then
  . "${HOME}/.config/aios/agent-env.sh"
fi
EOF
chmod 0644 "${STAGE_ROOT}/etc/profile.d/aether-vault-env.sh"

# 4. PipeWire WebRTC AEC configuration
install -m 0644 "$PIPEWIRE_AEC" "${STAGE_ROOT}/etc/pipewire/pipewire.conf.d/99-aios-aec.conf"

# 5. greetd auto-login & OS branding
install -m 0644 "$GREETD_CFG" "${STAGE_ROOT}/etc/greetd/config.toml"
install -m 0644 "$OS_RELEASE" "${STAGE_ROOT}/etc/os-release"
install -m 0644 "$OS_ISSUE" "${STAGE_ROOT}/etc/issue"
install -m 0644 "$OS_ISSUE" "${STAGE_ROOT}/etc/issue.net"

# 6. systemd user service units
for unit in voiced.service memoryd.service os-agentd.service aios-bridge.service ai-shell.service llama-server.service aether-compositor.service; do
  install -m 0644 "${SYSTEMD_DIR}/${unit}" "${STAGE_ROOT}/usr/lib/systemd/user/${unit}"
done

# 7. AppArmor LSM confinement profiles
for profile in "${APPARMOR_PROFILES[@]}"; do
  install -m 0644 "${APPARMOR_DIR}/${profile}" "${STAGE_ROOT}/etc/apparmor.d/${profile}"
done

# 8. systemd-sysupdate A/B atomic update definitions
install -m 0644 "${SYSUPDATE_DIR}/10-aether-root.conf" "${STAGE_ROOT}/usr/lib/sysupdate.d/10-aether-root.conf"
install -m 0644 "${SYSUPDATE_DIR}/20-aether-uki.conf" "${STAGE_ROOT}/usr/lib/sysupdate.d/20-aether-uki.conf"

# 9. System-wide Light Liquid Glass theme & Inter typography for 3rd-party GUI/CLI apps
install -m 0644 "${THEME_DIR}/gtk-3.0/settings.ini" "${STAGE_ROOT}/etc/gtk-3.0/settings.ini"
install -m 0644 "${THEME_DIR}/gtk-3.0/gtk.css" "${STAGE_ROOT}/etc/gtk-3.0/gtk.css"
install -m 0644 "${THEME_DIR}/gtk-4.0/settings.ini" "${STAGE_ROOT}/etc/gtk-4.0/settings.ini"
install -m 0644 "${THEME_DIR}/gtk-4.0/gtk.css" "${STAGE_ROOT}/etc/gtk-4.0/gtk.css"
install -m 0644 "${THEME_DIR}/fontconfig/65-aether-fonts.conf" "${STAGE_ROOT}/etc/fonts/conf.d/65-aether-fonts.conf"
install -m 0644 "${THEME_DIR}/foot/foot.ini" "${STAGE_ROOT}/etc/xdg/foot/foot.ini"
install -m 0644 "${THEME_DIR}/dconf/user-profile" "${STAGE_ROOT}/etc/dconf/profile/user"
install -m 0644 "${THEME_DIR}/dconf/01-aether-light" "${STAGE_ROOT}/etc/dconf/db/local.d/01-aether-light"
install -m 0644 "${THEME_DIR}/chrome/aether-light-policy.json" "${STAGE_ROOT}/etc/opt/chrome/policies/managed/aether-light-policy.json"
install -m 0644 "${THEME_DIR}/chrome/aether-light-policy.json" "${STAGE_ROOT}/etc/chromium/policies/managed/aether-light-policy.json"

install -m 0644 "${THEME_DIR}/gtk-3.0/settings.ini" "${STAGE_ROOT}/etc/skel/.config/gtk-3.0/settings.ini"
install -m 0644 "${THEME_DIR}/gtk-3.0/gtk.css" "${STAGE_ROOT}/etc/skel/.config/gtk-3.0/gtk.css"
install -m 0644 "${THEME_DIR}/gtk-4.0/settings.ini" "${STAGE_ROOT}/etc/skel/.config/gtk-4.0/settings.ini"
install -m 0644 "${THEME_DIR}/gtk-4.0/gtk.css" "${STAGE_ROOT}/etc/skel/.config/gtk-4.0/gtk.css"
install -m 0644 "${THEME_DIR}/foot/foot.ini" "${STAGE_ROOT}/etc/skel/.config/foot/foot.ini"
install -m 0644 "${THEME_DIR}/ghostty/config" "${STAGE_ROOT}/etc/skel/.config/ghostty/config"
install -m 0644 "${THEME_DIR}/vscode/settings.json" "${STAGE_ROOT}/etc/skel/.config/Code/User/settings.json"

# Verification manifest
format_size() {
  local target="$1"
  du -sh "$target" 2>/dev/null | awk '{print $1}'
}

echo "======================================================================"
echo " Aether AI OS — Rootfs Overlay Verification Manifest"
echo " Stage root : ${STAGE_ROOT}"
echo "======================================================================"
printf "%-46s %-8s %-10s %s\n" "TARGET PATH" "MODE" "SIZE" "SOURCE"
printf "%-46s %-8s %-10s %s\n" "-----------" "----" "----" "------"

for bin in "${BINARIES[@]}"; do
  dst="${STAGE_ROOT}/opt/aios/bin/${bin}"
  src_rel="${BINARY_SOURCES[$bin]#${REPO_ROOT}/}"
  printf "%-46s %-8s %-10s %s\n" "/opt/aios/bin/${bin}" "0755" "$(format_size "$dst")" "$src_rel"
done

printf "%-46s %-8s %-10s %s\n" \
  "/opt/aios/bin/surface-ctl.sh" "0755" \
  "$(format_size "${STAGE_ROOT}/opt/aios/bin/surface-ctl.sh")" \
  "compositor/scripts/surface-ctl.sh"

printf "%-46s %-8s %-10s %s\n" \
  "/opt/aios/bin/run-llama-server.sh" "0755" \
  "$(format_size "${STAGE_ROOT}/opt/aios/bin/run-llama-server.sh")" \
  "os-build/scripts/run-llama-server.sh"

printf "%-46s %-8s %-10s %s\n" \
  "/opt/aios/bin/aether-pkg-installer.sh" "0755" \
  "$(format_size "${STAGE_ROOT}/opt/aios/bin/aether-pkg-installer.sh")" \
  "os-build/scripts/aether-pkg-installer.sh"

shell_count="$(find "${STAGE_ROOT}/opt/aios/shell" -type f | wc -l | tr -d ' ')"
printf "%-46s %-8s %-10s %s\n" \
  "/opt/aios/shell/ (${shell_count} files)" "dir" \
  "$(format_size "${STAGE_ROOT}/opt/aios/shell")" \
  "shell/ai-shell/dist/"

CONFIG_MANIFEST=(
  "/etc/aios/packages.json|os-build/catalog/packages.json"
  "/etc/aios/niri/config.kdl|compositor/niri/config.kdl"
  "/etc/aios/labwc/rc.xml|compositor/labwc/rc.xml"
  "/etc/aios/labwc/autostart|compositor/labwc/autostart"
  "/etc/pipewire/pipewire.conf.d/99-aios-aec.conf|os-build/pipewire/99-aios-aec.conf"
  "/etc/greetd/config.toml|os-build/greetd/config.toml"
  "/etc/os-release|os-build/branding/os-release"
  "/usr/lib/systemd/user/voiced.service|os-build/systemd/voiced.service"
  "/usr/lib/systemd/user/memoryd.service|os-build/systemd/memoryd.service"
  "/usr/lib/systemd/user/os-agentd.service|os-build/systemd/os-agentd.service"
  "/usr/lib/systemd/user/aios-bridge.service|os-build/systemd/aios-bridge.service"
  "/usr/lib/systemd/user/ai-shell.service|os-build/systemd/ai-shell.service"
  "/usr/lib/systemd/user/llama-server.service|os-build/systemd/llama-server.service"
  "/usr/lib/systemd/user/aether-compositor.service|os-build/systemd/aether-compositor.service"
  "/etc/apparmor.d/opt.aios.bin.voiced|os-build/apparmor/opt.aios.bin.voiced"
  "/etc/apparmor.d/opt.aios.bin.memoryd|os-build/apparmor/opt.aios.bin.memoryd"
  "/etc/apparmor.d/opt.aios.bin.os-agentd|os-build/apparmor/opt.aios.bin.os-agentd"
  "/etc/apparmor.d/opt.aios.bin.aios-bridge|os-build/apparmor/opt.aios.bin.aios-bridge"
  "/etc/apparmor.d/opt.aios.bin.aios-shell-host|os-build/apparmor/opt.aios.bin.aios-shell-host"
  "/usr/lib/sysupdate.d/10-aether-root.conf|os-build/sysupdate/10-aether-root.conf"
  "/usr/lib/sysupdate.d/20-aether-uki.conf|os-build/sysupdate/20-aether-uki.conf"
)

for entry in "${CONFIG_MANIFEST[@]}"; do
  target_path="${entry%%|*}"
  source_rel="${entry#*|}"
  dst="${STAGE_ROOT}${target_path}"
  printf "%-46s %-8s %-10s %s\n" "$target_path" "0644" "$(format_size "$dst")" "$source_rel"
done

echo "----------------------------------------------------------------------"
echo "Total staged overlay size: $(format_size "${STAGE_ROOT}")"
echo "Staging verification complete."
