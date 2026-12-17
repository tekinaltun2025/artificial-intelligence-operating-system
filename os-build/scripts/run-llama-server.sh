#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Local LLM Runner (llama-server)
# Probes host RAM/GPU, selects an available .gguf model in ${AIOS_MODEL_DIR:-/var/lib/aios/models},
# and launches llama-server on 127.0.0.1:8080. Exits 0 cleanly if binary or model is absent.

MODEL_DIR="${AIOS_MODEL_DIR:-/var/lib/aios/models}"
HOST="${AIOS_LLM_HOST:-127.0.0.1}"
PORT="${AIOS_LLM_PORT:-8080}"
LLAMA_BIN="${AIOS_LLAMA_BIN:-}"

log() {
  printf '[run-llama-server] %s\n' "$*"
}

if [[ -z "$LLAMA_BIN" ]]; then
  for candidate in /opt/aios/bin/llama-server /usr/local/bin/llama-server /usr/bin/llama-server; do
    if [[ -x "$candidate" ]]; then
      LLAMA_BIN="$candidate"
      break
    fi
  done
fi

if [[ -z "$LLAMA_BIN" ]] && command -v llama-server >/dev/null 2>&1; then
  LLAMA_BIN="$(command -v llama-server)"
fi

if [[ -z "$LLAMA_BIN" || ! -x "$LLAMA_BIN" ]]; then
  log "llama-server binary not installed; skipping local LLM startup."
  exit 0
fi

# Detect total system memory in GiB
TOTAL_MEM_KB="$(awk '/^MemTotal:/ {print $2}' /proc/meminfo 2>/dev/null || echo 0)"
TOTAL_MEM_GB=$(( TOTAL_MEM_KB / 1024 / 1024 ))

# Detect GPU acceleration capability (NVIDIA / Vulkan / DRI render node)
GPU_LAYERS="0"
GPU_DESC="cpu-only"
if command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >/dev/null 2>&1; then
  GPU_LAYERS="99"
  GPU_DESC="cuda"
elif compgen -G "/dev/dri/renderD*" >/dev/null 2>&1; then
  GPU_LAYERS="32"
  GPU_DESC="vulkan-dri"
fi

# Select .gguf model (honoring explicit override first)
MODEL_PATH="${AIOS_LLM_MODEL:-}"
if [[ -n "$MODEL_PATH" && ! -f "$MODEL_PATH" ]]; then
  log "specified AIOS_LLM_MODEL not found: ${MODEL_PATH}"
  MODEL_PATH=""
fi

if [[ -z "$MODEL_PATH" && -d "$MODEL_DIR" ]]; then
  mapfile -t GGUF_MODELS < <(find "$MODEL_DIR" -type f -name '*.gguf' 2>/dev/null | sort)
  if [[ "${#GGUF_MODELS[@]}" -gt 0 ]]; then
    # Prefer smaller quantized models when RAM <= 8 GiB, otherwise first available
    if [[ "$TOTAL_MEM_GB" -le 8 ]]; then
      for m in "${GGUF_MODELS[@]}"; do
        if [[ "$m" =~ (1\.5b|3b|4b|q4) ]]; then
          MODEL_PATH="$m"
          break
        fi
      done
    fi
    if [[ -z "$MODEL_PATH" ]]; then
      MODEL_PATH="${GGUF_MODELS[0]}"
    fi
  fi
fi

if [[ -z "$MODEL_PATH" || ! -f "$MODEL_PATH" ]]; then
  log "no .gguf model found in '${MODEL_DIR}'; download a model to enable local inference."
  exit 0
fi

CPU_THREADS="$(nproc 2>/dev/null || echo 4)"
if [[ "$CPU_THREADS" -gt 8 ]]; then
  CPU_THREADS=8
fi

CTX_SIZE="${AIOS_LLM_CTX:-4096}"
if [[ "$TOTAL_MEM_GB" -ge 16 ]]; then
  CTX_SIZE="${AIOS_LLM_CTX:-8192}"
fi

log "hardware: ram=${TOTAL_MEM_GB}GiB gpu=${GPU_DESC} threads=${CPU_THREADS} ctx=${CTX_SIZE}"
log "starting ${LLAMA_BIN} with model '${MODEL_PATH}' on ${HOST}:${PORT}"

exec "$LLAMA_BIN" \
  --host "$HOST" \
  --port "$PORT" \
  --model "$MODEL_PATH" \
  --ctx-size "$CTX_SIZE" \
  --threads "$CPU_THREADS" \
  --n-gpu-layers "$GPU_LAYERS"
