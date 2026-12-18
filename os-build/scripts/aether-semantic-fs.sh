#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — Semantic Virtual Filesystem Helper (~/Semantic/)
# Creates browsable symlink views backed by memoryd semantic queries so any Linux app can open them.
# Usage: aether-semantic-fs.sh <view-name> <query>

if [[ $# -lt 2 ]]; then
  echo "Usage: aether-semantic-fs.sh <view-name> <query>" >&2
  exit 2
fi

VIEW_NAME="$1"
shift
QUERY="$*"
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
AGENT_SOCK="${AIOS_AGENT_SOCK:-${RUNTIME_DIR}/aios/agent.sock}"

python3 - "${AGENT_SOCK}" "${VIEW_NAME}" "${QUERY}" <<'PY'
import json, socket, sys
sock_path, view_name, query = sys.argv[1], sys.argv[2], sys.argv[3]
req = {
    "jsonrpc": "2.0",
    "id": "semfs-1",
    "method": "agent.semantic_view_create",
    "params": {"name": view_name, "query": query},
}
with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
    s.settimeout(5.0)
    s.connect(sock_path)
    s.sendall((json.dumps(req) + "\n").encode("utf-8"))
    data = b""
    while not data.endswith(b"\n"):
        chunk = s.recv(4096)
        if not chunk:
            break
        data += chunk
print(data.decode("utf-8", errors="replace").strip())
PY
