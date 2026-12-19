# Aether AI OS (`v1.0.8`)

**An AI-native, pure-Wayland, Light Liquid Glass laptop operating system — local-first, voice-capable, security-hardened, and built with Rust + GTK4 + Ubuntu 26.04 Minimal.**

[![Release](https://img.shields.io/badge/release-v1.0.8-0284c7?style=for-the-badge)](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases/tag/v1.0.8)
[![OS Base](https://img.shields.io/badge/Ubuntu-26.04%20Minimal%20(Linux%207.0)-E95420?style=for-the-badge)](https://ubuntu.com)
[![Core](https://img.shields.io/badge/Core-Rust%20%2B%20GTK4%20%2B%20Wayland-0f172a?style=for-the-badge)](https://www.rust-lang.org)
[![Security](https://img.shields.io/badge/Security-AppArmor%20%2B%20Tier--2%20HMAC%20%2B%20bwrap-059669?style=for-the-badge)](#security-architecture)

> **Repository Layout — Source Code and OS Images Are Kept Separate:**
> * **Source Code (`main` branch):** Contains only the Rust core daemons, React/TypeScript AI-Shell, AppArmor confinement profiles, Wayland compositor configs, and declarative `mkosi` image recipes.
> * **Bootable Laptop OS Images (Versioned):** Pre-built, USB-flashable x86_64 disk images and SHA-256 checksums are published separately under **[GitHub Releases](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases)** (`v1.0.8`, ...).

---

## Screenshots (`v1.0.8` — Light Liquid Glass)

| Ambient Desktop Surface | Live AI Copilot Side Drawer (`Alt+Space`) |
| :---: | :---: |
| ![Ambient Desktop](docs/screenshots/01-ambient-desktop.png) | ![AI Copilot](docs/screenshots/02-ai-copilot-drawer.png) |

| Command Palette & Semantic Search (`Ctrl+K`) | Quick System Control (Wi-Fi, BT, PipeWire, Recorder) |
| :---: | :---: |
| ![Command Palette](docs/screenshots/03-command-palette.png) | ![Quick System Control](docs/screenshots/04-quick-system-control.png) |

| 37-Package AI & Modern Apps Hub | Settings — Detailed Hardware, Drivers & Disk Installer |
| :---: | :---: |
| ![Package Hub](docs/screenshots/05-package-hub.png) | ![Hardware and System Settings](docs/screenshots/06-settings-hardware-suite.png) |

| AIOS Kernel Console (Scheduler, A2A, MCP, Triggers) | Modern Files & Semantic Folders Explorer |
| :---: | :---: |
| ![AIOS Kernel](docs/screenshots/07-settings-aios-kernel.png) | ![Files Explorer](docs/screenshots/08-files-semantic-explorer.png) |

---

## Download & Flash Bootable OS Image (`v1.0.8`)

Download the latest bootable x86_64 laptop disk image from **[Releases → v1.0.8](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases/tag/v1.0.8)**.

### 1. Verify Integrity (SHA-256)
```bash
sha256sum -c aether-aios-v1.0.8-laptop-x86_64.img.zst.sha256
```

### 2. Flash to a USB Drive (8 GB+ recommended)
* **Linux (`dd` + `zstd`):**
  ```bash
  zstdcat aether-aios-v1.0.8-laptop-x86_64.img.zst | sudo dd of=/dev/sdX bs=4M status=progress conv=fsync
  ```
* **Windows / macOS / Linux (GUI):**
  1. Decompress the `.img.zst` archive (`zstd -d aether-aios-v1.0.8-laptop-x86_64.img.zst`, 7-Zip, or PeaZip).
  2. Flash the extracted `.img` file to a USB drive using **Balena Etcher** or **Rufus**.
* **BIOS / UEFI Settings:** Enable UEFI boot mode, disable Secure Boot, and boot from the USB drive.
* **Default Session Credentials:** User `aios` · Password `aios` (`greetd` launches the Wayland graphical session automatically; the lock screen authenticates against real Linux PAM).
* **Permanent Bare-Metal NVMe/SATA Installation:** Once booted from Live USB, open **Settings → Hardware & System → Bare-Metal Disk Installer**, pick the target drive (the running OS drive is automatically protected), optionally enable **LUKS2 encryption** and **TPM2 auto-unlock**, preview the plan with **Dry-Run**, and execute a **Tier-2 HMAC-signed** install.

---

## System Architecture

```mermaid
flowchart TB
  subgraph L4["L4 — Light Liquid Glass Shell (Wayland Bottom Layer)"]
    SHELL["aios-shell-host (GTK4 + gtk4-layer-shell + WebKitGTK 6.0)"]
    UI["React + TypeScript AI-Shell (Ambient Desktop · Copilot · Files · Package Hub · Settings)"]
  end

  subgraph L3["L3 — IPC Bridge & AIOS Kernel (Rust / Tokio)"]
    BRIDGE["aios-bridge (127.0.0.1:7420 Concurrent WebSocket ↔ UDS Multiplexer)"]
    AGENT["os-agentd (Hybrid LLM Router · AIOS Kernel · Hardware · MCP · Vault)"]
    MEM["memoryd (SQLite FTS5 + Vector + inotify + Clipboard Watcher)"]
    VOICE["voiced (PipeWire · VAD · Whisper STT · Piper/espeak-ng TTS · Barge-in)"]
  end

  subgraph L2["L2 — Security & Policy Enforcement Layer"]
    POLICY["aios-policy (Tier 0/1/2 · HMAC-SHA256 · Intent Firewall · Capability Tokens)"]
    AA["AppArmor LSM (5 Daemon Profiles) + bwrap Sandbox + Undoable Snapshots"]
  end

  subgraph L1["L1/L0 — Compositor & Ubuntu 26.04 Minimal Base"]
    COMP["labwc (Pure Wayland) + System-Wide Light Liquid Glass GTK3/GTK4/Electron/Ghostty Theme"]
    SYS["Linux 7.0 · PipeWire/WirePlumber · NetworkManager · BlueZ · CUPS · UPower · TPM2"]
  end

  SHELL --> UI
  UI <--> BRIDGE
  BRIDGE <--> AGENT
  BRIDGE <--> MEM
  BRIDGE <--> VOICE
  AGENT --> POLICY
  AGENT --> AA
  AGENT --> COMP
  COMP --> SYS
```

---

## Core Features

### 1. AIOS Kernel & Multi-Agent Runtime
* **Hybrid Smart LLM Router:** Deterministic Tier 0/1 OS commands execute locally with zero LLM latency. Open-ended requests route to your local **Ollama (`:11434`)** / **`llama-server` (`:8080`)** or an optional OpenAI-compatible cloud endpoint. When **Air-Gapped Mode** is enabled, outbound cloud traffic is strictly blocked at the router layer.
* **Voice Assistant (`voiced`):** Real PipeWire capture with WebRTC AEC, `Right Alt` Push-to-Talk (PTT), instant **Barge-in** TTS interruption, battery-aware wake-word suspension below 20%, and 1-click Whisper + Piper model downloading from Settings (`fetch-models.sh`).
* **Vision Screen Analysis:** Captures the active Wayland screen via `grim` and analyzes errors, code, or UI content through a Vision-capable LLM (`/ekran` / `/screen`).
* **Semantic Memory (`memoryd`) & Virtual Folders (`~/Semantic/`):** Automatically indexes `~/Documents`, `~/Downloads`, `~/Notes`, `~/Projects` (including PDF text extraction) plus Wayland clipboard history (`aios-clipboard-watch.sh`). Any semantic search query can be materialized as a real symlink folder under `~/Semantic/<name>`.
* **AIOS Kernel Console:** Agent Scheduler with concurrency & token budgets, Context Store paging/compaction, A2A Shared Blackboard for multi-agent messaging, External MCP Server Registry (`http`/`stdio`), and Proactive Ambient Triggers.
* **Meeting & Lecture Recorder + Auto AI Summary:** Records audio via `pw-record` (plus optional screen video via `wf-recorder`), runs `whisper-cli` transcription and active-LLM summarization on stop, and writes structured Markdown notes to `~/Notes/Recordings/`.

### 2. Detailed Hardware, Display, Audio & System Settings
Aether OS pairs its native Light Liquid Glass controls with a full suite of conflict-free Wayland/GTK graphical system utilities:
* **Quick Control Popover:** Real `nmcli` Wi-Fi scanning/connection, `bluetoothctl` device scanning/pairing, `wpctl` PipeWire speaker/microphone switcher, brightness & volume sliders, `wlsunset` Night Light (4000K), and live Meeting Recorder controls.
* **Detailed Graphical System Settings (Settings → Hardware & System):**
  * **Audio Mixer (`pavucontrol`):** Per-application volume streams, HDMI/Bluetooth codec profiles, and input/output routing.
  * **Display & Graphics Layout (`wdisplays` + `wlr-randr`):** Visual multi-monitor arrangement, resolution, refresh rate (Hz), rotation, and `1.0x–2.0x` HiDPI scaling.
  * **Network, VPN & Static IP (`nm-connection-editor`):** Wi-Fi, Ethernet, WireGuard/OpenVPN profiles, DNS, and Hotspot.
  * **Bluetooth Manager (`blueman-manager`):** Pairing, trusted devices, OBEX file transfer, and audio profiles.
  * **Disks & SMART (`gnome-disks`) & Disk Usage (`baobab`):** Partitioning, LUKS encryption, SMART health checks, and storage breakdown.
  * **Hardware & Sensor Inspector (`hardinfo2`) & Printers (`cups` + `system-config-printer`):** Full PCI/USB/GPU/Vulkan inventory and printer discovery.
* **Live System & Local LLM Resource Monitor:** Polls real CPU load/temperature, RAM, Disk, GPU/VRAM, and loaded Ollama models every 3 seconds with a 1-click **"Unload Local Models / Free Memory"** action.
* **Power Profiles, Keyboard Layout & GPU Drivers:** Real `powerprofilesctl` (`Performance / Balanced / Power Saver`), live keyboard layout switching (`TR / US / DE / GB` via `labwc --reconfigure` + `localectl`), and 1-click proprietary GPU/hardware driver installation via `ubuntu-drivers install`.
* **Laptop Power & Lid Behavior:** Native PAM `swaylock`, automatic idle & pre-sleep locking via `swayidle`, and `systemd-logind` lid-close rules (suspend on battery, lock on AC power).

### 3. Security Architecture
* **3-Tier Capability Policy Engine (`aios-policy`):**
  * **Tier 0 (Autonomous):** Volume, brightness, read-only queries, semantic search, and launching apps.
  * **Tier 1 (Audited / Undoable):** Wi-Fi/Bluetooth changes, file moves, package installation.
  * **Tier 2 (Explicit Signed Approval):** File deletion, outbound email, and bare-metal disk installation require a backend **HMAC-SHA256 signed `ApprovalToken`** and are recorded in the live Audit Log.
* **Intent Firewall & Capability Tokens:** Blocks prompt-injection target drift and issues workspace/network/TTL-scoped capability tokens for coding agents.
* **AI Secrets Vault (`0600`):** Stores API keys (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `GITHUB_TOKEN`) in `~/.config/aios/secrets-vault.json` and exports `~/.config/aios/agent-env.sh` (`0600`) to interactive shells and coding agents while **strictly blocking access from LLMs and `memoryd`**.
* **AppArmor LSM + Bubblewrap (`bwrap`) + Undoable Snapshots:** All 5 core daemons run under AppArmor profiles. `aether-sandbox.sh` isolates agent workspaces with `bwrap`, and `aether-snapshot.sh` takes automatic pre-delete and on-demand restorable directory snapshots.
* **Hardware Security:** Real TPM 2.0 (`/dev/tpmrm0`) and fingerprint (`fprintd`) detection plus `systemd-sysupdate` A/B root partition definitions.

---

## Package Hub — 37 One-Click Applications

All packages are defined in [os-build/catalog/packages.json](os-build/catalog/packages.json) with live-verified upstream sources. Installed desktop apps automatically appear in the Dynamic Dock on the home canvas.

| Category | Applications |
| :--- | :--- |
| **AI Agents & Computer Use (13)** | Claude Code, Antigravity (`agy`), OpenCode, OpenAI Codex, Goose AI Agent, Agent TARS (UI-TARS), Browser-Use, Open Interpreter, Screenpipe (OCR Memory), Hermes, OpenClaw, Herdr, Claude Code Router |
| **Modern Wayland Apps (4)** | Zed AI Editor, Zen Browser, Ghostty Terminal *(preinstalled)*, Yazi File Manager |
| **Local LLM, Voice & Clustering (11)** | Ollama, Jan (Local ChatGPT), AnythingLLM RAG, LM Studio, Open WebUI, Exo GPU Cluster, Unsloth, openWakeWord, Kokoro-82M TTS, BionicGPT, LiteLLM Router |
| **Development & Automation (6)** | n8n AI Workflow Automation, VS Code, Google Chrome, Magnitude, GHex, KickSide (Wippy) |
| **System & Remote Access (3)** | Remmina, GParted, Tailscale |

---

## Keyboard Shortcuts & Palette Commands

| Shortcut / Command | Action |
| :--- | :--- |
| `Ctrl + K` | Open Command Palette & Semantic Memory Search |
| `Alt + Space` | Toggle Live AI Copilot Side Drawer |
| `Right Alt` (Hold) | Push-to-Talk Voice Input |
| `Ctrl + L` | Lock Screen (`swaylock` PAM) |
| `Esc` | Dismiss overlays or interrupt speaking assistant (`barge-in`) |
| `/search <query>` · `/recall <query>` | Search `memoryd` documents/clipboard & episodic session recall |
| `/screen [question]` | Capture screen (`grim`) and analyze via Vision LLM |
| `/record` | Start/stop meeting recording & generate AI summary |
| `/semantic <name> <query>` | Materialize a virtual symlink folder in `~/Semantic/<name>` |
| `/audio` · `/displays` · `/vpn` · `/bluetooth` · `/disks` · `/printer` · `/monitor` | Launch the corresponding detailed hardware/system settings panel |

---

## Monorepo Structure

```text
├── crates/
│   ├── aios-protocol/          # Typed JSON-RPC 2.0, Generative UI cards, and NDJSON IPC framing
│   └── aios-policy/            # 3-tier capability PolicyEngine, HMAC-SHA256, Intent Firewall, CapabilityToken
├── services/
│   ├── os-agentd/              # Core OS Agent daemon, hybrid LLM router, AIOS Kernel, hardware/vault/disk
│   ├── memoryd/                # SQLite FTS5 + vector hybrid semantic memory, PDF + inotify + clipboard indexer
│   ├── voiced/                 # PipeWire voice pipeline, VAD, Whisper STT, Piper/espeak-ng TTS, Barge-in
│   ├── aios-bridge/            # Concurrent WebSocket (127.0.0.1:7420) ↔ UDS JSON-RPC multiplexer
│   ├── aios-shell-host/        # GTK4 + gtk4-layer-shell + WebKitGTK 6.0 fullscreen shell host
│   ├── aether-compositor/      # Smithay-based compositor workspace
│   └── aetherctl/              # CLI control and diagnostics utility
├── shell/ai-shell/             # React + TypeScript + Vite Light Liquid Glass desktop shell
├── compositor/                 # labwc / niri configurations and surface-ctl.sh
├── os-build/                   # mkosi Ubuntu 26.04 image recipes, AppArmor, systemd units, theme, package catalog
└── docs/                       # Technical architecture, Liquid Glass design guide, and v1.0.8 screenshots
```

---

## Build from Source & Development

### 1. Rust Workspace & Automated Tests (94 Unit + E2E Tests)
```bash
cargo test --workspace
cargo build --release --workspace
```

### 2. Web Desktop Shell (`ai-shell`)
```bash
cd shell/ai-shell
npm ci
npm run build
```

### 3. Build Bootable Physical Laptop OS Image (`mkosi`)
```bash
bash os-build/scripts/build-laptop-image.sh
```
Generated images are written to `os-build/mkosi/build/` (git-ignored and distributed separately via versioned GitHub Releases).

---

## Documentation & Release History

* [Technical Architecture & Engineering Guide](docs/architecture.md)
* [Liquid Glass OS GUI Design Research & Implementation Guide](docs/liquid-glass-design-research.md)
* [Changelog](CHANGELOG.md)
* **[Latest Release: `v1.0.8`](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases/tag/v1.0.8)**
