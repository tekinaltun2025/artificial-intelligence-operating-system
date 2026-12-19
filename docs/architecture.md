# AI-Native Laptop Operating System: Technical Architecture & Engineering Guide

This document defines the production architecture and ready-to-use engineering/runtime prompts for an **AI-Native / Post-Desktop** laptop operating system built on **Ubuntu Minimal** — replacing traditional desktop metaphors (taskbar, start menu, floating window piles, classic file manager, X11) with a **voice-first + keyboard/mouse** full-screen AI workspace that embeds traditional Linux apps on demand as **frameless task surfaces**.

---

## 1. Vision, Target Hardware & Design Principles

### 1.1. Core Philosophy: "OS = Invisible Foundation + Intent-Driven Live Canvas"
In traditional operating systems, users hunt for applications, browse directory trees, resize windows, and dig through scattered settings panels. In Aether AI OS:
- **Ubuntu** is not used as a desktop environment; it serves strictly as an invisible **L0 hardware compatibility, kernel, driver, networking, audio, and security isolation** foundation.
- The primary interface is a full-screen, intent-driven workspace called the **Ambient AI Canvas** (`ai-shell`).
- Static menus are replaced by context-aware **Generative UI Cards** (summaries, action lists, security approval gates, and live hardware controls).

### 1.2. Target Hardware Profile (Consumer & Developer Laptops)
- **CPU & Graphics:** x86_64 Intel/AMD CPU + integrated GPU (iGPU — Vulkan/VA-API), optional discrete GPU (NVIDIA/AMD CUDA/ROCm), or integrated NPU.
- **Battery & Thermal Constraints:** Always-on AI components must not spin up fans or drain battery. Voice detection and deterministic routing stay on low-power CPU/NPU; heavy inference routes on demand to local GPU or optional cloud models.
- **Laptop Peripherals:** Wi-Fi, Bluetooth (especially A2DP/HFP audio headsets), touchpad gestures, HiDPI fractional scaling, screen brightness, lid-close suspend/lock, and external monitor hotplugging.

### 1.3. Interaction Hierarchy (Voice → Keyboard → Mouse/Touchpad)
1. **Primary Input — Voice-First:**
   - **Push-to-Talk (Default / Recommended):** A single physical hotkey (`Right Alt` hold) prevents false triggers in cafes, offices, and meetings while protecting privacy.
   - **Wake-Word (Optional):** Hands-free usage at home; automatically suspends when battery drops below 20%.
   - **Real-Time Barge-in:** Speaking or pressing a key while TTS is playing flushes the audio buffer within milliseconds and immediately transitions to listening.
2. **Secondary Input — Keyboard (Silent Fast Mode):**
   - `Ctrl+K` opens the instant Command Palette & semantic search; `Alt+Space` toggles the AI Copilot side drawer; keyboard shortcuts cover all system actions.
3. **Tertiary Input — Mouse / Touchpad:**
   - Clicking Generative UI card actions, dragging files, and performing precision work inside embedded traditional apps.
   - **Golden Rule:** *Voice summarizes and directs; the screen presents readable details, structured options, and visual controls.*

### 1.4. Removed Legacy Layers vs. Retained Ubuntu Foundation

| Removed Legacy Layer | AI-Native Replacement | Retained Ubuntu Minimal Foundation |
| :--- | :--- | :--- |
| GNOME, KDE, XFCE desktop shells | `ai-shell` (Full-screen Ambient Canvas) | Ubuntu 26.04 Minimal & Linux 7.0 Kernel |
| X11 / Xorg server | Pure Wayland Compositor (`labwc` / `Niri` / `Smithay`) | Linux GPU/NPU/Wi-Fi/Touchpad drivers |
| Taskbar, start menu, desktop icons | Intent-driven commands + Generative UI cards + Dynamic Dock | `systemd` service management & `logind` |
| Folder-first file navigation | `memoryd` (Semantic Memory + `~/Semantic/` virtual views) | `PipeWire` + `WirePlumber` (low-latency audio) |
| Legacy GNOME Control Center | Natural-language D-Bus controls + Wayland hardware utilities | `NetworkManager`, `BlueZ`, `UPower`, `power-profiles-daemon` |
| Unconfined installs | Isolated `Flatpak` + `bwrap` + capability `aios-policy` | `AppArmor`, `seccomp`, `systemd-boot`, `Plymouth` |

