#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Open-Source Speech Model Fetcher
# Downloads Whisper GGML (ggml-small.bin) and Piper TTS voices (Turkish & English)
# into ${AIOS_MODEL_DIR:-/var/lib/aios/models}.

MODEL_DIR="${AIOS_MODEL_DIR:-/var/lib/aios/models}"
DRY_RUN=0

WHISPER_BASE_URL="${AIOS_WHISPER_BASE_URL:-https://huggingface.co/ggerganov/whisper.cpp/resolve/main}"
PIPER_BASE_URL="${AIOS_PIPER_BASE_URL:-https://huggingface.co/rhasspy/piper-voices/resolve/main}"

# Format: "<relative_dest_path>|<source_url>"
MODEL_ASSETS=(
  "whisper/ggml-small.bin|${WHISPER_BASE_URL}/ggml-small.bin"
  "piper/tr_TR-dfki-medium.onnx|${PIPER_BASE_URL}/tr/tr_TR/dfki/medium/tr_TR-dfki-medium.onnx"
  "piper/tr_TR-dfki-medium.onnx.json|${PIPER_BASE_URL}/tr/tr_TR/dfki/medium/tr_TR-dfki-medium.onnx.json"
  "piper/en_US-lessac-medium.onnx|${PIPER_BASE_URL}/en/en_US/lessac/medium/en_US-lessac-medium.onnx"
  "piper/en_US-lessac-medium.onnx.json|${PIPER_BASE_URL}/en/en_US/lessac/medium/en_US-lessac-medium.onnx.json"
)

usage() {
  cat <<'EOF'
Usage: fetch-models.sh [--dry-run] [--model-dir <dir>]

Downloads open-source Whisper GGML and Piper Turkish/English voice models
into ${AIOS_MODEL_DIR:-/var/lib/aios/models}.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --model-dir)
      [[ $# -ge 2 ]] || { usage >&2; exit 2; }
      MODEL_DIR="$2"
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

download_file() {
  local url="$1"
  local dest="$2"
  local tmp="${dest}.part"

  if [[ "$DRY_RUN" -eq 1 ]]; then
    echo "[dry-run] curl -fSL --retry 3 -o '${dest}' '${url}'"
    return 0
  fi

  mkdir -p "$(dirname "$dest")"
  if [[ -s "$dest" ]]; then
    echo "[fetch-models] already present: ${dest}"
    return 0
  fi

  if command -v curl >/dev/null 2>&1; then
    curl -fSL --retry 3 --connect-timeout 15 -o "$tmp" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$tmp" "$url"
  else
    echo "error: neither curl nor wget is installed" >&2
    return 1
  fi

  mv -f "$tmp" "$dest"
  echo "[fetch-models] fetched: ${dest}"
}

echo "[fetch-models] Target directory: ${MODEL_DIR}"
if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[fetch-models] Mode: dry-run (no files will be downloaded)"
fi

for entry in "${MODEL_ASSETS[@]}"; do
  rel_path="${entry%%|*}"
  url="${entry#*|}"
  download_file "$url" "${MODEL_DIR}/${rel_path}"
done

echo "[fetch-models] Complete."
