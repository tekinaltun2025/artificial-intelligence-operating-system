#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — UEFI Secure Boot UKI Key Generation & Signing Script
# Generates PK/KEK/db Secure Boot keys via openssl and builds/signs
# aether-aios-<version>.efi via ukify / sbsign.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

KEY_DIR="${AIOS_SB_KEY_DIR:-${OS_BUILD_DIR}/secureboot-keys}"
BUILD_DIR="${OS_BUILD_DIR}/mkosi/build"
VERSION="${AIOS_VERSION:-1.0.0}"
SRC_UKI="${BUILD_DIR}/aios-laptop.efi"
OUT_UKI=""
VMLINUZ=""
INITRD=""
CMDLINE="console=ttyS0,115200 console=tty0 systemd.show_status=auto quiet splash"
DRY_RUN=0

usage() {
  cat <<'EOF'
Usage: sign-uki.sh [options]

Options:
  --key-dir <dir>   Directory for PK/KEK/db Secure Boot keys (default: os-build/secureboot-keys)
  --uki <path>      Existing unsigned UKI .efi input (default: os-build/mkosi/build/aios-laptop.efi)
  --vmlinuz <path>  Optional kernel image to assemble UKI via ukify
  --initrd <path>   Optional initrd image to assemble UKI via ukify
  --cmdline <str>   Kernel command line when assembling UKI via ukify
  --version <ver>   Release version tag for aether-aios-<ver>.efi (default: 1.0.0)
  --out <path>      Output signed UKI path (default: os-build/mkosi/build/aether-aios-<ver>.efi)
  --dry-run         Print openssl/ukify/sbsign plan and exit 0 without modifying files
  -h, --help        Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --key-dir)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      KEY_DIR="$2"
      shift 2
      ;;
    --uki)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      SRC_UKI="$2"
      shift 2
      ;;
    --vmlinuz)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      VMLINUZ="$2"
      shift 2
      ;;
    --initrd)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      INITRD="$2"
      shift 2
      ;;
    --cmdline)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      CMDLINE="$2"
      shift 2
      ;;
    --version)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      VERSION="$2"
      shift 2
      ;;
    --out)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      OUT_UKI="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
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

if [[ -z "$OUT_UKI" ]]; then
  OUT_UKI="${BUILD_DIR}/aether-aios-${VERSION}.efi"
fi

run_or_echo() {
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '[dry-run] %s\n' "$*"
  else
    "$@"
  fi
}

echo "[sign-uki] Key directory : ${KEY_DIR}"
echo "[sign-uki] Output UKI    : ${OUT_UKI}"

if [[ "$DRY_RUN" -eq 0 ]]; then
  mkdir -p "$KEY_DIR" "$(dirname "$OUT_UKI")"
  chmod 0700 "$KEY_DIR"
else
  echo "[dry-run] mkdir -p '${KEY_DIR}' '$(dirname "$OUT_UKI")'"
fi

# 1. Generate UEFI Secure Boot keys (PK, KEK, db) if missing
for role in PK KEK db; do
  key_file="${KEY_DIR}/${role}.key"
  crt_file="${KEY_DIR}/${role}.crt"
  if [[ ! -f "$key_file" || ! -f "$crt_file" ]]; then
    run_or_echo openssl req -newkey rsa:4096 -nodes \
      -keyout "$key_file" \
      -new -x509 -sha256 -days 3650 \
      -subj "/CN=Aether AI OS Secure Boot ${role}/" \
      -out "$crt_file"
    if [[ "$DRY_RUN" -eq 0 ]]; then
      chmod 0600 "$key_file"
    fi
  else
    echo "[sign-uki] existing ${role} keypair reused: ${crt_file}"
  fi
done

# 2. Assemble UKI via ukify if vmlinuz+initrd are supplied, else sign existing UKI via sbsign
if [[ -n "$VMLINUZ" && -n "$INITRD" ]]; then
  if [[ "$DRY_RUN" -eq 0 ]] && ! command -v ukify >/dev/null 2>&1; then
    echo "error: ukify is not installed" >&2
    exit 1
  fi
  run_or_echo ukify build \
    --linux="$VMLINUZ" \
    --initrd="$INITRD" \
    --cmdline="$CMDLINE" \
    --os-release="@${OS_BUILD_DIR}/branding/os-release" \
    --secureboot-private-key="${KEY_DIR}/db.key" \
    --secureboot-certificate="${KEY_DIR}/db.crt" \
    --output="$OUT_UKI"
else
  if [[ "$DRY_RUN" -eq 0 ]]; then
    if [[ ! -f "$SRC_UKI" ]]; then
      echo "error: input UKI not found at '${SRC_UKI}' (pass --uki or --vmlinuz/--initrd)" >&2
      exit 1
    fi
    if ! command -v sbsign >/dev/null 2>&1; then
      echo "error: sbsign is not installed" >&2
      exit 1
    fi
  fi
  run_or_echo sbsign \
    --key "${KEY_DIR}/db.key" \
    --cert "${KEY_DIR}/db.crt" \
    --output "$OUT_UKI" \
    "$SRC_UKI"
fi

echo "[sign-uki] Complete: ${OUT_UKI}"