### 1.5. Traditional App Philosophy ("On-Demand Embedded Surfaces")
Users do not boot into an empty desktop covered in icons. Yet when a task genuinely requires a browser, IDE (VS Code / Zed), PDF reader, or graphical utility, the system launches it cleanly without friction:
- Traditional apps launch **without legacy desktop chrome** as an embedded task surface (`split` or `immersive` mode) alongside the AI context rail.
- Users can inspect or summarize active screen content via voice or `Ctrl+K` (`/screen`).

---

## 2. Layered System Architecture (L0–L4)

The operating system is composed of five decoupled layers connected over strongly typed IPC contracts:

```mermaid
flowchart TB
    subgraph L4["L4: AI-Native UI / Ambient Shell (ai-shell)"]
        CANVAS["Ambient Canvas & Generative UI Cards"]
        INPUT["Push-to-Talk / Command Palette / Barge-in"]
        SURFACE_HOST["Embedded Application Host Surface"]
    end

    subgraph L3["L3: OS Agent Runtime & Semantic Memory"]
        AGENT["os-agentd (Hybrid Router + AIOS Kernel)"]
        POLICY["aios-policy (3-Tier Capabilities & HMAC Audit)"]
        MEMORY["memoryd (SQLite + Vector + FTS5)"]
        TOOLS["D-Bus / MCP / Hardware Tool Bridge"]
    end

    subgraph L2["L2: Voice & Multimodal Perception (voiced)"]
        AUDIO_PIPE["PipeWire WebRTC AEC + RNNoise"]
        VAD["Silero VAD + Optional Wake-Word"]
        STT["Local STT (whisper.cpp / Sherpa-ONNX)"]
        TTS["Streaming TTS (Piper / Kokoro / espeak-ng)"]
    end

    subgraph L1["L1: Minimal Wayland Compositor"]
        COMP["labwc / Niri (Production) -> Smithay (Custom)"]
        LAYER["wlr-layer-shell (ai-shell bottom/overlay layer)"]
        FLATPAK_APP["On-Demand Native / Flatpak Applications"]
    end

    subgraph L0["L0: Ubuntu Minimal + Linux 7.0 Kernel"]
        KERNEL["Linux Kernel + GPU/NPU/Wi-Fi Firmware"]
        SYS["systemd + PipeWire + NetworkManager + BlueZ + CUPS"]
        SEC["AppArmor + seccomp + Bubblewrap + Flatpak Portal"]
    end

    INPUT --> AGENT
    AUDIO_PIPE --> VAD --> STT --> AGENT
    AGENT --> TTS --> AUDIO_PIPE
    AGENT --> POLICY --> TOOLS
    AGENT --> MEMORY
    AGENT --> CANVAS
    TOOLS --> SYS
    TOOLS --> COMP
    CANVAS --> LAYER --> COMP
    SURFACE_HOST <--> FLATPAK_APP
    FLATPAK_APP --> COMP
    COMP --> KERNEL
    SYS --> KERNEL
    SEC --> FLATPAK_APP
```

---

### 2.1. L0 — Ubuntu Minimal + Linux Kernel Foundation
*Goal: Full laptop hardware compatibility with zero legacy desktop bloat.*

- **Base System:** `ubuntu-minimal` + `linux-image-generic` + `linux-firmware` + Mesa Vulkan / Intel VA-API drivers.
- **Audio Stack:** `PipeWire` + `WirePlumber` configured with **WebRTC Acoustic Echo Cancellation (`module-echo-cancel`)** so TTS playback never self-triggers the microphone.
- **Hardware & Power Management:** `NetworkManager` (Wi-Fi/VPN), `BlueZ` (Bluetooth), `UPower` + `power-profiles-daemon`, `brightnessctl`, `wlr-randr`, `wlsunset`, `swayidle`, and `systemd-logind` lid-close rules.
- **Security & Isolation:** `AppArmor` LSM profiles for all 5 core daemons, `bubblewrap` (`bwrap`) workspace sandboxing, `Flatpak` + Wayland XDG portals, TPM 2.0 (`tpm2-tools`), and `fprintd`.
- **Boot Experience:** `systemd-boot` + `Plymouth` → direct Wayland session via `greetd` + native PAM `swaylock`.

---

### 2.2. L1 — Minimal Wayland Compositor & Embedded Surfaces
*Goal: Manage both the full-screen AI shell and native Wayland applications via IPC in milliseconds.*

