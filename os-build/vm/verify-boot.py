#!/usr/bin/env python3
"""Automated QEMU/KVM UEFI boot & live inside-VM verification for Aether AI OS."""
import json
import os
import pty
import re
import select
import subprocess
import sys
import time

IMG = sys.argv[1] if len(sys.argv) > 1 else "/opt/herdr-sentinel/ai-native-os/os-build/mkosi/build/aios-laptop.raw"
PASSWORD = os.environ.get("AIOS_VM_ROOT_PASSWORD", "aios")

REQUIRED_SYSTEM_SERVICES = ("greetd", "NetworkManager", "apparmor")
REQUIRED_USER_DAEMONS = (
    "memoryd",
    "voiced",
    "os-agentd",
    "aios-bridge",
    "labwc",
    "aios-shell-host",
)

VERIFY_SCRIPT = r"""cat <<'__AIOS_VERIFY_EOF__' > /tmp/aios-verify.sh
#!/usr/bin/env bash
set -u
fail=0
printf '=== AIOS_VERIFY_''START ===\n'

echo '=== OS RELEASE ==='
cat /etc/os-release || fail=1

echo '=== SHELL HOST ABI CHECK ==='
/opt/aios/bin/aios-shell-host --check-env || fail=1

echo '=== AIOS BINARIES ==='
ls -lh /opt/aios/bin/ || fail=1

echo '=== SYSTEM SERVICES ==='
for svc in greetd NetworkManager apparmor; do
  state=$(systemctl is-active "$svc" 2>&1 || true)
  echo "$svc: $state"
  [ "$state" = "active" ] || fail=1
done

echo '=== AIOS USER DAEMONS ==='
for _i in $(seq 1 12); do
  ps_out=$(ps -u aios -o pid,comm 2>&1 || true)
  if echo "$ps_out" | grep -q "aios-shell-host" && echo "$ps_out" | grep -q "aios-bridge"; then
    break
  fi
  sleep 1
done
echo "$ps_out"
for proc in memoryd voiced os-agentd aios-bridge aether-composit labwc aios-shell-host; do
  echo "$ps_out" | grep -q "$proc" || { echo "MISSING_DAEMON: $proc"; fail=1; }
done

echo '=== LIVE WEBSOCKET PORT 7420 ==='
if ss -tlnp 2>/dev/null | grep 7420; then
  :
else
  echo "MISSING_PORT_7420"
  fail=1
fi

echo '=== LEGACY DE CHECK ==='
if which gnome-shell Xorg 2>&1; then
  echo "UNEXPECTED_LEGACY_DE"
  fail=1
else
  echo "CLEAN_NO_LEGACY_DE"
fi

echo '=== LIVE AETHERCTL STATUS ==='
if ! su -s /bin/bash aios -c 'XDG_RUNTIME_DIR=/run/user/$(id -u) /opt/aios/bin/aetherctl status --json'; then
  echo "AETHERCTL_STATUS_FAILED"
  fail=1
fi

echo '=== LIVE AETHERCTL ASK IMMERSIVE ==='
if ! su -s /bin/bash aios -c 'XDG_RUNTIME_DIR=/run/user/$(id -u) /opt/aios/bin/aetherctl ask "tam ekran yap" --json'; then
  echo "AETHERCTL_ASK_IMMERSIVE_FAILED"
  fail=1
fi

echo '=== LIVE AETHERCTL ASK TIER2 APPROVAL ==='
if ! su -s /bin/bash aios -c 'XDG_RUNTIME_DIR=/run/user/$(id -u) /opt/aios/bin/aetherctl ask "dosya sil /home/aios/test.txt" --json'; then
  echo "AETHERCTL_ASK_APPROVAL_FAILED"
  fail=1
fi

printf 'QEMU_VERIFY_RC=%d\n' "$fail"
printf 'QEMU_VERIFY_''DONE\n'
__AIOS_VERIFY_EOF__
bash /tmp/aios-verify.sh
"""


def parse_sections(exec_output: str) -> dict[str, str]:
    """Splits captured verification output into named `=== SECTION ===` blocks."""
    sections: dict[str, str] = {}
    current_name = None
    current_lines: list[str] = []
    header_re = re.compile(r"^=== ([A-Z0-9 _-]+) ===$")

    for line in exec_output.splitlines():
        m = header_re.match(line.strip())
        if m:
            if current_name is not None:
                sections[current_name] = "\n".join(current_lines).strip()
            current_name = m.group(1)
            current_lines = []
        elif current_name is not None:
            current_lines.append(line)

    if current_name is not None:
        sections[current_name] = "\n".join(current_lines).strip()
    return sections


def extract_json_object(section_text: str) -> dict:
    """Extracts the first JSON object from a noisy console section."""
    start = section_text.find("{")
    end = section_text.rfind("}")
    if start < 0 or end < start:
        raise ValueError("no JSON object found in section output")
    return json.loads(section_text[start : end + 1])


