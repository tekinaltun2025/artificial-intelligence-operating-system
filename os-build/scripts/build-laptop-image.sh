#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Physical Laptop Production Image Builder
# 1. Stages the release rootfs overlay via stage-rootfs-overlay.sh --profile release
# 2. Builds the bare-metal laptop production image via mkosi --profile=laptop

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_BUILD_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${OS_BUILD_DIR}/.." && pwd)"
MKOSI_DIR="${OS_BUILD_DIR}/mkosi"
MKOSI_CONF="${MKOSI_DIR}/mkosi.conf"
LAPTOP_PROFILE_CONF="${MKOSI_DIR}/mkosi.profiles/laptop/mkosi.conf"
STAGE_SCRIPT="${SCRIPT_DIR}/stage-rootfs-overlay.sh"
STAGE_ROOT="${OS_BUILD_DIR}/staging/rootfs"
RAW_IMAGE="${MKOSI_DIR}/build/aios-laptop-prod.raw"
GZ_IMAGE="${MKOSI_DIR}/build/aios-laptop-prod.img.gz"
GZ_SHA256="${GZ_IMAGE}.sha256"
PROFILE="release"
DRY_RUN=false

usage() {
  cat <<'EOF'
Usage: build-laptop-image.sh [--dry-run] [--profile auto|release|debug]

Stages the Aether AI OS rootfs overlay and builds the physical laptop production
image using mkosi (--profile=laptop).

Options:
  --dry-run           Validate configs and print commands without staging or building
  --profile <mode>    Binary profile passed to stage-rootfs-overlay.sh (default: release)
  -h, --help          Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run)
      DRY_RUN=true
      shift
      ;;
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

if [[ ! -f "${MKOSI_CONF}" ]]; then
  echo "error: mkosi configuration not found at '${MKOSI_CONF}'" >&2
  exit 1
fi

if [[ ! -f "${LAPTOP_PROFILE_CONF}" ]]; then
  echo "error: laptop mkosi profile not found at '${LAPTOP_PROFILE_CONF}'" >&2
  exit 1
fi

if [[ ! -x "${STAGE_SCRIPT}" ]]; then
  echo "error: stage script not executable or missing at '${STAGE_SCRIPT}'" >&2
  exit 1
fi

if [[ "${DRY_RUN}" == "true" ]]; then
  echo "[build-laptop-image] [dry-run] Validating mkosi laptop profile summary..."
  if command -v mkosi >/dev/null 2>&1; then
    mkosi --directory "${MKOSI_DIR}" --profile=laptop summary >/dev/null
  else
    echo "[build-laptop-image] [dry-run] warning: mkosi not installed; skipped summary check" >&2
  fi
  echo "[build-laptop-image] [dry-run] Would run:"
  echo "  ${STAGE_SCRIPT} --profile ${PROFILE}"
  echo "  mkosi --directory ${MKOSI_DIR} --profile=laptop --extra-tree=${STAGE_ROOT} --force build"
  if command -v pigz >/dev/null 2>&1; then
    echo "  pigz -1 -c ${RAW_IMAGE} > ${GZ_IMAGE}"
  else
    echo "  gzip -1 -c ${RAW_IMAGE} > ${GZ_IMAGE}"
  fi
  echo "  (cd ${MKOSI_DIR}/build && sha256sum $(basename "${GZ_IMAGE}") > $(basename "${GZ_SHA256}"))"
  exit 0
fi

echo "[build-laptop-image] Step 1/3: Staging ${PROFILE} rootfs overlay..."
"${STAGE_SCRIPT}" --profile "${PROFILE}"

echo "[build-laptop-image] Step 2/3: Building physical laptop production image..."
if ! command -v mkosi >/dev/null 2>&1; then
  echo "error: mkosi is not installed on this host." >&2
  echo "Install mkosi and re-run, or inspect ${MKOSI_DIR}/mkosi.profiles/laptop/mkosi.conf." >&2
  exit 1
fi

mkdir -p "${MKOSI_DIR}/build" "${MKOSI_DIR}/mkosi.cache"
mkosi --directory "${MKOSI_DIR}" --profile=laptop --extra-tree="${STAGE_ROOT}" --force build

if [[ ! -f "${RAW_IMAGE}" ]]; then
  echo "error: expected raw disk image not found at '${RAW_IMAGE}'" >&2
  exit 1
fi

echo "[build-laptop-image] Step 3/3: Compressing raw image for Etcher/Rufus flashing..."
if command -v pigz >/dev/null 2>&1; then
  pigz -1 -c "${RAW_IMAGE}" > "${GZ_IMAGE}.tmp"
else
  gzip -1 -c "${RAW_IMAGE}" > "${GZ_IMAGE}.tmp"
fi
mv -f "${GZ_IMAGE}.tmp" "${GZ_IMAGE}"
(cd "${MKOSI_DIR}/build" && sha256sum "$(basename "${GZ_IMAGE}")" > "$(basename "${GZ_SHA256}")")

echo "[build-laptop-image] Production laptop image build complete. Artifacts in: ${MKOSI_DIR}/build"
ls -lh "${MKOSI_DIR}/build"
