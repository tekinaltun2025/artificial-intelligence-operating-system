#!/usr/bin/env bash
set -euo pipefail

# AI-Native Laptop OS — QEMU/KVM Test Laptop Harness
# Boots the mkosi-built disk image with virtio-gpu + audio + networking.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
DEFAULT_IMAGE="${OS_BUILD_DIR}/mkosi/build/aios-laptop.raw"

IMAGE_PATH="${1:-${AIOS_VM_IMAGE:-$DEFAULT_IMAGE}}"
VM_RAM="${AIOS_VM_RAM:-4096M}"
VM_CPUS="${AIOS_VM_CPUS:-4}"
VM_DISPLAY="${AIOS_VM_DISPLAY:-gtk,gl=on}"
VM_SSH_PORT="${AIOS_VM_SSH_PORT:-2222}"

if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
  echo "error: qemu-system-x86_64 is not installed." >&2
  exit 1
fi

if [[ ! -f "$IMAGE_PATH" ]]; then
  echo "error: OS disk image not found at '$IMAGE_PATH'" >&2
  echo "Build it first with: (cd ${OS_BUILD_DIR}/mkosi && mkosi build)" >&2
  exit 1
fi

KVM_ARGS=()
if [[ -r /dev/kvm && -w /dev/kvm ]]; then
  KVM_ARGS=(-enable-kvm -cpu host)
  echo "[vm] KVM acceleration enabled (-cpu host)"
else
  KVM_ARGS=(-accel tcg -cpu max)
  echo "[vm] /dev/kvm unavailable; falling back to TCG software emulation"
fi

# Prefer virtio-sound when supported by host QEMU, else fall back to intel-hda
AUDIO_DEV_ARGS=()
if qemu-system-x86_64 -device help 2>/dev/null | grep -q "virtio-sound-pci"; then
  AUDIO_DEV_ARGS=(
    -audiodev pipewire,id=snd0
    -device virtio-sound-pci,audiodev=snd0
  )
else
  AUDIO_DEV_ARGS=(
    -audiodev pa,id=snd0
    -device intel-hda
    -device hda-duplex,audiodev=snd0
  )
fi

OVMF_ARGS=()
for ovmf in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_CODE.fd; do
  if [[ -f "$ovmf" ]]; then
    OVMF_ARGS=(-drive "if=pflash,format=raw,readonly=on,file=${ovmf}")
    break
  fi
done

echo "[vm] Booting image: $IMAGE_PATH (RAM=$VM_RAM, CPUs=$VM_CPUS)"

exec qemu-system-x86_64 \
  -name "aios-laptop-test" \
  -machine q35 \
  "${KVM_ARGS[@]}" \
  -m "$VM_RAM" \
  -smp "$VM_CPUS" \
  "${OVMF_ARGS[@]}" \
  -drive "file=${IMAGE_PATH},format=raw,if=virtio,cache=writeback" \
  -device virtio-vga-gl \
  -display "$VM_DISPLAY" \
  "${AUDIO_DEV_ARGS[@]}" \
  -device virtio-net-pci,netdev=net0 \
  -netdev "user,id=net0,hostfwd=tcp::${VM_SSH_PORT}-:22" \
  -device qemu-xhci \
  -device usb-tablet \
  -serial mon:stdio