def validate_verification_output(raw_output: str) -> list[str]:
    """Validates all inside-VM boot and live AI RPC assertions, returning error messages."""
    clean = re.sub(r"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)", "", raw_output)
    clean = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", clean).replace("\r", "")
    marker = "=== AIOS_VERIFY_START ==="
    idx = clean.rfind(marker)
    if idx < 0:
        return ["verification script execution start marker not observed"]

    exec_out = "\n".join(line.strip() for line in clean[idx + len(marker) :].splitlines())
    if "\nQEMU_VERIFY_DONE" not in exec_out:
        return ["verification script did not reach QEMU_VERIFY_DONE"]

    errors: list[str] = []
    rc_match = re.search(r"^QEMU_VERIFY_RC=(\d+)$", exec_out, re.M)
    if not rc_match:
        errors.append("missing QEMU_VERIFY_RC exit status line")
    elif rc_match.group(1) != "0":
        errors.append(f"in-VM verification reported non-zero status rc={rc_match.group(1)}")

    sections = parse_sections(exec_out)

    os_rel = sections.get("OS RELEASE", "")
    if not os_rel:
        errors.append("missing OS RELEASE output")

    sys_svcs = sections.get("SYSTEM SERVICES", "")
    for svc in REQUIRED_SYSTEM_SERVICES:
        if f"{svc}: active" not in sys_svcs:
            errors.append(f"systemd service '{svc}' is not active")

    daemons = sections.get("AIOS USER DAEMONS", "")
    for proc in REQUIRED_USER_DAEMONS:
        if proc not in daemons:
            errors.append(f"user daemon '{proc}' is not running under user 'aios'")

    ws_port = sections.get("LIVE WEBSOCKET PORT 7420", "")
    if "7420" not in ws_port:
        errors.append("websocket port 7420 is not listening")

    legacy_de = sections.get("LEGACY DE CHECK", "")
    if "CLEAN_NO_LEGACY_DE" not in legacy_de:
        errors.append("CLEAN_NO_LEGACY_DE check failed")

    status_sec = sections.get("LIVE AETHERCTL STATUS", "")
    try:
        status_json = extract_json_object(status_sec)
        if "telemetry" not in status_json or "voice_models" not in status_json:
            errors.append("aetherctl status JSON missing telemetry or voice_models")
    except Exception as exc:
        errors.append(f"aetherctl status --json failed: {exc}")

    immersive_sec = sections.get("LIVE AETHERCTL ASK IMMERSIVE", "")
    if "immersive" not in immersive_sec:
        errors.append("aetherctl ask 'tam ekran yap' output did not contain 'immersive'")
    else:
        try:
            immersive_json = extract_json_object(immersive_sec)
            if immersive_json.get("surface_mode") != "immersive":
                errors.append(
                    f"expected surface_mode=='immersive', got {immersive_json.get('surface_mode')!r}"
                )
        except Exception as exc:
            errors.append(f"aetherctl ask immersive JSON parse failed: {exc}")

    approval_sec = sections.get("LIVE AETHERCTL ASK TIER2 APPROVAL", "")
    if "approval" not in approval_sec:
        errors.append("aetherctl ask 'dosya sil /home/aios/test.txt' output did not contain 'approval'")
    else:
        try:
            approval_json = extract_json_object(approval_sec)
            cards = approval_json.get("cards") or []
            if not any(isinstance(c, dict) and c.get("type") == "approval" for c in cards):
                errors.append("Tier 2 delete gate JSON did not include an 'approval' card")
        except Exception as exc:
            errors.append(f"aetherctl ask Tier 2 approval JSON parse failed: {exc}")

    return errors


def main() -> int:
    accel = (
        ["-accel", "kvm", "-cpu", "host"]
        if (os.path.exists("/dev/kvm") and os.access("/dev/kvm", os.R_OK | os.W_OK))
        else ["-accel", "tcg", "-cpu", "max"]
    )
    cmd = [
        "qemu-system-x86_64",
        "-machine", "q35",
        *accel,
        "-smp", "4",
        "-m", "2048",
        "-bios", "/usr/share/ovmf/OVMF.fd",
        "-drive", f"file={IMG},format=raw,if=virtio,snapshot=on",
        "-nographic",
        "-no-reboot",
    ]

    master, slave = pty.openpty()
    proc = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
    os.close(slave)

    buf = b""
    deadline = time.time() + 90
    sent_login = False
    sent_pass = False
    sent_verify = False

    while time.time() < deadline:
        r, _, _ = select.select([master], [], [], 0.25)
        if r:
            try:
                chunk = os.read(master, 4096)
                if not chunk:
                    break
                buf += chunk
            except OSError:
                break
        text = buf.decode("utf-8", errors="replace")
        if not sent_login and "aether-aios login:" in text:
            sent_login = True
            time.sleep(0.2)
            os.write(master, b"root\n")
        elif sent_login and not sent_pass and "Password:" in text:
            sent_pass = True
            time.sleep(0.2)
            os.write(master, f"{PASSWORD}\n".encode())
        elif sent_pass and not sent_verify and ("root@aether-aios:" in text or "~#" in text):
            sent_verify = True
            os.write(master, VERIFY_SCRIPT.encode())
        if "\nQEMU_VERIFY_DONE" in text.replace("\r", ""):
            break

    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
    os.close(master)

    out = buf.decode("utf-8", errors="replace")
    idx = out.find("Aether AI-Native Laptop OS")
    print(out[max(0, idx - 10):] if idx >= 0 else out[-4000:])

    errors = validate_verification_output(out)
    if errors:
        for err in errors:
            print(f"[verify-boot] FAIL: {err}", file=sys.stderr)
        return 1

    print("[verify-boot] ALL INSIDE-VM CHECKS AND LIVE AI RPC ASSERTIONS PASSED")
    return 0


if __name__ == "__main__":
    sys.exit(main())