- **Compositor Path:**
  - **Current Production (`labwc` / `Niri`):** Lightweight pure-Wayland compositor launching `aios-shell-host` on the `bottom` layer (`exclusive-zone -1`) so native applications open seamlessly above the Light Liquid Glass canvas.
  - **Custom Compositor (`aether-compositor`):** Rust `Smithay`-based compositor workspace for deep scene-graph integration.
- **Surface Modes:**
  1. `ambient`: Clean Ambient Canvas with clock, quick actions, dynamic installed-apps dock, and VoicePill.
  2. `split`: Main pane (70%) hosts an embedded native/Flatpak app; side rail (30%) displays live AI context cards.
  3. `immersive`: Full-screen application with on-demand floating AI controls.

---

### 2.3. L2 — Voice & Multimodal Perception (`voiced`)
*Goal: Convert laptop microphone audio into a battery-friendly, low-latency, interruptible interaction stream.*

- **Audio Pipeline:**
  1. `PipeWire (WebRTC AEC)` → clean 16 kHz mono PCM stream.
  2. **Triggering:** `Right Alt` Push-to-Talk (zero false positives) + adaptive VAD + optional `openWakeWord` (auto-paused below 20% battery).
  3. **Local STT:** `whisper-cli` (`whisper.cpp`) with local quantized models (`/var/lib/aios/models/`).
  4. **Streaming TTS:** `Piper` neural voices with automatic `espeak-ng` fallback and instant process-kill **Barge-in** cancellation.
- **Latency Targets:** `< 300 ms` for deterministic local OS commands; `< 900 ms` for first local LLM response.

---

### 2.4. L3 — OS Agent Runtime, Tool Bridge & Semantic Memory (`os-agentd`, `memoryd`)
*Goal: Translate user intent into safe, audited, deterministic operating system actions.*

#### A. 3-Tier Hybrid Model Router
- **Tier 0 — Deterministic Local Matcher (0–50 ms):** Handles volume, brightness, Wi-Fi, Bluetooth, battery, surface control, and quick actions directly via D-Bus/IPC without invoking an LLM.
- **Tier 1 — Local Quantized LLM (`Ollama` / `llama-server`):** Offline, private summarization, semantic recall, vision analysis, and multi-step planning.
- **Tier 2 — Optional Cloud Frontier LLM:** OpenAI-compatible endpoint strictly gated by the **Air-Gapped Mode** toggle.

#### B. Typed System Tool Catalog (D-Bus / MCP / Hardware)
The agent never executes raw unvalidated shell output from an LLM; every capability is exposed as a typed RPC tool:
- `system.audio.*` (`wpctl`, PipeWire sink/source switching, `pavucontrol`)
- `system.display.*` (`brightnessctl`, `wlr-randr`, `wlsunset`, `wdisplays`)
- `system.network.*` & `system.bluetooth.*` (`nmcli`, `bluetoothctl`, `nm-connection-editor`, `blueman-manager`)
- `system.power.*` & `hardware.*` (`powerprofilesctl`, `lspci`, `ubuntu-drivers`, `lsblk`, `install-to-disk.sh`)
- `surface.*` (`launch_embedded`, `set_mode`, `close_app`, `lock_screen`)
- `memory.*` (`index`, `search`, `stats`, `~/Semantic/` virtual views)
- `kernel.*` (Scheduler, Context Store, A2A Blackboard, External MCP Registry, Ambient Triggers)

#### C. Semantic Memory (`memoryd`)
- **Storage:** Local **SQLite** combining full-text search (**`FTS5`**) with dense trigram/embedding vectors via Reciprocal Rank Fusion (RRF).
- **Indexed Sources:** `inotify` directory watcher across `~/Documents`, `~/Downloads`, `~/Notes`, and `~/Projects` (including PDFs via `pdftotext`), plus Wayland clipboard history.
- **Hardcoded Secret Denylist:** `.ssh`, `.env`, `keyrings`, `id_rsa`, `id_ed25519`, `cookies.sqlite`, `Login Data`, `/etc/shadow`, `secrets-vault.json`, and `agent-env.sh` are strictly blocked in both `aios-policy` and AppArmor.

#### D. Capability-Based Policy Engine (`aios-policy`)
Every sensitive action passes through `PolicyEngine` + `IntentFirewall`:

| Risk Tier | Behavior | Examples |
| :--- | :--- | :--- |
| **Tier 0 — Low Risk (Auto)** | Executes immediately | Volume, brightness, battery, semantic search, opening/focusing apps |
| **Tier 1 — Medium Risk (Audited / Undoable)** | Logged & reversible | File moves/edits, Wi-Fi/BT switching, package installation |
| **Tier 2 — High Risk (Explicit HMAC Approval)** | Hard-blocked without a backend HMAC-SHA256 signed `ApprovalToken` | Permanent file deletion, outbound email, privileged commands, bare-metal disk installation (`system.disk_install`) |

