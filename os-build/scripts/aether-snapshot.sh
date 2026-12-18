#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Undoable OS Snapshot & Rollback Manager
# Creates reversible filesystem snapshots before mutating agent actions (files.delete, pkg install, etc.).
# Uses Btrfs read-only subvolume snapshots when target is a Btrfs subvolume, otherwise tar.gz archives.
#
# Usage:
#   aether-snapshot.sh --list
#   aether-snapshot.sh --create <label> <target-path>
#   aether-snapshot.sh --restore <snapshot-id>

SNAP_ROOT="${AIOS_SNAPSHOT_DIR:-${HOME}/.local/share/aios/snapshots}"
mkdir -p "${SNAP_ROOT}"

is_sensitive_path() {
  case "$1" in
    /|/etc/shadow|/etc/gshadow|*/.ssh|*/.ssh/*|*/.gnupg|*/.gnupg/*|*/.aws|*/.aws/*|*/.env|*/.env.*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

list_snapshots() {
  python3 - "${SNAP_ROOT}" <<'PY'
import glob, json, os, sys
root = sys.argv[1]
items = []
for meta_path in sorted(glob.glob(os.path.join(root, "*", "meta.json")), reverse=True):
    try:
        with open(meta_path, "r", encoding="utf-8") as f:
            items.append(json.load(f))
    except Exception:
        pass
print(json.dumps(items, ensure_ascii=False))
PY
}

create_snapshot() {
  local label="$1"
  local target_raw="$2"
  local target
  target="$(realpath -m "${target_raw}")"

  if is_sensitive_path "${target}"; then
    echo "error: refused to snapshot sensitive path: ${target}" >&2
    exit 1
  fi
  if [[ ! -e "${target}" ]]; then
    echo "error: target path does not exist: ${target}" >&2
    exit 1
  fi

  local snap_id
  snap_id="snap-$(date -u +%Y%m%dT%H%M%SZ)-$$"
  local snap_dir="${SNAP_ROOT}/${snap_id}"
  mkdir -p "${snap_dir}"

  local backend="tar_gz"
  local payload_path="${snap_dir}/payload.tar.gz"
  local fs_type
  fs_type="$(stat -f -c %T "${target}" 2>/dev/null || echo unknown)"

  if [[ "${fs_type}" == "btrfs" ]] && command -v btrfs >/dev/null 2>&1 && btrfs subvolume show "${target}" >/dev/null 2>&1; then
    backend="btrfs"
    payload_path="${snap_dir}/subvol"
    btrfs subvolume snapshot -r "${target}" "${payload_path}" >/dev/null
  else
    local parent_dir base_name
    parent_dir="$(dirname "${target}")"
    base_name="$(basename "${target}")"
    tar -C "${parent_dir}" -czf "${payload_path}" "${base_name}"
  fi

  local size_bytes
  size_bytes="$(du -sb "${payload_path}" 2>/dev/null | awk '{print $1}' || echo 0)"
  local created_at
  created_at="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

  python3 - "${snap_dir}/meta.json" "${snap_id}" "${label}" "${target}" "${backend}" "${payload_path}" "${created_at}" "${size_bytes}" <<'PY'
import json, sys
meta_file, snap_id, label, target, backend, payload, created_at, size_b = sys.argv[1:]
meta = {
    "id": snap_id,
    "label": label,
    "target": target,
    "backend": backend,
    "payload": payload,
    "created_at": created_at,
    "size_bytes": int(size_b or 0),
}
with open(meta_file, "w", encoding="utf-8") as f:
    json.dump(meta, f, ensure_ascii=False, indent=2)
print(json.dumps(meta, ensure_ascii=False))
PY
}

restore_snapshot() {
  local snap_id="$1"
  if [[ ! "${snap_id}" =~ ^[a-zA-Z0-9._-]+$ ]]; then
    echo "error: invalid snapshot id: ${snap_id}" >&2
    exit 2
  fi
  local meta_file="${SNAP_ROOT}/${snap_id}/meta.json"
  if [[ ! -f "${meta_file}" ]]; then
    echo "error: snapshot not found: ${snap_id}" >&2
    exit 1
  fi

  local target backend payload
  target="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["target"])' "${meta_file}")"
  backend="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["backend"])' "${meta_file}")"
  payload="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["payload"])' "${meta_file}")"

  if is_sensitive_path "${target}"; then
    echo "error: refused to restore sensitive path: ${target}" >&2
    exit 1
  fi

  if [[ "${backend}" == "btrfs" ]]; then
    local backup="${target}.pre-restore.$$"
    [[ -e "${target}" ]] && mv "${target}" "${backup}"
    btrfs subvolume snapshot "${payload}" "${target}" >/dev/null
    [[ -e "${backup}" ]] && rm -rf "${backup}"
  else
    local parent_dir
    parent_dir="$(dirname "${target}")"
    mkdir -p "${parent_dir}"
    tar -C "${parent_dir}" -xzf "${payload}"
  fi

  python3 - "${snap_id}" "${target}" "${backend}" <<'PY'
import json, sys
snap_id, target, backend = sys.argv[1:]
print(json.dumps({
    "ok": True,
    "id": snap_id,
    "target": target,
    "backend": backend,
    "summary": f"Anlık görüntü geri yüklendi: {target}",
}, ensure_ascii=False))
PY
}

case "${1:-}" in
  --list)
    list_snapshots
    ;;
  --create)
    [[ $# -ge 3 ]] || { echo "error: --create <label> <target-path>" >&2; exit 2; }
    create_snapshot "$2" "$3"
    ;;
  --restore)
    [[ $# -ge 2 ]] || { echo "error: --restore <snapshot-id>" >&2; exit 2; }
    restore_snapshot "$2"
    ;;
  *)
    echo "Usage: aether-snapshot.sh [--list | --create <label> <target> | --restore <id>]" >&2
    exit 2
    ;;
esac
