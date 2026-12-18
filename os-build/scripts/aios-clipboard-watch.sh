#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Wayland Clipboard Semantic Memory Watcher
# Watches Wayland clipboard text via `wl-paste --watch` and indexes non-secret snippets into memoryd.

if ! command -v wl-paste >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
  exit 0
fi

RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
MEMORY_SOCK="${AIOS_MEMORY_SOCK:-${RUNTIME_DIR}/aios/memory.sock}"

# Single-instance guard
LOCK_FILE="${RUNTIME_DIR}/aios-clipboard-watch.lock"
exec 9>"${LOCK_FILE}"
flock -n 9 || exit 0

exec wl-paste --type text --watch python3 - "${MEMORY_SOCK}" <<'PY'
import datetime, hashlib, json, os, re, socket, sys

sock_path = sys.argv[1]
text = sys.stdin.read().strip()
if len(text) < 4 or len(text) > 16384:
    sys.exit(0)

# Skip likely secrets, tokens, private keys, or raw passwords
secret_re = re.compile(
    r"(BEGIN [A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{20,}|sk-[A-Za-z0-9_-]{20,}|AIza[0-9A-Za-z_-]{20,}|AKIA[0-9A-Z]{16}|password\s*[:=])",
    re.IGNORECASE,
)
if secret_re.search(text):
    sys.exit(0)

if not os.path.exists(sock_path):
    sys.exit(0)

digest = hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]
now = datetime.datetime.now(datetime.timezone.utc).isoformat()
first_line = text.splitlines()[0].strip()[:72]
doc = {
    "id": f"clipboard-{digest}",
    "path": f"clipboard://{digest}",
    "title": f"Pano: {first_line}",
    "content": text,
    "tags": ["clipboard", "pano"],
    "updated_at": now,
}
req = {
    "jsonrpc": "2.0",
    "id": f"clip-{digest}",
    "method": "memory.index",
    "params": {"document": doc},
}
try:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(1.5)
        s.connect(sock_path)
        s.sendall((json.dumps(req) + "\n").encode("utf-8"))
        s.recv(1024)
except OSError:
    pass
PY
