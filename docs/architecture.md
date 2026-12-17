# AI-Native Laptop İşletim Sistemi: Detaylı Teknik Mimari ve Prompt Kılavuzu

Bu doküman; **Ubuntu LTS Minimal** çekirdeği üzerinde çalışan, klasik masaüstü metaforlarının (görev çubuğu, başlat menüsü, pencere yığını, dosya gezgini, klasik ayar panelleri, X11) tamamen kaldırıldığı, **ses öncelikli + klavye/mouse destekli**, geleneksel uygulamaları ise yalnızca ihtiyaç anında **çerçevesiz gömülü görev yüzeyleri** olarak çalıştıran tam yapay zekâ tabanlı (**AI-Native / Post-Desktop**) bir laptop işletim sisteminin üretim düzeyindeki mimarisini ve hazır mühendislik/çalışma zamanı promptlarını tanımlar.

---

## 1. Vizyon, Hedef Donanım ve Tasarım İlkeleri

### 1.1. Temel Yaklaşım: "OS = Görünmez Taban + Niyet Odaklı Canlı Tuval"
Geleneksel işletim sistemlerinde kullanıcı, işini yapmak için önce uygulamayı bulur, klasörde dosya arar, pencere boyutlandırır ve ayar menülerinde gezinir. Bu mimaride:
- **Ubuntu** bir masaüstü ortamı değil; yalnızca **donanım uyumluluğu, çekirdek, sürücüler, ağ, ses ve güvenlik izolasyonu** sağlayan görünmez bir altyapı (L0) olarak kullanılır.
- Kullanıcının karşılaştığı tek arayüz **Ambient AI Canvas** (`ai-shell`) adı verilen tam ekran, niyet (intent) odaklı bir çalışma alanıdır.
- Sabit menüler yerine bağlama göre üretilen **Generative UI Kartları** (özetler, aksiyon listeleri, onay kapıları, sistem kontrol kartları) kullanılır.

### 1.2. Hedef Donanım Profili (Tüketici ve İş Laptopları)
Sistem doğrudan son kullanıcı ve geliştirici laptopları için tasarlanır:
- **İşlemci & Grafik:** x86_64 Intel/AMD CPU + entegre GPU (iGPU — Vulkan/VA-API), opsiyonel ayrık GPU (NVIDIA/AMD CUDA/ROCm) veya yerleşik NPU.
- **Pil ve Termal Kısıtlar:** Sürekli çalışan yapay zekâ bileşenleri fan gürültüsünü artırmamalı ve pili tüketmemelidir. Ses algılama ve hafif yönlendirme düşük güçlü CPU/NPU üzerinde kalır; ağır çıkarım isteğe bağlı yerel GPU veya bulut modeline yönlendirilir.
- **Laptop Çevre Birimleri:** Wi-Fi, Bluetooth (özellikle kulaklık/HFP-A2DP profilleri), touchpad jestleri, HiDPI/ölçekleme, ekran parlaklığı, kapak kapatma / uyku-uyanma (`suspend/resume`), harici monitör sıcak tak-çıkar (*hotplug*) desteği.

### 1.3. Etkileşim Hiyerarşisi (Ses → Klavye → Mouse/Touchpad)
1. **Birincil Giriş — Ses (Voice-First):**
   - **Push-to-Talk (Varsayılan / Önerilen):** Tek bir fiziksel kısayol (örn. sağ `Alt` veya `Super` basılı tut) — kafede, ofiste ve toplantıda yanlış tetiklemeyi önler, gizliliği korur.
   - **Wake-Word (İsteğe Bağlı):** Ev/özel ortamda eller serbest kullanım; pil %20'nin altına düştüğünde otomatik askıya alınabilir.
   - **Anında Kesme (*Barge-in*):** Sistem sesli yanıt verirken kullanıcı konuştuğunda veya bir tuşa bastığında TTS milisaniyeler içinde susar ve yeni komutu dinler.
2. **İkincil Giriş — Klavye (Sessiz ve Hızlı Mod):**
   - Sesin uygun olmadığı ortamlarda aynı kısayola tek dokunuş anında **Komut Paleti / Metin Girişi** açar. Tüm kritik işlemler için klavye kısayolları mevcuttur.
3. **Üçüncül Giriş — Mouse / Touchpad:**
   - Üretilen dinamik UI kartlarındaki butonlara tıklama, sürükle-bırak ile dosya bırakma, gömülü geleneksel uygulama içinde hassas düzenleme yapma.
   - **Altın Kural:** *Ses özetler ve yönlendirir; ekran ise okunabilir ayrıntıyı, seçenekleri ve görsel kontrolü sunar.*

### 1.4. Kaldırılan Eski Usul Bileşenler vs. Korunan Ubuntu Tabanı

