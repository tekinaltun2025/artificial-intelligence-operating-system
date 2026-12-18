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

install_voice_engines() {
  local bin_dir="${HOME}/.local/bin"
  local piper_root="${HOME}/.local/share/aios/piper"
  mkdir -p "${bin_dir}" "${piper_root}"

  if ! command -v piper >/dev/null 2>&1 && [[ ! -x "${bin_dir}/piper" ]]; then
    local piper_url="https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz"
    if [[ "$DRY_RUN" -eq 1 ]]; then
      echo "[dry-run] install piper binary from ${piper_url}"
    else
      echo "[fetch-models] Installing Piper TTS binary..."
      local tmp_tgz="/tmp/aios-piper-x86_64.tar.gz"
      if curl -fSL --retry 3 --connect-timeout 15 -o "${tmp_tgz}" "${piper_url}"; then
        tar -xzf "${tmp_tgz}" -C "${piper_root}"
        rm -f "${tmp_tgz}"
        if [[ -x "${piper_root}/piper/piper" ]]; then
          ln -sf "${piper_root}/piper/piper" "${bin_dir}/piper"
          echo "[fetch-models] Installed piper -> ${bin_dir}/piper"
        fi
      fi
    fi
  fi

  if ! command -v whisper-cli >/dev/null 2>&1 && [[ ! -x "${bin_dir}/whisper-cli" ]]; then
    if [[ "$DRY_RUN" -eq 1 ]]; then
      echo "[dry-run] build whisper-cli from https://github.com/ggml-org/whisper.cpp"
    elif command -v git >/dev/null 2>&1 && command -v cmake >/dev/null 2>&1; then
      echo "[fetch-models] Building whisper-cli (whisper.cpp)..."
      local src_dir="/tmp/aios-whisper-cpp"
      rm -rf "${src_dir}"
      if git clone --depth 1 https://github.com/ggml-org/whisper.cpp.git "${src_dir}"; then
        if cmake -S "${src_dir}" -B "${src_dir}/build" -DCMAKE_BUILD_TYPE=Release && \
           cmake --build "${src_dir}/build" --target whisper-cli -j"$(nproc 2>/dev/null || echo 2)"; then
          local built_bin=""
          for cand in "${src_dir}/build/bin/whisper-cli" "${src_dir}/build/whisper-cli"; do
            [[ -x "$cand" ]] && built_bin="$cand" && break
          done
          if [[ -n "$built_bin" ]]; then
            install -m 0755 "$built_bin" "${bin_dir}/whisper-cli"
            echo "[fetch-models] Installed whisper-cli -> ${bin_dir}/whisper-cli"
          fi
        fi
        rm -rf "${src_dir}"
      fi
    fi
  fi
}

install_voice_engines

echo "[fetch-models] Complete."