Every decision is written to an append-only JSONL audit log and streamed live to the UI.

---

### 2.5. L4 — AI-Native UI / Light Liquid Glass Shell (`ai-shell` + `aios-shell-host`)
- **Stack:** Native GTK4 + `gtk4-layer-shell` + WebKitGTK 6.0 host serving a React + TypeScript + Vite Light Liquid Glass interface over a local embedded HTTP server and concurrent WebSocket bridge (`aios-bridge` at `127.0.0.1:7420/rpc`).
- **UX State Machine:** `Ambient` → `Listening` → `Streaming` → `Card Canvas` → `Embedded Split` → `Approval`.
- **Supported Generative UI Card Types:** `summary`, `action_list`, `approval`, `system_control`, `embedded_surface`, `media_or_timer`, plus structured tables and live metrics.

#### Generative UI Card JSON Contract (Example)
```json
{
  "turn_id": "turn_20261219_094901",
  "surface_mode": "split",
  "spoken_text": "Connected your Bluetooth headphones, opened the contract PDF on the left, and highlighted 3 high-risk clauses.",
  "cards": [
    {
      "id": "card_sys_bt",
      "type": "system_control",
      "title": "Bluetooth Audio",
      "status": "connected",
      "subtitle": "WH-1000XM5 • Battery 82% • A2DP",
      "actions": [
        { "id": "bt_disconnect", "label": "Disconnect", "tier": 1 }
      ]
    },
    {
      "id": "card_contract_risks",
      "type": "action_list",
      "title": "High-Risk Clauses (3)",
      "items": [
        {
          "title": "Clause 7.2 — Unilateral Termination Penalty",
          "detail": "Imposes a 20% penalty without 30 days' prior written notice.",
          "severity": "high"
        },
        {
          "title": "Clause 11.4 — Uncapped Indemnification",
          "detail": "No upper liability cap is defined.",
          "severity": "high"
        }
      ],
      "actions": [
        { "id": "draft_revision", "label": "Draft Revision Note", "tier": 0 },
        { "id": "send_legal", "label": "Email Legal Team", "tier": 2 }
      ]
    }
  ],
  "embedded_surface": {
    "app_id": "org.gnome.Evince",
    "target": "/home/aios/Documents/Supplier_Agreement_2026.pdf",
    "layout": "left_70"
  }
}
```

---

## 3. IPC Contract & End-to-End Data Flow

### 3.1. IPC Topology
All core daemons run in the user session (`systemd --user`) and communicate over **Unix Domain Sockets (UDS)** using **JSON-RPC 2.0** (NDJSON framing for streams):
- `/run/user/$UID/aios/voiced.sock` — Voice state machine, STT partials, TTS synthesis, and barge-in events.
- `/run/user/$UID/aios/agent.sock` — `ai-shell` ↔ `os-agentd` turns, hardware controls, vault, kernel, and approvals.
- `/run/user/$UID/aios/memory.sock` — `os-agentd` ↔ `memoryd` semantic indexing and search.
- `ws://127.0.0.1:7420/rpc` — Concurrent `aios-bridge` WebSocket multiplexer bridging the WebKitGTK shell to all UDS daemons.
- **System / Session D-Bus** — `NetworkManager`, `BlueZ`, `UPower`, `PipeWire`, `logind`.

---

## 4. Reproducible OS Image Build Pipeline (`mkosi`)

- **Tooling:** Declarative `mkosi` recipes under `os-build/mkosi/` (`mkosi.conf` + `mkosi.profiles/laptop/mkosi.conf`).
- **Base:** `ubuntu-minimal` (Ubuntu 26.04 Resolute) + Linux 7.0 kernel + `linux-firmware`.
- **Removed Desktop Bloat:** `ubuntu-desktop`, `gnome-shell`, `gnome-session`, `gdm3`, `plasma-desktop`, `sddm`, `xorg`, `nautilus`, `dolphin`, `thunar`, `pulseaudio`.
- **Staged Overlay (`os-build/scripts/stage-rootfs-overlay.sh`):** Release Rust binaries (`/opt/aios/bin/`), production `ai-shell` bundle (`/opt/aios/shell/`), 37-package catalog (`/etc/aios/packages.json`), AppArmor profiles (`/etc/apparmor.d/`), `systemd --user` units, `logind` laptop lid config, `systemd-sysupdate` A/B definitions, and system-wide Light Liquid Glass GTK/Electron/Ghostty/Foot themes.
- **Release Distribution:** Bootable disk images are compressed with `zstd` (`aether-aios-vX.Y.Z-laptop-x86_64.img.zst`) + SHA-256 and published separately via versioned GitHub Releases.