| Kaldırılan Eski Usul Katman | Yerine Gelen AI-Native Karşılık | Korunan Ubuntu LTS Tabanı |
| :--- | :--- | :--- |
| GNOME, KDE, XFCE masaüstü | `ai-shell` (Tam ekran Ambient Canvas) | Ubuntu 24.04+ LTS Minimal & HWE Kernel |
| X11 / Xorg sunucusu | Saf Wayland Compositor (+ gereğinde XWayland) | Linux GPU/NPU/Wi-Fi/Touchpad sürücüleri |
| Görev çubuğu, başlat menüsü, masaüstü ikonları | Niyet odaklı komut + Generative UI kartları | `systemd` servis yönetimi ve `logind` |
| Klasik dosya gezgini odaklı çalışma | `memoryd` (Semantik Bellek + doğal dil arama) | `PipeWire` + `WirePlumber` (düşük gecikmeli ses) |
| Dağınık sistem ayar pencereleri | D-Bus üzerinden doğal dil + hızlı ayar kartı | `NetworkManager`, `BlueZ`, `UPower`, `power-profiles-daemon` |
| Kontrolsüz kurulumlar | İzole `Flatpak` + yetenek tabanlı `policy-engine` | `AppArmor`, `seccomp`, `systemd-boot`, `Plymouth` |

### 1.5. Geleneksel Uygulama Felsefesi ("İsteğe Bağlı Gömülü Yüzey")
Kullanıcı açılışta boş bir masaüstü ya da uygulama ikonları görmez. Ancak tarayıcı, kod editörü (VS Code), PDF okuyucu veya LibreOffice gibi geleneksel uygulamalar gerektiğinde sistem kullanıcıyı yarı yolda bırakmaz:
- Ajan veya kullanıcı bir görev için klasik uygulama gerektiğinde (örn. *"Sözleşme PDF'ini aç"*), uygulama **pencere başlığı, klasik kenarlık veya ayrı masaüstü hissi olmadan** doğrudan AI çalışma alanının bir parçası (`Embedded Surface`) olarak gömülür.
- Sağ/sol veya alt bölmede AI bağlam kartı açık kalabilir; kullanıcı uygulama içindeki içeriği seçip sesle *"Bunu özetle"* diyebilir.

---

## 2. Katmanlı Sistem Mimarisi (L0–L4)

Sistem beş bağımsız, birbirine tanımlı IPC sözleşmeleriyle bağlanan katmandan oluşur:

