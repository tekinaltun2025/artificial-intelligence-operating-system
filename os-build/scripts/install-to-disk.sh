#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Bare-Metal NVMe/SATA Installer
# Provisions GPT (ESP + A/B Root partitions), optional LUKS2 encryption,
# optional TPM2 auto-unlock enrollment, raw image deployment, and UEFI boot entry.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

TARGET=""
IMAGE="${OS_BUILD_DIR}/mkosi/build/aios-laptop.raw"
ENCRYPT=0
TPM2=0
DRY_RUN=0
ASSUME_YES=0
ESP_SIZE_MIB=512
MAPPER_NAME="aether_root_a"

usage() {
  cat <<'EOF'
Usage: install-to-disk.sh --target /dev/<disk> [options]

Options:
  --target <dev>   Target NVMe/SATA block device (e.g., /dev/nvme0n1 or /dev/sda)
  --image <raw>    Path to built raw disk image (default: os-build/mkosi/build/aios-laptop.raw)
  --encrypt        Format root partition with LUKS2 (cryptsetup luksFormat)
  --tpm2           Enroll TPM2 auto-unlock key (systemd-cryptenroll --tpm2-device=auto)
  --dry-run        Print exact partition/LUKS2/UEFI plan and exit 0 without modifying disk
  --yes            Skip interactive confirmation prompt
  -h, --help       Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      TARGET="$2"
      shift 2
      ;;
    --image)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      IMAGE="$2"
      shift 2
      ;;
    --encrypt)
      ENCRYPT=1
      shift
      ;;
    --tpm2)
      TPM2=1
      ENCRYPT=1
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --yes)
      ASSUME_YES=1
      shift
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

if [[ -z "$TARGET" ]]; then
  echo "error: --target /dev/... is required" >&2
  usage >&2
  exit 2
fi

part_path() {
  local dev="$1"
  local num="$2"
  if [[ "$dev" =~ [0-9]$ ]]; then
    printf '%sp%s\n' "$dev" "$num"
  else
    printf '%s%s\n' "$dev" "$num"
  fi
}

PART_ESP="$(part_path "$TARGET" 1)"
PART_ROOT_A="$(part_path "$TARGET" 2)"
PART_ROOT_B="$(part_path "$TARGET" 3)"

print_plan() {
  cat <<EOF
======================================================================
 Aether AI OS — Bare-Metal Installation Plan
======================================================================
 Target disk      : ${TARGET}
 Source image     : ${IMAGE}
 Encryption       : $([[ "$ENCRYPT" -eq 1 ]] && echo "LUKS2 (aes-xts-plain64, 512-bit)" || echo "disabled")
 TPM2 auto-unlock : $([[ "$TPM2" -eq 1 ]] && echo "enabled (PCR 0+7)" || echo "disabled")
 Mode             : $([[ "$DRY_RUN" -eq 1 ]] && echo "DRY-RUN (no disk writes)" || echo "LIVE INSTALL")

1. GPT Partition Table (${TARGET}):
   - ${PART_ESP}    : ${ESP_SIZE_MIB} MiB  EF00 (EFI System Partition, FAT32)
   - ${PART_ROOT_A} : 50% rem  8304 (Aether Root Slot A: aether-root_1.0.0)
   - ${PART_ROOT_B} : 50% rem  8304 (Aether Root Slot B: standby A/B update slot)
   Commands:
     sgdisk --zap-all ${TARGET}
     sgdisk -n 1:0:+${ESP_SIZE_MIB}M -t 1:ef00 -c 1:"EFI System Partition" ${TARGET}
     sgdisk -n 2:0:+24G -t 2:8304 -c 2:"aether-root_1.0.0" ${TARGET}
     sgdisk -n 3:0:0 -t 3:8304 -c 3:"aether-root_standby" ${TARGET}
     partprobe ${TARGET}

2. Filesystem & Encryption Setup:
     mkfs.vfat -F 32 -n AIOS-ESP ${PART_ESP}
EOF

  if [[ "$ENCRYPT" -eq 1 ]]; then
    cat <<EOF
     cryptsetup luksFormat --type luks2 --cipher aes-xts-plain64 --key-size 512 --hash sha256 --pbkdf argon2id ${PART_ROOT_A}
EOF
    if [[ "$TPM2" -eq 1 ]]; then
      cat <<EOF
     systemd-cryptenroll --tpm2-device=auto --tpm2-pcrs=0+7 ${PART_ROOT_A}
EOF
    fi
    cat <<EOF
     cryptsetup open ${PART_ROOT_A} ${MAPPER_NAME}
EOF
  fi

  local root_dest="$PART_ROOT_A"
  if [[ "$ENCRYPT" -eq 1 ]]; then
    root_dest="/dev/mapper/${MAPPER_NAME}"
  fi

  cat <<EOF

3. Image & UEFI Boot Deployment:
     dd if=${IMAGE} of=${root_dest} bs=4M conv=fsync status=progress
     mount ${PART_ESP} /mnt/aios-esp
     bootctl --esp-path=/mnt/aios-esp install
     install -Dm0644 ${OS_BUILD_DIR}/mkosi/build/aether-aios-*.efi /mnt/aios-esp/EFI/Linux/
     umount /mnt/aios-esp
======================================================================
EOF
}