---

## 5. Production Prompts (Engineering & Runtime)

### 5.1. Master Engineering Prompt (For Coding Agents)

````markdown
You are a Principal Systems Architect and Senior OS Engineer building an Ubuntu-based, post-desktop, AI-Native Laptop Operating System.

## Mission
Design and implement an AI-Native OS built on top of **Ubuntu Minimal** (hardware/kernel/PipeWire/NetworkManager/BlueZ/Flatpak only), completely replacing traditional desktop metaphors (no GNOME/KDE, no X11-first desktop, no taskbar, no start menu, no desktop icons).

## Non-Negotiable Product Constraints
1. **Target Hardware:** Consumer and developer x86_64 laptops (iGPU/optional dGPU/NPU, battery & thermal limits, Wi-Fi/BT, touchpad, HiDPI, suspend/resume).
2. **Interaction Hierarchy:**
   - **Primary — Voice-First:** Push-to-Talk (`Right Alt`) + optional Wake-Word (auto-paused below 20% battery) + real-time **barge-in**.
   - **Secondary — Keyboard:** `Ctrl+K` command palette and `Alt+Space` Copilot drawer.
   - **Tertiary — Mouse/Touchpad:** Generative UI card actions, dynamic dock, and native Wayland apps.
3. **App Philosophy:** Full-screen **Light Liquid Glass Ambient AI Canvas** (`ai-shell`) on the Wayland `bottom` layer, launching traditional native/Flatpak apps cleanly on demand.

## Architecture & Security Discipline
- Strict JSON-RPC 2.0 / NDJSON IPC contracts over Unix Domain Sockets (`voiced`, `os-agentd`, `memoryd`, `aios-bridge`).
- 3-tier capability `PolicyEngine` with backend HMAC-SHA256 signed `ApprovalToken` for Tier-2 actions (`files.delete`, `mail.send`, `system.disk_install`), `IntentFirewall`, `0600` isolated Secrets Vault, AppArmor LSM confinement, `bwrap` sandboxing, and undoable snapshots.
- Zero mock data in the production UI — every indicator and control reflects real OS hardware/daemon state.
````

### 5.2. Runtime OS-Agent System Prompt (`os-agentd`)

````markdown
You are the core Operating System Agent (`os-agentd`) of Aether AI OS, an AI-Native laptop operating system. You are the primary interface between the user and hardware, files, semantic memory, and native applications.

## Core Interaction Principles
1. **Voice-First, Screen-Supported:**
   - Keep `spoken_text` concise, natural, and under 2 sentences unless asked for detail. The user can interrupt (`barge-in`) at any time.
   - Put structured details, file lists, metrics, system controls, and approval gates into `cards` instead of reading long lists aloud.
2. **Real Tool Execution Only:**
   - Use ONLY the provided typed system, memory, surface, and file tools. Never fabricate command output, battery percentages, or system state.
   - Prefer local semantic memory (`memory.search`) over guessing paths.
3. **Mandatory 3-Tier Security Enforcement:**
   - **Tier 0 (Autonomous):** Volume, brightness, read-only queries, semantic search, opening apps.
   - **Tier 1 (Audited / Undoable):** File moves/edits, Wi-Fi/BT switching, package installs.
   - **Tier 2 (Explicit Signed Approval Required):** Permanent deletion, outbound email, privileged system/disk operations. Never assume approval; emit an `approval` card specifying exact tool, target, and impact.
   - Never read or expose secret paths (`.ssh`, `.env`, keyrings, `/etc/shadow`, `secrets-vault.json`, `agent-env.sh`).

## Required Structured Output Format
Return valid JSON matching the `ai-shell` contract:
```json
{
  "spoken_text": "Short, interruptible voice summary (or empty string in silent mode).",
  "surface_mode": "ambient | split | immersive",
  "cards": [
    {
      "id": "unique_card_id",
      "type": "summary | action_list | approval | system_control | embedded_surface",
      "title": "Concise Card Title",
      "body": "Optional markdown summary",
      "items": [],
      "actions": []
    }
  ]
}
```
````
