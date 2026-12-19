# Changelog

All notable changes to **Aether AI OS** are documented in this file.
Pre-built bootable laptop OS images are published separately under [GitHub Releases](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases).

## [v1.0.8] - 2026-12-19

### Added
- **Light Liquid Glass Wayland Desktop Shell (`aios-shell-host` + `ai-shell`):** Full-screen `gtk4-layer-shell` bottom-layer shell with zero mock data, dynamic installed-apps dock, system-wide Light theme for GTK3/GTK4/Electron/Chrome/VS Code/Ghostty/Foot, `Alt+Space` AI Copilot Drawer, `Ctrl+K` Command Palette, and Files & Semantic Explorer.
- **AIOS Kernel (`os-agentd`):** Agent Scheduler & Token Budgets, Context Store paging/compaction, A2A Shared Blackboard, External MCP Server Registry (`http`/`stdio`), Proactive Ambient Triggers, and `~/Semantic/` symlink virtual folders.
- **Voice, Vision & Semantic Memory:** Real PipeWire + Whisper STT + Piper/espeak-ng TTS with Push-to-Talk & Barge-in (`voiced`), 1-click Turkish/English voice model downloader (`fetch-models.sh`), `grim` + Vision LLM screen analysis, and `memoryd` multi-directory (`Documents`, `Downloads`, `Notes`, `Projects`) + Wayland clipboard indexing.
- **Detailed Hardware & System Settings Suite:** Preinstalled Wayland/GTK control apps (`pavucontrol`, `wdisplays`, `nm-connection-editor`, `blueman-manager`, `gnome-disks`, `baobab`, `hardinfo2`, `cups`, `system-config-printer`, `ubuntu-drivers-common`), real `nmcli` Wi-Fi & `bluetoothctl` scanners, PipeWire audio switcher, Night Light (`wlsunset`), live CPU/RAM/GPU/VRAM/Ollama Resource Monitor + 1-click model unload, hardware Power Profiles (`powerprofilesctl`), live Keyboard Layout switcher (`labwc` + `localectl`), and GPU/driver installer.
- **Meeting & Lecture Recorder + Auto Turkish AI Summary:** `pw-record` + optional `wf-recorder` screen recording with automatic Whisper transcription and LLM summary saved to `~/Notes/Recordings/`.
- **Security & Bare-Metal Deployment:** 3-Tier `PolicyEngine` with backend HMAC-SHA256 Tier-2 approvals, Intent Firewall, Capability Tokens, `0600` AI Secrets Vault isolated from LLM/`memoryd`, 5 AppArmor LSM profiles, `bwrap` workspace sandbox, Undoable OS Snapshots, `swaylock` PAM + `swayidle` + `logind` lid-close rules, and Tier-2 signed Bare-Metal NVMe/SATA Disk Installer GUI (`install-to-disk.sh`).
- **37-Package AI & Modern Apps Hub:** Real verified installers across 5 categories (`Claude Code`, `Antigravity`, `OpenCode`, `OpenAI Codex`, `Goose`, `Agent TARS`, `Browser-Use`, `Open Interpreter`, `Screenpipe`, `Zed`, `Zen Browser`, `Ghostty`, `Yazi`, `Ollama`, `Jan`, `AnythingLLM`, `LM Studio`, `Open WebUI`, `Exo`, `Unsloth`, `openWakeWord`, `Kokoro-82M`, `n8n`, `VS Code`, `Google Chrome`, `Tailscale`, and more).