if [[ "$DRY_RUN" -eq 1 ]]; then
  print_plan
  exit 0
fi

# Live execution safety guards
if [[ "${EUID}" -ne 0 ]]; then
  echo "error: live installation requires root privileges (use sudo or --dry-run)" >&2
  exit 1
fi

if [[ ! -b "$TARGET" ]]; then
  echo "error: target '${TARGET}' is not a valid block device" >&2
  exit 1
fi

if findmnt -nr -o SOURCE | grep -qF "$TARGET"; then
  echo "error: refusing to overwrite '${TARGET}' because one or more partitions are currently mounted" >&2
  exit 1
fi

if [[ ! -f "$IMAGE" ]]; then
  echo "error: raw image not found at '${IMAGE}'" >&2
  exit 1
fi

for cmd in sgdisk partprobe mkfs.vfat dd bootctl; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "error: required installer tool '${cmd}' not found" >&2
    exit 1
  fi
done

if [[ "$ENCRYPT" -eq 1 ]] && ! command -v cryptsetup >/dev/null 2>&1; then
  echo "error: --encrypt requested but 'cryptsetup' is not installed" >&2
  exit 1
fi

if [[ "$TPM2" -eq 1 ]] && ! command -v systemd-cryptenroll >/dev/null 2>&1; then
  echo "error: --tpm2 requested but 'systemd-cryptenroll' is not installed" >&2
  exit 1
fi

print_plan

if [[ "$ASSUME_YES" -ne 1 ]]; then
  read -r -p "ALL DATA ON ${TARGET} WILL BE DESTROYED. Type 'INSTALL' to continue: " confirm
  if [[ "$confirm" != "INSTALL" ]]; then
    echo "aborted."
    exit 1
  fi
fi

sgdisk --zap-all "$TARGET"
sgdisk -n "1:0:+${ESP_SIZE_MIB}M" -t 1:ef00 -c 1:"EFI System Partition" "$TARGET"
sgdisk -n "2:0:+24G" -t 2:8304 -c 2:"aether-root_1.0.0" "$TARGET"
sgdisk -n "3:0:0" -t 3:8304 -c 3:"aether-root_standby" "$TARGET"
partprobe "$TARGET"
udevadm settle || true

mkfs.vfat -F 32 -n AIOS-ESP "$PART_ESP"

ROOT_TARGET="$PART_ROOT_A"
cleanup() {
  if mountpoint -q /mnt/aios-esp 2>/dev/null; then
    umount /mnt/aios-esp || true
  fi
  if [[ "$ENCRYPT" -eq 1 ]] && [[ -e "/dev/mapper/${MAPPER_NAME}" ]]; then
    cryptsetup close "$MAPPER_NAME" || true
  fi
}
trap cleanup EXIT

if [[ "$ENCRYPT" -eq 1 ]]; then
  cryptsetup luksFormat --type luks2 --cipher aes-xts-plain64 --key-size 512 --hash sha256 --pbkdf argon2id "$PART_ROOT_A"
  if [[ "$TPM2" -eq 1 ]]; then
    systemd-cryptenroll --tpm2-device=auto --tpm2-pcrs=0+7 "$PART_ROOT_A"
  fi
  cryptsetup open "$PART_ROOT_A" "$MAPPER_NAME"
  ROOT_TARGET="/dev/mapper/${MAPPER_NAME}"
fi

dd if="$IMAGE" of="$ROOT_TARGET" bs=4M conv=fsync status=progress

mkdir -p /mnt/aios-esp
mount "$PART_ESP" /mnt/aios-esp
bootctl --esp-path=/mnt/aios-esp install

mkdir -p /mnt/aios-esp/EFI/Linux
shopt -s nullglob
UKIS=("${OS_BUILD_DIR}"/mkosi/build/aether-aios-*.efi "${OS_BUILD_DIR}"/mkosi/build/aios-laptop*.efi)
shopt -u nullglob
if [[ "${#UKIS[@]}" -gt 0 ]]; then
  cp -f "${UKIS[0]}" /mnt/aios-esp/EFI/Linux/aether-aios-1.0.0.efi
fi

echo "[install-to-disk] Installation to ${TARGET} complete."