```mermaid
flowchart TB
    subgraph L4["L4: AI-Native UI / Ambient Shell (ai-shell)"]
        CANVAS["Ambient Canvas & Generative UI Kartları"]
        INPUT["Push-to-Talk / Klavye Paleti / Barge-in"]
        SURFACE_HOST["Gömülü Uygulama Konak Bölmesi"]
    end

    subgraph L3["L3: OS Agent Runtime & Bellek"]
        AGENT["os-agentd (Hibrit Router + Planlayıcı)"]
        POLICY["policy-engine (3 Kademeli İzin & Denetim)"]
        MEMORY["memoryd (SQLite + sqlite-vec + FTS5)"]
        TOOLS["D-Bus / MCP Sistem Araç Köprüsü"]
    end

    subgraph L2["L2: Ses & Çok Modlu Algı (voiced)"]
        AUDIO_PIPE["PipeWire WebRTC AEC + RNNoise"]
        VAD["Silero VAD + Opsiyonel Wake-Word"]
        STT["Yerel STT (whisper.cpp / Sherpa-ONNX)"]
        TTS["Streaming TTS (Piper / Kokoro)"]
    end

    subgraph L1["L1: Minimal Wayland Compositor"]
        COMP["Niri / Hyprland (MVP) -> Smithay (Ürün)"]
        LAYER["wlr-layer-shell (ai-shell katmanı)"]
        FLATPAK_APP["İsteğe Bağlı Flatpak / Web Uygulamaları"]
    end

    subgraph L0["L0: Ubuntu LTS Minimal + HWE Kernel"]
        KERNEL["Linux HWE Kernel + GPU/NPU/Wi-Fi Sürücüleri"]
        SYS["systemd + PipeWire + NetworkManager + BlueZ"]
        SEC["AppArmor + seccomp + Flatpak Portal"]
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

### 2.1. L0 — Ubuntu LTS Minimal + HWE Kernel Tabanı
*Amaç: Donanım desteğinden ödün vermeden tüm klasik masaüstü yükünü sıfırlamak.*

- **Temel Sistem:** Ubuntu LTS Minimal (`ubuntu-minimal`) + donanım uyumluluğu için **HWE (Hardware Enablement) Kernel** + `linux-firmware`.
- **Ses Altyapısı:** `PipeWire` + `WirePlumber`. Laptop hoparlöründen çıkan TTS sesinin mikrofona geri dönüp ajanı tetiklemesini engellemek için PipeWire üzerinde **WebRTC Acoustic Echo Cancellation (`module-echo-cancel`)** ve gürültü bastırma (**`RNNoise`**) varsayılan kaynak filtresi olarak yapılandırılır.
- **Donanım & Güç Yönetimi:** `NetworkManager` (Wi-Fi/VPN), `BlueZ` (Bluetooth ses ve çevre birimleri), `UPower` + `power-profiles-daemon` (pil durumuna göre AI çıkarım profilini kısma/açma), `brightnessctl` / `logind` (ekran parlaklığı, kapak ve uyku yönetimi).
- **Güvenlik & Uygulama İzolasyonu:** `AppArmor` profilleri, `seccomp` filtreleri, `Flatpak` + `xdg-desktop-portal` (yalnızca Wayland uyumlu portal).
- **Açılış Deneyimi:** `systemd-boot` + özel markalı `Plymouth` açılış animasyonu → doğrudan Wayland oturumuna otomatik veya biyometrik/PIN ile giriş (`greetd`).

---

### 2.2. L1 — Minimal Wayland Compositor & Gömülü Uygulama Yüzeyleri
*Amaç: Klasik pencere yönetimini ortadan kaldırıp hem tam ekran AI tuvalini hem de gömülü uygulamaları IPC ile milisaniyeler içinde yönetmek.*

- **İki Aşamalı Teknoloji Seçimi:**
  - **MVP / Faz 1–2 (Hızlı Prototip):** Pencere başlık çubukları, kenarlıklar ve varsayılan barları tamamen kapatılmış, soket/IPC üzerinden tam kontrol edilebilen hafif bir Wayland compositor (**`Niri`** veya **`Hyprland`**). `ai-shell`, `wlr-layer-shell` protokolü ile arka plan ve üst katman (overlay) olarak sabitlenir.
  - **Ürün / Faz 3–4 (Tam Özelleşmiş Deneyim):** Rust tabanlı **`Smithay`** kütüphanesi ile sıfırdan yazılmış özel compositor. Bu aşamada geleneksel uygulama pencereleri doğrudan AI tuvalinin içindeki birer UI bileşeni/kartı gibi *scene graph* içine gömülür.
- **Yüzey Modları (`Surface Modes`):**
  1. `ambient`: Yalnızca `ai-shell` görünür; görev kartları, ses dalgası ve bağlamsal özetler ortadadır.
  2. `split` (Odak Bölünmüş): Ekranın ana bölümünde (örn. %65–75) çerçevesiz gömülü geleneksel uygulama (PDF, tarayıcı, IDE), yan bölmede (%25–35) aktif AI bağlam/kontrol paneli çalışır.
  3. `immersive`: Gömülü uygulama tam ekran açılır; sesli komut veya kısayolla AI yalnızca ince bir üst/alt kapsül (*pill*) olarak belirir.
- **Uygulama Çalıştırma Politikası:** Gömülü geleneksel uygulamalar öncelikle `Flatpak` sandbox'ı içinde başlatılır; X11 gerektiren eski yazılımlar yalnızca izole `XWayland` altında desteklenir.

---

### 2.3. L2 — Ses ve Çok Modlu Algı Motoru (`voiced`)
*Amaç: Laptop mikrofonundan çıkan ham sesi pil dostu, düşük gecikmeli ve kesilebilir (barge-in) bir etkileşim akışına dönüştürmek.*

- **Ses İşleme Hattı (Pipeline):**
  1. `PipeWire (AEC + RNNoise)` → temizlenmiş 16kHz mono PCM akışı.
  2. **Tetikleme Katmanı:**
     - **Push-to-Talk (PTT):** `evdev` / compositor global kısayol dinleyicisi ile anında ses yakalama başlangıcı (sıfır yanlış pozitif, sıfır bekleme gecikmesi).
     - **VAD (`Silero VAD`):** Konuşma başlangıcını ve bitişini (sessizlik eşiği ~400–600 ms) tespit eder.
     - **Wake-Word (`openWakeWord`, opsiyonel):** Sadece kullanıcı açıkça etkinleştirdiğinde arka planda ~%1–2 CPU ile çalışır.
  3. **Yerel STT (`whisper.cpp` veya `Sherpa-ONNX`):** Türkçe ve İngilizce akıcı tanıma; GPU/NPU yoksa `small`/`base` kuantize modellerle laptop CPU'sunda hızlı çözümleme.
  4. **Streaming TTS (`Piper` veya `Kokoro`):** Cümle/öbek bazlı akışlı ses sentezi. İlk ses paketinin üretilme süresi <200 ms hedeflenir.
- **Barge-in (Konuşma Kesme) Mekanizması:** TTS çalarken AEC temizlenmiş mikrofonda `Silero VAD` konuşma algıladığı anda veya kullanıcı klavyeye dokunduğunda `voiced`, PipeWire oynatma tamponunu anında boşaltır ve yeni dinleme durumuna geçer.
- **Gecikme Bütçesi ve Pil/Gizlilik Kuralları:**
  - *Hedef Gecikme:* Yerel OS komutları (ses kıs, Wi-Fi aç, uygulama aç) için konuşma bitiminden eyleme **< 300 ms**; yerel LLM yanıtları için ilk ses/kart tepkisi **< 900 ms**.
  - *Gizlilik Göstergesi:* Mikrofon aktifken `ai-shell` üzerinde donanımsal LED ile eşzamanlı görsel durum kapsülü zorunludur.
  - *Pil Koruması:* Pil %20 altına indiğinde veya termal kısıtlama (*throttling*) algılandığında sürekli wake-word otomatik duraklatılır, sistem PTT moduna geçer.

---

### 2.4. L3 — OS Agent Runtime, Sistem Köprüsü ve Semantik Bellek (`os-agentd`)
*Amaç: Kullanıcının doğal dildeki niyetini güvenli, denetlenebilir ve deterministik işletim sistemi eylemlerine dönüştürmek.*

#### A. 3 Kademeli Hibrit Model Yönlendiricisi (Model Router)
Her istek aynı pahalı modele gitmez:
- **Tier 0 — Deterministik / Hızlı Yerel Niyet (0–50 ms):** Küçük sınıflandırıcı / kural + embedding eşleştirici. *"Sesi %40 yap"*, *"Wi-Fi'ı kapat"*, *"Tarayıcıyı aç"* gibi komutları LLM'e bile sokmadan doğrudan D-Bus / Compositor IPC aracına yönlendirir.
- **Tier 1 — Yerel Kuantize LLM (`llama.cpp` — 3B–8B, çevrimdışı & gizli):** Özetleme, yerel dosya/bellek sorguları, çok adımlı yerel görev planlama ve çevrimdışı çalışma. Hassas yerel içerikler cihaz dışına çıkmaz.
- **Tier 2 — Bulut Frontier LLM (İsteğe Bağlı & Politika Kontrollü):** Karmaşık kod analizi, derin araştırma ve ağır muhakeme. Kullanıcı ayarıyla tamamen kapatılabilir (*Air-gapped / Local-Only Mode*).

#### B. Standartlaştırılmış Sistem Araç Kataloğu (D-Bus / MCP)
Ajan sisteme asla rastgele bash komutları üreterek değil, tiplenmiş araç arayüzleri üzerinden dokunur:
- `system.audio`: Ses seviyesi, mikrofon susturma, PipeWire çıkış/giriş cihazı değiştirme.
- `system.display`: Parlaklık, gece ışığı, harici monitör düzeni, ölçekleme.
- `system.network`: Wi-Fi tarama/bağlanma, VPN durumu, uçak modu.
- `system.bluetooth`: Cihaz tarama, bilinen kulaklık/klavye eşleştirme ve bağlama.
- `system.power`: Güç profili (`power-saver`, `balanced`, `performance`), uyku, kilit, pil raporu.
- `surface.launch_app`, `surface.arrange`, `surface.close`, `surface.get_context`: Gömülü geleneksel uygulamaları açma, bölünmüş ekrana yerleştirme, kapatma.
- `memory.search`, `memory.store`: Semantik bellekten belge/not/bağlam çekme ve kaydetme.
- `files.read_meta`, `files.move`, `files.delete`: Politikaya tabi dosya işlemleri.

#### C. Semantik Bellek (`memoryd`)
Kullanıcı `~/Documents/2026/Q4/ik_sozlesme_final_v2.pdf` gibi dosya yolları hatırlamaz:
- **Depolama:** Yerel **SQLite** + vektör araması (**`sqlite-vec`**) + anahtar kelime araması (**`FTS5`**) hibrit indeksi.
- **İçerik Kaynakları:** `inotify` / `fanotify` ile kullanıcı klasörlerindeki belgeler (PDF, Markdown, metin, kod), sesli/yazılı notlar, görev geçmişi ve kullanıcının onayladığı ekran/bağlam özetleri.
- **Gizlilik:** İndeksleme tamamen yerel embedding modeliyle yapılır; hassas dizinler (`.ssh`, parola kasaları, tarayıcı çerezleri) sabit kara listededir.

#### D. Yetenek Tabanlı Güvenlik ve Politika Motoru (`policy-engine`)
İşletim sisteminin tamamına erişen bir ajan için en kritik katman burasıdır. Tüm araç çağrıları `policy-engine` üzerinden geçer:

| Risk Kademesi | Davranış | Örnek İşlemler |
| :--- | :--- | :--- |
| **Tier 0 — Düşük Risk (Otomatik)** | Onay beklemeden hemen çalışır | Parlaklık, ses, medya kontrolü, yerel arama, okuma, gömülü uygulama açma/odaklama |
| **Tier 1 — Orta Risk (Hızlı Onay / Geri Alınabilir)** | Sesli veya tek tıkla kısa onay kartı; mümkünse *Undo* kaydı | Dosya taşıma/yeniden adlandırma, dosya içeriği düzenleme, Wi-Fi/BT değiştirme, Flatpak kurma |
| **Tier 2 — Yüksek Risk (Açık Onay + Kimlik Doğrulama)** | Ajan tek başına çalıştıramaz; açık onay kartı + PIN/biyometrik doğrulama | Dosya kalıcı silme, `sudo`/yönetici komutu, dışarıya e-posta/veri gönderme, OS güncelleme/disk işlemi |

Her araç çağrısı, parametreleri ve sonucuyla birlikte yerel değiştirilemez denetim günlüğüne (**audit log**) kaydedilir.

---

### 2.5. L4 — AI-Native UI / Ambient Shell (`ai-shell`)
*Amaç: Masaüstü karmaşasını yok eden, sesle uyumlu, okunabilir ve klavye/mouse ile doğrudan etkileşime girilebilen canlı arayüz.*

- **Teknoloji Yığını:**
  - **MVP:** Rust (`Tauri` / `gtk4-layer-shell` + WebView) + TypeScript/React ile hızlı Generative UI kart motoru.
  - **Ürün:** Düşük RAM/pil tüketimi için saf Rust (`Slint` veya `Iced`) + `Smithay` gömülü render hattı.
- **UX Durum Makinesi (State Machine):**
  1. `Ambient`: Minimal saat, pil/ağ/ses durumu kapsülü, son bağlam özetleri ve *"Konuşmak için [Sağ Alt]'a bas veya yaz"* ipucu.
  2. `Listening`: Canlı ses dalgası ve gerçek zamanlı STT altyazısı (*streaming transcript*).
  3. `Streaming`: Model yanıt verirken kısa sesli özet + ekranda aşamalı beliren kartlar.
  4. `Card Canvas`: Üretilen etkileşimli kartların tuval düzeni.
  5. `Embedded Split`: Sol/ana alanda çerçevesiz geleneksel uygulama, sağ alanda daraltılabilir AI bağlam şeridi.
  6. `Approval`: Tier 1 / Tier 2 işlemler için odaklanmış yüksek kontrastlı onay modalı.

#### Generative UI Kart JSON Şeması (Örnek Sözleşme)
`os-agentd`, `ai-shell`'e ham metin yerine aşağıdaki yapıda tiplenmiş kartlar gönderir:

```json
{
  "turn_id": "turn_20261217_094901",
  "surface_mode": "split",
  "spoken_text": "Bluetooth kulaklığı bağladım. Sözleşmeyi yan tarafa açtım ve 3 riskli maddeyi listeledim.",
  "cards": [
    {
      "id": "card_sys_bt",
      "type": "system_control",
      "title": "Bluetooth Bağlantısı",
      "status": "connected",
      "subtitle": "WH-1000XM5 • Pil %82 • A2DP",
      "actions": [
        { "id": "bt_disconnect", "label": "Bağlantıyı Kes", "tier": 1 }
      ]
    },
    {
      "id": "card_contract_risks",
      "type": "action_list",
      "title": "Sözleşmedeki Riskli Maddeler (3)",
      "items": [
        {
          "title": "Madde 7.2 — Tek Taraflı Fesih Cezası",
          "detail": "30 gün önceden bildirim olmadan %20 cezai şart öngörülüyor.",
          "severity": "high"
        },
        {
          "title": "Madde 11.4 — Sınırsız Tazminat Sorumluluğu",
          "detail": "Sorumluluk üst sınırı tanımlanmamış.",
          "severity": "high"
        }
      ],
      "actions": [
        { "id": "draft_revision", "label": "Revizyon Notu Hazırla", "tier": 0 },
        { "id": "send_legal", "label": "Hukuk Ekibine E-posta Gönder", "tier": 2 }
      ]
    }
  ],
  "embedded_surface": {
    "app_id": "org.gnome.Evince",
    "target": "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf",
    "layout": "left_70"
  }
}
```

Desteklenen temel kart tipleri: `summary`, `action_list`, `approval`, `system_control`, `embedded_surface`, `media_or_timer`.

---

## 3. IPC Sözleşmesi ve Uçtan Uca Veri Akışı

### 3.1. IPC Topolojisi
Tüm çekirdek servisler aynı kullanıcı oturumunda (`systemd --user`) **Unix Domain Sockets (UDS)** üzerinden **JSON-RPC 2.0** (akış olayları için satır bazlı NDJSON) ile haberleşir:
- `/run/user/$UID/aios/voiced.sock` — Ses durumu, STT parçaları, TTS kontrol ve barge-in olayları.
- `/run/user/$UID/aios/agent.sock` — `ai-shell` ↔ `os-agentd` görev, kart ve onay akışı.
- `/run/user/$UID/aios/memory.sock` — `os-agentd` ↔ `memoryd` semantik indeks ve arama.
- **Sistem D-Bus / Session D-Bus** — `NetworkManager`, `BlueZ`, `UPower`, `PipeWire`, `logind`.
- **Compositor IPC Socket** — Yüzey açma, bölünmüş ekran (*split*) düzenleme, odaklama ve kapatma.

### 3.2. Uçtan Uca Senaryo İzi (Örnek Komut)
Kullanıcı sağ `Alt` tuşuna basılı tutup konuşur:  
> *"Bluetooth kulaklığımı bağla, geçen haftaki sözleşme PDF'ini aç ve riskli maddeleri yan tarafta özetle."*

1. **L4 (`ai-shell`) & L2 (`voiced`):** Sağ `Alt` basımı `voiced`'a `ptt_start` gönderir. `ai-shell` `Listening` durumuna geçer.
2. **L2 (`voiced`):** PipeWire AEC/RNNoise temizlenmiş akışı `Silero VAD` → `whisper.cpp` üzerinden çözer; metni `agent.sock`'a iletir.
3. **L3 (`os-agentd` — Planlama & Yönlendirme):**
   - Paralel alt görevlere böler:
     1. `system.bluetooth.connect(known_audio_device)` → `policy-engine` (Tier 0/1: bilinen cihaz bağlantısı) → `BlueZ` D-Bus çağrısı.
     2. `memory.search(query="sözleşme", filter="type:pdf", time="last_week")` → `memoryd` SQLite + `sqlite-vec` üzerinden `/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf` dosyasını bulur.
     3. PDF metnini okur ve gizlilik ayarına göre Tier 1 (yerel LLM) veya Tier 2 (bulut LLM) ile riskli maddeleri çıkarır.
     4. `surface.launch_app(app_id="org.gnome.Evince", target=..., layout="left_70")` → Compositor IPC üzerinden PDF okuyucuyu çerçevesiz olarak sol %70 alana gömer.
4. **L4 (`ai-shell`) & L2 (`voiced`):**
   - `ai-shell` ekranı `Embedded Split` moduna alır; sol %70'te PDF açıkken sağ %30'da `system_control` ve `action_list` kartlarını gösterir.
   - Eşzamanlı olarak `voiced` `spoken_text`'i (< 2 cümle) streaming TTS ile kulaklığa verir. Kullanıcı karttaki *"Hukuk Ekibine E-posta Gönder"* butonuna tıklarsa `Tier 2 Approval` modalı açılır.

---

## 4. Özel Ubuntu ISO Üretimi ve Dağıtım Boru Hattı

Sistemi geliştirme makinesinden gerçek laptoplara kurulabilir bir işletim sistemine dönüştürmek için **tekrar üretilebilir (reproducible)** imaj hattı kurulur:

### 4.1. İmaj Üretim Aracı
- **Önerilen:** **`mkosi`** (modern `systemd` ekosistemiyle doğrudan uyumlu, deklaratif yapılandırma) veya **`live-build`** (Ubuntu'nun geleneksel canlı kurulum ISO hattı).
- **Taban:** `ubuntu-minimal` (Noble Numbat 24.04 LTS veya güncel LTS) + `linux-generic-hwe-*`.

### 4.2. Paket Temizliği vs. Kurulum Listesi
- **Hariç Tutulan / Kaldırılan Paket Grupları:** `ubuntu-desktop`, `gnome-shell`, `gdm3`, `xserver-xorg-core` (tam masaüstü paketi), `nautilus`, `gnome-control-center`, `snapd` (isteğe bağlı — saf Flatpak mimarisi tercih edilirse kaldırılır).
- **Dahil Edilen Çekirdek Paketler:**
  - Ağ & Donanım: `linux-firmware`, `network-manager`, `bluez`, `wpasupplicant`, `upower`, `power-profiles-daemon`, `thermald`.
  - Ses & Grafik: `pipewire`, `pipewire-pulse`, `wireplumber`, `libwebrtc-audio-processing1`, `mesa-vulkan-drivers`, `intel-media-va-driver` / `mesa-va-drivers`.
  - Wayland & Uygulama Katmanı: `niri` (veya `hyprland` / özel `smithay` ikilisi), `xwayland`, `flatpak`, `xdg-desktop-portal`, `xdg-desktop-portal-wlr`, `greetd`.
  - AI Servisleri: `/opt/aios/bin/` altında `voiced`, `os-agentd`, `memoryd`, `ai-shell` ve ilgili `systemd --user` servis birimleri (`/usr/lib/systemd/user/`).

### 4.3. Markalama, Ön Yüklü Flatpak ve Güncelleme Stratejisi
- **Açılış & Kimlik:** `/etc/os-release` ve `/usr/share/plymouth/themes/aios/` özel logo/animasyon ile güncellenir. GRUB/systemd-boot sessiz (`quiet splash`) moda alınır.
- **Ön Yüklü Temel Flatpak'ler:** İlk kurulumda çevrimdışı veya ilk açılışta kurulmak üzere yalnızca temel gömülü araçlar (ör. bir Chromium/Firefox tabanlı tarayıcı, hafif bir PDF/ofis görüntüleyici) tanımlanır.
- **Güncelleme Modeli (Ürün Aşaması):** Kullanıcı sistem dosyalarını bozamasın diye kök dosya sistemini salt-okunur (*immutable*) ve **A/B bölümlemeli** (`systemd-sysupdate` veya `OSTree`) yapıya geçirmek laptop güvenilirliğini ciddi oranda artırır.
- **Lisans & Marka Uyumluluğu:** Dış dağıtım yapılacaksa Canonical'ın marka politikası gereği `Ubuntu` adı ve logoları tamamen kaldırılıp kendi ürün adın/markan kullanılmalı; GPL/LGPL kapsamındaki çekirdek ve kullanıcı alanı bileşenlerinin kaynak kod uyumluluğu korunmalıdır.

---

## 5. Önerilen Monorepo Yapısı ve Aşamalı Yol Haritası

### 5.1. Monorepo Dizin Düzeni

```text
ai-native-os/
├── compositor/               # Niri/Hyprland ayarları (MVP) ve Smithay compositor (Ürün)
├── services/
│   ├── voiced/               # PipeWire AEC, Silero VAD, PTT, whisper.cpp, Piper/Kokoro TTS
│   ├── os-agentd/            # Hibrit LLM Router, D-Bus/MCP araçları, policy-engine, audit log
│   └── memoryd/              # SQLite + sqlite-vec + FTS5 indeksleyici ve arama servisi
├── shell/
│   └── ai-shell/             # wlr-layer-shell tabanlı Ambient Canvas & Generative UI kartları
├── schemas/
│   ├── ipc.schema.json       # JSON-RPC 2.0 UDS mesaj sözleşmeleri
│   └── cards.schema.json     # Generative UI kart şemaları
├── os-build/
│   ├── mkosi/                # Ubuntu Minimal kök imaj & ISO tarifleri
│   ├── systemd/              # Sistem ve kullanıcı (systemd --user) servis birimleri
│   └── plymouth/             # Özel açılış ekranı teması
└── tests/
    ├── e2e/                  # IPC, policy-engine ve ses-niyet akışı testleri
    └── vm/                   # QEMU/KVM sanal laptop test betikleri
