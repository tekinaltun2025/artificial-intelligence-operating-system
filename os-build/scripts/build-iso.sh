#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Reproducible Image / ISO Builder
# 1. Stages os-build/staging/rootfs/ via stage-rootfs-overlay.sh
# 2. Builds a bootable Ubuntu Minimal + HWE Kernel disk image via mkosi
#    using os-build/mkosi/mkosi.conf and the staged rootfs overlay.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${OS_BUILD_DIR}/.." && pwd)"
MKOSI_DIR="${OS_BUILD_DIR}/mkosi"
MKOSI_CONF="${MKOSI_DIR}/mkosi.conf"
STAGE_SCRIPT="${SCRIPT_DIR}/stage-rootfs-overlay.sh"
STAGE_ROOT="${OS_BUILD_DIR}/staging/rootfs"

if [[ ! -f "${MKOSI_CONF}" ]]; then
  echo "error: mkosi configuration not found at '${MKOSI_CONF}'" >&2
  exit 1
fi

echo "[build-iso] Step 1/2: Staging rootfs overlay..."
"${STAGE_SCRIPT}" "$@"

echo "[build-iso] Step 2/2: Building bootable image from ${MKOSI_CONF}..."
if ! command -v mkosi >/dev/null 2>&1; then
  cat >&2 <<EOF

[build-iso] mkosi is not installed on this host.
The rootfs overlay has been staged and verified at:
  ${STAGE_ROOT}

To build the bootable Ubuntu 24.04 Minimal + HWE Kernel image with mkosi:
  sudo apt-get update
  sudo apt-get install -y mkosi debootstrap systemd-container ovmf qemu-system-x86
  sudo mkosi --directory "${MKOSI_DIR}" --extra-tree="${STAGE_ROOT}" build

Alternative manual debootstrap workflow (on Ubuntu/Debian host):
  ROOTFS_TMP=/tmp/aether-aios-rootfs
  sudo debootstrap --variant=minbase noble "\$ROOTFS_TMP" http://archive.ubuntu.com/ubuntu
  sudo chroot "\$ROOTFS_TMP" apt-get update
  sudo chroot "\$ROOTFS_TMP" apt-get install -y \\
    ubuntu-minimal systemd systemd-sysv linux-generic-hwe-24.04 linux-firmware \\
    pipewire pipewire-audio pipewire-pulse wireplumber libwebrtc-audio-processing1 \\
    network-manager bluez upower power-profiles-daemon brightnessctl \\
    flatpak xdg-desktop-portal xdg-desktop-portal-wlr greetd plymouth socat sqlite3
  sudo rsync -a "${STAGE_ROOT}/" "\$ROOTFS_TMP/"

Output recipe reference: ${MKOSI_CONF}
Boot test harness    : ${OS_BUILD_DIR}/vm/run-vm.sh
EOF
  exit 1
fi

mkdir -p "${MKOSI_DIR}/build" "${MKOSI_DIR}/mkosi.cache"
mkosi --directory "${MKOSI_DIR}" --extra-tree="${STAGE_ROOT}" --force build

echo "[build-iso] Build complete. Artifacts in: ${MKOSI_DIR}/build"
ls -lh "${MKOSI_DIR}/build"
