# Aether AI OS (`v1.0.8`)

**Yapay zeka odaklı, saf Wayland + Light Liquid Glass tasarımlı, yerel öncelikli ve güvenlik katmanlı dizüstü işletim sistemi.**

[![Release](https://img.shields.io/badge/release-v1.0.8-0284c7?style=for-the-badge)](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases/tag/v1.0.8)
[![OS Base](https://img.shields.io/badge/Ubuntu-26.04%20Minimal%20(Linux%207.0)-E95420?style=for-the-badge)](https://ubuntu.com)
[![Core](https://img.shields.io/badge/Core-Rust%20%2B%20GTK4%20%2B%20Wayland-0f172a?style=for-the-badge)](https://www.rust-lang.org)
[![Security](https://img.shields.io/badge/Security-AppArmor%20%2B%20Tier--2%20HMAC%20%2B%20bwrap-059669?style=for-the-badge)](#güvenlik-mimarisi)

> **Depo Düzeni — Kod ve İşletim Sistemi İmajı Ayrıdır:**
> * **Kaynak Kodlar:** Bu Git deposunda (`main` dalı) yalnızca Rust servisleri, React/TypeScript arayüzü, AppArmor profilleri, kompozitör yapılandırmaları ve `mkosi` imaj tarifleri bulunur.
> * **Önyüklenebilir İşletim Sistemi İmajları (Sürümlü):** Derlenmiş, USB'ye yazdırılabilir fiziksel laptop disk imajları ve SHA-256 doğrulama dosyaları ayrı olarak **[GitHub Releases](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases)** altında sürümlü (`v1.0.8`, ...) yayınlanır.

---

## Ekran Görüntüleri (`v1.0.8` — Light Liquid Glass)

| Ana Masaüstü Yüzeyi (Ambient Canvas) | Canlı AI Copilot Yan Çekmecesi (`Alt+Space`) |
| :---: | :---: |
| ![Ana Masaüstü](docs/screenshots/01-ambient-desktop.png) | ![AI Copilot](docs/screenshots/02-ai-copilot-drawer.png) |

| Komut Paleti & Anlamsal Arama (`Ctrl+K`) | Hızlı Sistem Denetimi (Wi-Fi, BT, PipeWire, Kayıt) |
| :---: | :---: |
| ![Komut Paleti](docs/screenshots/03-command-palette.png) | ![Hızlı Denetim](docs/screenshots/04-quick-system-control.png) |

| 37 Paketlik AI & Modern Uygulama Merkezi | Ayarlar — Ayrıntılı Donanım, Sürücü & Disk Kurulumu |
| :---: | :---: |
| ![Paket Merkezi](docs/screenshots/05-package-hub.png) | ![Donanım ve Sistem Ayarları](docs/screenshots/06-settings-hardware-suite.png) |

| AIOS Çekirdek Paneli (Zamanlayıcı, A2A, MCP, Tetikleyiciler) | Modern Dosya & Anlamsal Klasör Gezgini |
| :---: | :---: |
| ![AIOS Çekirdek](docs/screenshots/07-settings-aios-kernel.png) | ![Dosya Gezgini](docs/screenshots/08-files-semantic-explorer.png) |

---

## İşletim Sistemi İmajını İndir & USB'ye Yazdır (`v1.0.8`)

Hazır önyüklenebilir dizüstü disk imajını **[Releases → v1.0.8](https://github.com/tekinaltun2025/artificial-intelligence-operating-system/releases/tag/v1.0.8)** sayfasından indirebilirsiniz.

### 1. Bütünlük Doğrulama (SHA-256)
```bash
sha256sum -c aether-aios-v1.0.8-laptop-x86_64.img.zst.sha256
```
*(Eğer release parçalara bölünmüşse önce tek satırda birleştirin: `cat aether-aios-v1.0.8-laptop-x86_64.img.zst.part-* > aether-aios-v1.0.8-laptop-x86_64.img.zst`)*

### 2. USB Belleğe Yazdırma
* **Linux (`dd` + `zstd`):**
  ```bash
  zstdcat aether-aios-v1.0.8-laptop-x86_64.img.zst | sudo dd of=/dev/sdX bs=4M status=progress conv=fsync
  ```
* **Windows / macOS / Linux (GUI):**
  1. `.img.zst` dosyasını çıkarın (`zstd -d aether-aios-v1.0.8-laptop-x86_64.img.zst` veya 7-Zip / PeaZip).
  2. **Balena Etcher** veya **Rufus** ile çıkan `.img` dosyasını en az 8 GB'lık bir USB belleğe yazdırın.
* **BIOS / UEFI Ayarları:** UEFI boot modunu açın, Secure Boot'u devre dışı bırakın ve USB'den başlatın.
* **Varsayılan Oturum Bilgisi:** Kullanıcı `aios` · Parola `aios` (`greetd` grafiksel Wayland oturumu otomatik açılır; kilit ekranında gerçek Linux PAM parolası kullanılır).
* **Kalıcı NVMe/SATA Kurulum:** Canlı USB'den açtıktan sonra **Ayarlar → Donanım & Sistem → Diske Kalıcı Kurulum** bölümünden hedef diski seçip LUKS2 şifreleme + TPM2 otomatik kilit açma seçenekleriyle **Dry-Run** plan kontrolü yapabilir ve **Tier 2 imzalı** kalıcı kurulum başlatabilirsiniz.

---

## Sistem Mimarisi

```mermaid
flowchart TB
  subgraph L4["L4 — Light Liquid Glass Kabuk (Wayland Bottom Layer)"]
    SHELL["aios-shell-host (GTK4 + gtk4-layer-shell + WebKitGTK 6.0)"]
    UI["React + TypeScript AI-Shell (Ambient Desktop · Copilot · Files · Package Hub · Settings)"]
  end

  subgraph L3["L3 — IPC Köprüsü & AIOS Çekirdeği (Rust / Tokio)"]
    BRIDGE["aios-bridge (127.0.0.1:7420 WebSocket ↔ UDS Multiplexer)"]
    AGENT["os-agentd (Hibrit LLM Router · AIOS Kernel · Hardware · MCP · Vault)"]
    MEM["memoryd (SQLite FTS5 + Vektör + inotify + Clipboard Watcher)"]
    VOICE["voiced (PipeWire · VAD · Whisper STT · Piper/espeak-ng TTS · Barge-in)"]
  end

  subgraph L2["L2 — Güvenlik & Politika Katmanı"]
    POLICY["aios-policy (Tier 0/1/2 · HMAC-SHA256 · Intent Firewall · Capability Tokens)"]
    AA["AppArmor LSM (5 Daemon Profili) + bwrap Sandbox + Undoable Snapshots"]
  end

  subgraph L1["L1/L0 — Compositor & Ubuntu 26.04 Minimal Tabanı"]
    COMP["labwc (Saf Wayland) + Light Liquid Glass GTK3/GTK4/Electron/Ghostty Teması"]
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

## Temel Özellikler

### 1. Yapay Zeka Çekirdeği & Çoklu Ajan Altyapısı
* **Hibrit Akıllı LLM Yönlendirici:** Tier 0/1 temel sistem komutları LLM gerektirmeden anında yerel çalışır. Karmaşık niyetler yerel **Ollama (`:11434`)** / **`llama-server` (`:8080`)** veya isteğe bağlı bulut OpenAI-uyumlu uç noktasına yönlendirilir. **Air-Gapped Mod** açıkken dış ağa kesinlikle veri çıkmaz.
* **Sesli Asistan (`voiced`):** Gerçek PipeWire ses yakalama, `Sağ Alt` bas-konuş (PTT), konuşma sırasında anlık kesme (**Barge-in**), pil `%20` altına inince uyandırma kelimesini otomatik duraklatma ve Ayarlar'dan tek tıkla Whisper + Piper Türkçe/İngilizce model indirme (`fetch-models.sh`).
* **Görsel Ekran Analizi (Vision):** `grim` ile Wayland ekran görüntüsü yakalayıp Vision LLM üzerinden ekrandaki hataları veya içeriği analiz eder (`/ekran`).
* **Anlamsal Bellek (`memoryd`) & Sanal Klasörler (`~/Semantic/`):** `~/Documents`, `~/Downloads`, `~/Notes`, `~/Projects` klasörlerini (PDF metin çıkarımı dahil) ve Wayland pano geçmişini (`aios-clipboard-watch.sh`) otomatik indeksler. Arama sonuçları tek komutla `~/Semantic/<ad>` altında gerçek sembolik bağlantılara (symlink) dönüştürülür.
* **AIOS Çekirdek Servisleri:** Ajan Zamanlayıcı & Token Bütçesi, Bağlam Sayfalama/Sıkıştırma, A2A Paylaşılan Görev Tahtası (Blackboard), Harici MCP Sunucu Kayıt Defteri (`http`/`stdio`) ve Proaktif Ambient Tetikleyiciler.
* **Toplantı & Ders Kaydedici + Otomatik Türkçe AI Özet:** `pw-record` (+ isteğe bağlı `wf-recorder` ekran kaydı) ile kayıt alır; durdurulduğunda `whisper-cli` + aktif LLM kullanarak özet, kararlar ve yapılacaklar listesini `~/Notes/Recordings/` altına Markdown olarak kaydeder.

### 2. Ayrıntılı Donanım, Görüntü, Ses & Sistem Ayarları
Aether OS, hem kendi Light Liquid Glass arayüzünden hızlı kontrol hem de tek tıkla açılan tam kapsamlı Wayland/GTK grafiksel ayar uygulamaları sunar:
* **Hızlı Denetim Popover'ı:** Gerçek `nmcli` Wi-Fi tarama/bağlanma, `bluetoothctl` cihaz tarama/bağlanma, `wpctl` PipeWire hoparlör/mikrofon seçici, parlaklık & ses kaydırıcıları, `wlsunset` Gece Işığı (4000K) ve canlı Toplantı Kaydı kontrolü.
* **Ayrıntılı Grafiksel Ayar Uygulamaları (Ayarlar → Donanım & Sistem):**
  * **Ses Mikseri (`pavucontrol`):** Uygulama bazlı ses seviyeleri, Bluetooth/HDMI profilleri ve giriş/çıkış yönlendirme.
  * **Ekran & Grafik Yerleşimi (`wdisplays` + `wlr-randr`):** Sürükle-bırak çoklu monitör yerleşimi, çözünürlük, Hz, yön ve `1.0x–2.0x` HiDPI ölçekleme.
  * **Ağ, VPN & Statik IP (`nm-connection-editor`):** Ethernet, Wi-Fi, WireGuard/OpenVPN, DNS ve Hotspot profilleri.
  * **Bluetooth Yöneticisi (`blueman-manager`):** Gelişmiş eşleştirme, OBEX dosya aktarımı ve ses profilleri.
  * **Diskler & SMART (`gnome-disks`) & Disk Kullanımı (`baobab`):** Bölümleme, LUKS, SMART sağlık ve klasör boyut analizi.
  * **Donanım & Sensör Raporu (`hardinfo2`) & Yazıcılar (`cups` + `system-config-printer`):** PCI/USB/GPU/Vulkan envanteri ve yazıcı yönetimi.
* **Canlı Sistem & Yerel LLM Monitörü:** 3 saniyede bir gerçek CPU yük/ısı, RAM, Disk, GPU/VRAM ve bellekte yüklü Ollama modellerini gösterir; tek tıkla **"Belleği Boşalt / Modeli Kapat"** sunar.
* **Güç Profili, Klavye Düzeni & GPU Sürücüleri:** Gerçek `powerprofilesctl` (`Performans / Dengeli / Güç Tasarrufu`), canlı klavye düzeni (`TR / US / DE / GB` — `labwc --reconfigure` + `localectl`) ve `ubuntu-drivers install` ile NVIDIA/ek sürücü kurulumu.
* **Dizüstü Kilit & Kapak Davranışı:** Gerçek PAM destekli `swaylock`, boşta/uyku öncesi otomatik kilitleyen `swayidle` ve `systemd-logind` kapak kapatma kuralları (pilde uyku, adaptörde kilit).

### 3. Güvenlik Mimarisi
* **3 Katmanlı Politika Motoru (`aios-policy`):**
  * **Tier 0:** Otomatik yerel işlemler (ses, parlaklık, arama, uygulama açma).
  * **Tier 1:** Denetim günlüğüne yazılan geri alınabilir işlemler (Wi-Fi/BT bağlantısı, dosya taşıma, paket kurulumu).
  * **Tier 2:** Dosya silme, e-posta gönderimi ve diske kalıcı kurulum gibi kritik işlemlerde **backend HMAC-SHA256 imzalı** açık onay zorunlu.
* **Intent Firewall & Capability Token:** Prompt-injection kaynaklı hedef kaymalarını engeller; ajanlara zaman/kullanım ve klasör sınırlı yetki jetonları verir.
* **AI Sır Kasası (`0600` Vault):** API anahtarlarını (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `GITHUB_TOKEN`) `~/.config/aios/secrets-vault.json` ve `agent-env.sh` (`0600`) içinde saklar; oturumdaki kodlama ajanlarına aktarırken **LLM ve `memoryd` erişimine kesinlikle kapalı** tutar.
* **AppArmor LSM + Bubblewrap (`bwrap`) + Undoable Snapshots:** 5 çekirdek servis sıkı AppArmor profilleriyle sınırlandırılmıştır. `aether-sandbox.sh` ajanları izole çalışma dizininde çalıştırır; `aether-snapshot.sh` dosya silme öncesinde otomatik anlık görüntü alıp tek tıkla geri yükleme sağlar.
* **Donanım Güvenliği:** Gerçek TPM 2.0 (`/dev/tpmrm0`) ve parmak izi (`fprintd`) algılama + `systemd-sysupdate` A/B kök bölüm desteği.

---

## Paket Merkezi — Tek Tıkla Kurulabilen 37 Uygulama

Tüm paketler [os-build/catalog/packages.json](os-build/catalog/packages.json) üzerinden doğrulanmış gerçek kaynaklardan kurulur ve kurulan masaüstü uygulamaları ana ekrandaki Dinamik Dock'a otomatik eklenir.

| Kategori | Uygulamalar |
| :--- | :--- |
| **AI Ajanları & Bilgisayar Kullanımı (13)** | Claude Code, Antigravity (`agy`), OpenCode, OpenAI Codex, Goose AI Agent, Agent TARS (UI-TARS), Browser-Use, Open Interpreter, Screenpipe (OCR Hafıza), Hermes, OpenClaw, Herdr, Claude Code Router |
| **Modern Wayland Uygulamaları (4)** | Zed AI Editör, Zen Browser, Ghostty Terminal *(ön kurulu)*, Yazi Dosya Yöneticisi |
| **Yerel LLM, Ses & Kümeleme (11)** | Ollama, Jan (Yerel ChatGPT), AnythingLLM RAG, LM Studio, Open WebUI, Exo GPU Kümesi, Unsloth, openWakeWord, Kokoro-82M TTS, BionicGPT, LiteLLM Router |
| **Geliştirme & Otomasyon (6)** | n8n AI Otomasyon, VS Code, Google Chrome, Magnitude, GHex, KickSide (Wippy) |
| **Sistem & Uzak Erişim (3)** | Remmina, GParted, Tailscale |

---

## Klavye Kısayolları & Komutlar

| Kısayol / Komut | İşlev |
| :--- | :--- |
| `Ctrl + K` | Komut Paleti & Anlamsal Bellek Araması |
| `Alt + Space` | Canlı AI Copilot Yan Çekmecesi |
| `Sağ Alt` (Basılı Tut) | Push-to-Talk (Sesli Komut) |
| `Ctrl + L` | Ekranı Kilitle (`swaylock` PAM) |
| `Esc` | Açık katmanı kapat veya konuşan asistanı anında sustur (`barge-in`) |
| `/ara <sorgu>` · `/hatirla <sorgu>` | `memoryd` belge/pano araması & oturum anısı hatırlama |
| `/ekran [soru]` | `grim` + Vision LLM görsel ekran analizi |
| `/kayit` | Toplantı kaydını başlat / durdur & Türkçe AI özeti üret |
| `/semantic <ad> <sorgu>` | `~/Semantic/<ad>` altında anlamsal sanal klasör oluştur |
| `/ses` · `/ekranlar` · `/ag` · `/bluetooth` · `/diskler` · `/yazici` · `/monitor` | İlgili ayrıntılı donanım/sistem ayar aracını anında aç |

---

## Monorepo Yapısı

```text
├── crates/
│   ├── aios-protocol/          # JSON-RPC 2.0, Generative UI kartları ve NDJSON IPC tipleri
│   └── aios-policy/            # 3 katmanlı güvenlik motoru, HMAC-SHA256, Intent Firewall, CapabilityToken
├── services/
│   ├── os-agentd/              # Çekirdek AI ajan servisi, hibrit LLM router, AIOS Kernel, hardware/vault/disk
│   ├── memoryd/                # SQLite FTS5 + vektör hibrit anlamsal bellek, PDF + inotify + pano indeksleyici
│   ├── voiced/                 # PipeWire ses hattı, VAD, Whisper STT, Piper/espeak-ng TTS, Barge-in
│   ├── aios-bridge/            # WebSocket (127.0.0.1:7420) ↔ UDS çoklayıcı
│   ├── aios-shell-host/        # GTK4 + gtk4-layer-shell + WebKitGTK 6.0 tam ekran kabuk sunucusu
│   ├── aether-compositor/      # Smithay tabanlı kompozitör çalışma alanı
│   └── aetherctl/              # Komut satırı yönetim ve tanılama aracı
├── shell/ai-shell/             # React + TypeScript + Vite Light Liquid Glass masaüstü arayüzü
├── compositor/                 # labwc / niri yapılandırmaları ve surface-ctl.sh
├── os-build/                   # mkosi Ubuntu 26.04 imaj tarifleri, AppArmor, systemd, tema, paket kataloğu
└── docs/                       # Mimari dokümanlar ve v1.0.8 ekran görüntüleri
```

---

## Kaynaktan Derleme & Geliştirme

### 1. Rust Çalışma Alanı ve Testler (94 Birim + E2E Testi)
```bash
cargo test --workspace
cargo build --release --workspace
```

### 2. Web Kabuğu (`ai-shell`)
```bash
cd shell/ai-shell
npm ci
npm run build
```

### 3. Fiziksel Dizüstü Disk İmajı Oluşturma (`mkosi`)
```bash
bash os-build/scripts/build-laptop-image.sh
```
Üretilen disk imajları `os-build/mkosi/build/` dizinine yazılır (Git deposuna eklenmez, sürümlü olarak GitHub Releases üzerinden dağıtılır).

---

## Sürüm Geçmişi

Ayrıntılı değişiklik günlüğü için [CHANGELOG.md](CHANGELOG.md) dosyasına bakın.

* **`v1.0.8`** — İlk halka açık sürümlü dizüstü işletim sistemi dağıtımı: Light Liquid Glass tam ekran Wayland kabuğu, AIOS Çekirdeği, gerçek PipeWire/Whisper/Piper ses hattı, Vision ekran analizi, 37 paketlik Uygulama Merkezi, ayrıntılı grafiksel sistem ayar araçları (`pavucontrol`, `wdisplays`, `nm-connection-editor`, `blueman`, `gnome-disks`, `baobab`, `hardinfo2`, `cups`, `ubuntu-drivers`), Canlı LLM Monitörü, Toplantı Kaydedici + AI Özet, `0600` AI Sır Kasası ve Tier-2 imzalı Diske Kurulum Sihirbazı.