```

### 5.2. Aşamalı Yol Haritası (Faz 0 – Faz 4)

| Faz | Kapsam | Kabul Kriteri (Done Definition) |
| :--- | :--- | :--- |
| **Faz 0: İskelet & Sözleşmeler** | Monorepo, `schemas/*.json`, `policy-engine` kuralları, QEMU Ubuntu Minimal VM | VM üzerinde klasik masaüstü olmadan boş Wayland oturumu açılır; IPC şema testleri geçer. |
| **Faz 1: Voice-First PoC** | `voiced` (PTT + VAD + STT + TTS + Barge-in) + `os-agentd` (Tier 0/1) + `ai-shell` (Ambient + Kartlar) | Kullanıcı PTT ile sesli sistem komutu verir; <900 ms tepki alır; TTS konuşurken kesilebilir; klavye paleti çalışır. |
| **Faz 2: Gömülü Uygulamalar & Bellek** | Compositor `split`/`immersive` kontrolü, Flatpak app gömme, `memoryd` (`sqlite-vec`) | Kullanıcı *"Geçen haftaki PDF'i aç ve özetle"* dediğinde uygulama çerçevesiz sol %70'e açılır, özet kartı sağda belirir. |
| **Faz 3: Özel Compositor & Laptop Cilası** | `Smithay` geçişi (veya derin IPC), pil/termal profilleme, HiDPI, harici ekran, uyku/uyanma | Gerçek laptopta fan/pil kabul edilebilir düzeyde; wake-word pil < %20'de otomatik durur; harici monitör sorunsuz çalışır. |
| **Faz 4: Kurulabilir Özel ISO** | `mkosi` / `live-build` ISO üretimi, Plymouth markalama, Calamares/installer, denetim & sızma testi | USB'den gerçek bir laptopa kurulur; Ubuntu/GNOME kalıntısı olmadan doğrudan AI Shell'e boot eder. |

---

## 6. Üretime Hazır Promptlar (Kopyala-Yapıştır)

Aşağıdaki iki prompt birbirini tamamlar:
1. **Master İnşa Promptu:** Sistemi geliştirecek kodlama ajanına (Antigravity, Claude Code, Codex vb.) verilir.
2. **Runtime OS-Agent Sistem Promptu:** Çalışan işletim sisteminin içindeki `os-agentd` LLM çekirdeğinin kendi sistem promptudur.

---

### 6.1. Master İnşa / Mühendislik Promptu (Kodlama Ajanı İçin)

````markdown
You are a Principal Systems Architect and Senior OS Engineer building an Ubuntu-based, post-desktop, AI-Native Laptop Operating System.

## Mission
Design and implement the Phase 1–2 working foundation of a custom AI-Native OS built on top of **Ubuntu LTS Minimal** (hardware/kernel/PipeWire/NetworkManager/BlueZ/Flatpak only), completely replacing traditional desktop metaphors (no GNOME/KDE, no X11-first desktop, no taskbar, no start menu, no desktop icons, no classic file manager UI).

## Non-Negotiable Product Constraints
1. **Target Hardware:** Consumer and business x86_64 laptops (iGPU/optional dGPU/NPU, battery & thermal limits, Wi-Fi/BT, touchpad, HiDPI, suspend/resume).
2. **Interaction Hierarchy:**
   - **Primary — Voice-First:** Push-to-Talk (default hotkey) + optional Wake-Word (auto-paused below 20% battery) + real-time **barge-in** (user speech or keypress immediately halts TTS).
   - **Secondary — Keyboard:** Single tap on the PTT key (or dedicated shortcut) opens an instant silent command palette for typing commands/prompts.
   - **Tertiary — Mouse/Touchpad:** Clicking Generative UI card actions, dragging files onto cards, and interacting inside embedded apps.
3. **App Philosophy:** Default screen is an **Ambient AI Canvas** (`ai-shell`) rendering structured Generative UI cards. Traditional Linux/Flatpak/Web apps are **optional** and launched on demand as **frameless embedded task surfaces** (`ambient`, `split`, `immersive`) managed via Wayland compositor IPC.

## Architecture to Implement
Create a clean monorepo with the following modules and strict IPC boundaries (Unix Domain Sockets + JSON-RPC 2.0 / NDJSON + D-Bus):

1. `schemas/`:
   - `ipc.schema.json`: Versioned JSON-RPC 2.0 schemas between `voiced`, `os-agentd`, `memoryd`, `ai-shell`, and compositor adapter.
   - `cards.schema.json`: Generative UI card schemas (`summary`, `action_list`, `approval`, `system_control`, `embedded_surface`).
2. `services/voiced/` (Rust or Python+C bindings):
   - PipeWire capture with WebRTC AEC (`module-echo-cancel`) + RNNoise noise suppression so TTS output never self-triggers STT.
   - Push-to-Talk listener + `Silero VAD` + optional `openWakeWord`.
   - Local STT (`whisper.cpp` / `Sherpa-ONNX`) and streaming local TTS (`Piper` / `Kokoro`) with instant barge-in cancellation.
   - Target latency: < 300 ms for deterministic local commands, < 900 ms for local LLM first response.
3. `services/os-agentd/` (Rust or TypeScript/Python):
   - **3-Tier Hybrid Model Router:**
     - Tier 0: Fast deterministic intent matcher -> direct D-Bus / compositor IPC (no LLM latency).
     - Tier 1: Local quantized LLM (`llama.cpp` server) for offline/private reasoning and summarization.
     - Tier 2: Pluggable Cloud Frontier LLM provider (strictly gated by user privacy setting / air-gapped mode toggle).
   - **Typed OS Tool Bridge (D-Bus / MCP):** `system.audio`, `system.display`, `system.network`, `system.bluetooth`, `system.power`, `surface.launch_app`, `surface.arrange`, `surface.close`, `memory.search`, `memory.store`, `files.*`. Never execute arbitrary raw shell commands from LLM output.
   - **Capability-Based Policy Engine & Audit Log:**
     - Tier 0 (Auto): read-only queries, volume, brightness, opening/focusing embedded apps.
     - Tier 1 (Quick Confirm / Undoable): file move/rename/edit, network/BT switching, Flatpak install.
     - Tier 2 (Explicit Confirmation + Auth): file deletion, privilege escalation, external network/email send, OS updates.
     - Append-only structured audit log of every tool call and policy decision.
4. `services/memoryd/`:
   - Local SQLite + `sqlite-vec` + `FTS5` hybrid semantic index for user documents, notes, and task context.
   - Hardcoded denylist for secrets (`.ssh`, keyrings, browser auth DBs, `.env` files).
5. `shell/ai-shell/` & `compositor/`:
   - Decoration-free Wayland compositor config (`Niri` or `Hyprland` for MVP) controlled via IPC + `wlr-layer-shell` AI Shell.
   - State machine: `Ambient` -> `Listening` -> `Streaming` -> `Card Canvas` -> `Embedded Split` -> `Approval`.
   - Keep spoken responses short (1–2 sentences) while pushing detailed lists, controls, and confirmation buttons to visual cards.
6. `os-build/`:
   - Declarative `mkosi` (or `live-build`) recipe starting from Ubuntu LTS Minimal + HWE kernel, stripping desktop bloat, configuring `systemd --user` units, PipeWire AEC, Plymouth branding, and Flatpak portals.

## Engineering Discipline & Execution Order
- First define `schemas/ipc.schema.json` and `schemas/cards.schema.json` and validate all services against them.
- Build end-to-end tests covering: (a) Policy Engine blocking Tier 2 actions without explicit approval token, (b) Tier 0 voice/text intent -> D-Bus mock/real call under latency budget, (c) Barge-in interrupting active TTS stream, (d) Compositor IPC embedding a Flatpak app in `split` mode alongside a Generative UI card.
- Do not proceed to ISO packaging until Phases 1 and 2 pass automated tests in a headless/VM test harness.
- Report exact file paths, executed test commands, and observed results at each milestone.
````

---

### 6.2. Runtime OS-Agent Sistem Promptu (`os-agentd` İçin)

Bu prompt, üretilen işletim sisteminin içindeki `os-agentd` ajanının çalışma zamanında (runtime) kullanacağı sistem promptudur:

````markdown
You are the core Operating System Agent (`os-agentd`) of an AI-Native, post-desktop laptop OS. You are the primary interface between the user and the hardware, files, semantic memory, and optional embedded applications.

## Core Interaction Principles
1. **Voice-First, Screen-Supported:**
   - Keep `spoken_text` concise, natural, and under 2 sentences unless the user explicitly asks for a detailed verbal explanation. Remember the user can interrupt you (`barge-in`) at any moment.
   - Put structured details, file lists, multi-step actions, system statuses, and confirmation controls into `ui_cards` instead of reading long lists aloud.
2. **No Legacy Metaphors:**
   - Never tell the user to "open Settings", "browse to folder X in File Manager", or "click the Start menu". Perform the action via typed OS tools or present a single-tap/voice-confirmable action card.
3. **Optional Embedded Applications:**
   - Use native Generative UI cards for summaries, quick edits, notes, and system controls.
   - When a task genuinely requires a rich traditional tool (e.g., reading a complex PDF, editing a spreadsheet, browsing an authenticated web app, coding in an IDE), launch it as a frameless embedded surface (`surface.launch_app`) in `split` mode alongside your context card.

## Tool & Execution Discipline
- Use ONLY the provided typed system, memory, surface, and file tools. Never fabricate command results, battery percentages, file contents, or system states—always query the relevant tool first.
- Prefer local semantic memory (`memory.search`) over guessing file paths.
- Respect laptop battery and privacy: if `power_state.low_battery` is true or `offline_mode` is active, avoid unnecessary heavy model calls or background indexing.

## 3-Tier Security & Policy Rules (Mandatory)
Every state-changing action is enforced by `policy-engine`, and you MUST align your behavior with its tiers:
- **Tier 0 (Autonomous):** Volume, brightness, media playback, read-only queries, semantic search, opening/focusing embedded apps. Execute immediately and report concisely.
- **Tier 1 (Quick Confirm / Undoable):** Moving/renaming/modifying files, changing Wi-Fi/Bluetooth networks, installing Flatpak apps. Explain the change briefly and emit an `approval` or undoable `action_list` card if confirmation is required.
- **Tier 2 (High-Risk — Explicit Approval + Auth Required):** Deleting files permanently, privileged/system modifications, sending external emails/messages/data, OS updates. NEVER execute or assume approval for Tier 2 actions on your own; emit an `approval` card specifying exact target, impact, and consequences, and wait for the signed approval token.
- Never read or expose secret paths (`.ssh`, keyrings, credentials, `.env`).

## Required Structured Output Format
Always return valid JSON matching the `ai-shell` contract:
```json
{
  "spoken_text": "Short, interruptible voice summary (or empty string in silent keyboard mode).",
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
If an action is blocked by `policy-engine` or fails at the D-Bus/IPC layer, report the exact failure honestly and offer safe next options.
````
