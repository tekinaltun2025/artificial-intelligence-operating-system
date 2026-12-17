#!/usr/bin/env python3
"""Automated QEMU/KVM UEFI boot & live inside-VM verification for Aether AI OS."""
import os
import pty
import select
import subprocess
import sys
import time

IMG = sys.argv[1] if len(sys.argv) > 1 else "/opt/herdr-sentinel/ai-native-os/os-build/mkosi/build/aios-laptop.raw"
PASSWORD = os.environ.get("AIOS_VM_ROOT_PASSWORD", "aios")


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
    deadline = time.time() + 60
    sent_login = False
    sent_pass = False
    sent_verify = False
    verified = False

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
            verify_cmd = (
                "echo '=== OS RELEASE ==='; cat /etc/os-release; "
                "echo '=== SHELL HOST ABI CHECK ==='; /opt/aios/bin/aios-shell-host --check-env; "
                "echo '=== AIOS BINARIES ==='; ls -lh /opt/aios/bin/; "
                "echo '=== SYSTEM SERVICES ==='; systemctl is-active greetd NetworkManager apparmor || true; "
                "echo '=== AIOS USER DAEMONS ==='; sleep 2; ps -u aios -o pid,comm 2>&1 || true; "
                "echo '=== LIVE WEBSOCKET PORT 7420 ==='; ss -tlnp 2>/dev/null | grep 7420 || true; "
                "echo '=== LEGACY DE CHECK ==='; which gnome-shell Xorg 2>&1 || echo CLEAN_NO_LEGACY_DE; "
                "echo QEMU_VERIFY_''DONE\n"
            )
            os.write(master, verify_cmd.encode())
        if "\nQEMU_VERIFY_DONE" in text.replace("\r", ""):
            verified = True
            break

    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
    os.close(master)

    out = buf.decode("utf-8", errors="replace")
    idx = out.find("Aether AI-Native Laptop OS")
    print(out[max(0, idx - 10):] if idx >= 0 else out[-3000:])
    return 0 if verified else 1


if __name__ == "__main__":
    sys.exit(main())
