# AI-Native Laptop OS (`ai-native-os`)

Ubuntu LTS Minimal çekirdeği üzerinde çalışan, klasik masaüstü metaforlarının (GNOME/KDE, X11, görev çubuğu, başlat menüsü, dosya gezgini) kaldırıldığı, **ses öncelikli + klavye/mouse destekli** ve isteğe bağlı **çerçevesiz gömülü geleneksel uygulama yüzeylerine** sahip AI-Native Laptop İşletim Sistemi çekirdeği.

## Teknoloji Yığını
- **Çekirdek Servisler (`L2/L3`):** Rust (Edition 2024, `tokio`, Unix Domain Sockets + JSON-RPC 2.0 / NDJSON)
- **Ambient UI Shell (`L4`):** TypeScript + React + Vite (Wayland `wlr-layer-shell` / Tauri uyumlu)
- **Compositor (`L1`):** `Niri` (MVP — çerçevesiz IPC kontrollü) → `Smithay` (Ürün)
- **OS Tabanı (`L0`):** Ubuntu LTS Minimal + HWE Kernel + PipeWire (WebRTC AEC + RNNoise) + Flatpak (`mkosi`)

## Monorepo Yapısı
- `schemas/` — JSON-RPC 2.0 IPC ve Generative UI Kart şemaları
- `crates/aios-protocol/` — Ortak tiplenmiş protokol, kart ve IPC çerçeveleme kütüphanesi
- `crates/aios-policy/` — 3 kademeli yetenek tabanlı güvenlik motoru, gizli yol kara listesi ve denetim günlüğü
- `services/voiced/` — Ses durum makinesi, Push-to-Talk, anlık Barge-in, pil duyarlı wake-word yönetimi
- `services/os-agentd/` — Hibrit 3 kademeli yönlendirici (Tier 0 deterministik + Tier 1/2 LLM), D-Bus/MCP araç köprüsü
- `services/memoryd/` — Yerel hibrit (anahtar kelime + TF-IDF vektör) semantik bellek ve indeksleyici
- `shell/ai-shell/` — Ambient AI Canvas, Generative UI kartları ve gömülü uygulama konak arayüzü
- `compositor/` — Çerçevesiz Wayland compositor yapılandırması ve yüzey kontrol betiği
- `os-build/` — `mkosi` Ubuntu Minimal imaj tarifi, `systemd --user` birimleri ve QEMU test betiği
- `docs/architecture.md` — Detaylı mimari doküman ve prompt kılavuzu

## Hızlı Doğrulama
```bash
cargo test --workspace
cd shell/ai-shell && npm install && npm run build
```
