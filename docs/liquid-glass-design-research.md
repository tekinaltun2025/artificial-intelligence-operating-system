# Liquid Glass OS GUI Tasarım Araştırması ve Aether AI OS (`ai-shell`) Uygulama Rehberi

> **Amaç:** Bu doküman, post-desktop AI-Native işletim sistemimiz **Aether AI OS** (`ai-shell` — GTK4 + `gtk4-layer-shell` + WebKitGTK + Niri Wayland) için Apple'ın **Liquid Glass** tasarım dilini, optik/fiziksel ilkelerini, erişilebilirlik ile dizüstü bilgisayar pil/GPU kısıtlarını ve somut CSS/SVG/bileşen mimarisini tanımlar.

---

## 1. Liquid Glass Nedir? (Klasik Glassmorphism'den Farkı)

2020 sonrası arayüzlerde yaygınlaşan klasik **Glassmorphism**, yalnızca statik bir `backdrop-filter: blur()` ve yarı saydam beyaz/koyu kenarlık (`rgba(...)` + `1px solid`) birleşiminden ibaretti. Apple'ın **WWDC 2025** ile tanıttığı **Liquid Glass** ise düz tasarımdan (flat design) sonraki en büyük sistem paradigması olarak kullanıcı arayüzü katmanlarını statik vektör kutular yerine **gerçek zamanlı optik bir meta-materyal** gibi ele alır.

| Özellik | Klasik Glassmorphism | Liquid Glass (Modern OS Meta-Materyali) |
| :--- | :--- | :--- |
| **Optik Davranış** | Yalnızca düz Gauss bulanıklığı (*Gaussian blur*) | **Optik kırılma (*refraction / lensing*)**: kenarlarda ışığı ve alttaki pikselleri büken mercek profili |
| **Kenar & Işık Tepkisi** | Sabit opaklıkta 1px düz çizgi | **Dinamik yansıma kenarları (*specular rim highlights*)**: Fresnel etkisini taklit eden üst/sol iç parlama + alt iç derinlik gölgesi |
| **Renk & Kontrast** | Sabit `rgba()` arka plan | **Otomatik adaptasyon (*adaptive tinting / color spill*)**: alttaki duvar kâğıdı veya akan içeriğin parlaklık/doygunluğuna göre iç tonu ayarlama |
| **Geometri & Hareket** | Katı dikdörtgen/hap konteynerler | **Akışkan biçim değiştirme (*morphing & fluid geometry*)** ve **doğal eşmerkezlilik (*concentricity*)**: bağlama göre küçülüp genişleyen, birleşip ayrılabilen kapsüller |
| **Derinlik İpucu** | Tek katmanlı kutu gölgesi | **Kaydırma kenar efekti (*scroll edge effect*)**: altından içerik geçerken kontrastı ve gölge yoğunluğunu dinamik artırma |

### Dört Temel Fiziksel Bileşen

1. **Optik Kırılma (*Refraction / Lensing*):**
   Gerçek cam veya sıvı damlası, arkasındaki görüntüyü yalnızca bulanıklaştırmaz; yüzeyi eğrildiği için özellikle kenar bölgelerinde piksel koordinatlarını büker ve hafifçe büyütür.
   - **WebGPU / WGSL yaklaşımında** bu etki yüzey normalleri ($\vec{N}$) ve Snell Yasası (`refract(incident, normal, eta)`) ile RGB kanallarını hafifçe ayırarak (*chromatic dispersion/aberration*) gerçek zamanlı hesaplanır.
   - **CSS + SVG yaklaşımında** ise `backdrop-filter: url(#filter)` ile `<feDisplacementMap>` üzerinden R/G kanalları kullanılarak yaklaşık bir mercek bükülmesi elde edilir (ancak WebKitGTK uyumluluğu Bölüm 3'te ele alınmıştır).
2. **Dinamik Yansıma Kenarları (*Specular Rim Highlights*):**
   Işık, kırılma indisi farkı nedeniyle kavisli camın kenarlarında yoğunlaşır (*Fresnel reflection*). Bu etki CSS'de tek bir düz `border` yerine çift katmanlı iç gölge (`inset 0 1px 1px ...` üst parlama + `inset 0 -1px 2px ...` alt hacim gölgesi) ve eğimli `linear-gradient` kenar maskeleriyle modellenir.
3. **Otomatik Renk ve Parlaklık Adaptasyonu (*Adaptive Tinting*):**
   Cam katman sabit renkte kalmaz; altındaki renkli medya, belge veya durum ışığı (*ambient aura*) camın içine hafifçe sızar (*color spill*). CSS tarafında `color-mix(in oklch/srgb, ...)` ve `saturate(1.4–1.8)` kullanımı bulanıklığın çamurlaşmasını (*muddy gray*) önlerken, dinamik vurgu rengini camın tabanına taşır.
4. **Akışkan Biçim Değiştirme & Eşmerkezlilik (*Morphing & Concentricity*):**
   - **Morphing:** Yüzen kontroller içerik kaydırılırken daha kompakt haplara (*pill*) daralır, etkileşimde akışkan yay fiziğiyle genişler; komşu cam elemanlar gerektiğinde tek bir birleşik yüzey gibi davranır.
   - **Concentricity (Eşmerkezlilik):** İç içe geçmiş yuvarlatılmış elemanların köşe yarıçapı rastgele verilmez; `r_ic = max(0, r_dis - padding)` kuralıyla geometrik uyum korunur.

---

## 2. OS Seviyesi Tasarım İlkeleri: Katman Ayrımı

Apple Human Interface Guidelines (HIG) ve modern uzamsal OS mimarilerinin en kritik kuralı **İki Katmanlı Mimari**dir: **Yüzen Kontrol/Gezinme Katmanı** ile **İçerik Katmanı** kesin olarak ayrılmalıdır.

```
┌─────────────────────────────────────────────────────────────┐
│ KATMAN 2: Yüzen Kontrol, Sistem ve Karar Yüzeyleri          │
│ (Liquid Glass UYGULANIR — İnce, parlak kenarlı, bağlamsal)   │
│  • VoicePill (.voice-pill-dock)                             │
│  • Üst durum şeridi / canlı bildirimler (.ambient-telemetry) │
│  • Ctrl+K Komut Paleti (.command-palette)                   │
│  • Tier 2 Kritik Onay Modalı (.approval-modal)              │
│  • Gömülü uygulama üst kontrol hapı (.surface-floating-ctrl)│
└─────────────────────────────────────────────────────────────┘
                              ▲
                   (Altından içerik akar)
                              │
┌─────────────────────────────────────────────────────────────┐
│ KATMAN 1: Birincil İçerik ve Okuma Yüzeyleri                │
│ (Liquid Glass UYGULANMAZ — Opak / yarı-mat okuma yüzeyi)    │
│  • Uzun metin / belge önizleme (.pdf-document-sheet)        │
│  • Üretken kart içerik gövdesi & liste öğeleri (.card-item) │
│  • Gömülü Wayland uygulama yüzeyi (Evince/Firefox/LibreOff.)│
└─────────────────────────────────────────────────────────────┘
```

### Liquid Glass OLMASI Gereken Katmanlar
- **Yüzen Kontrol Kapsülleri (`VoicePill`):** Ekranın altında süzülen ana sesli/klavye etkileşim odağı; dinleme (*emerald*), akış (*violet*) ve onay (*amber*) durumlarına göre adaptif renk sızıntısı ve kenar ışıması göstermelidir.
- **Üst Durum Şeridi ve Geçici Bildirimler (`.ambient-telemetry-bar`, `.live-push-pill`, `.status-toast`):** Görev çubuğu değildir; içeriğin üzerinde yüzen ince haplar olarak cam estetiğiyle arka plandan ayrışmalıdır.
- **Komut Paleti (`.command-palette`) ve Onay Modalları (`.approval-modal`):** Geçici odak katmanıdır. Özellikle Tier 2 onay modalı, alttaki bağlamı tamamen yok etmeden ciddi bir ayrışma (*high-opacity dark glass* + belirgin *amber specular rim*) sunmalıdır.
- **Gömülü Uygulama Yüzen Kontrol Çubuğu (`.surface-floating-controls`):** Çerçevesiz Wayland penceresi üzerinde tek ince kontrol kapsülü olarak görev yapar.

### Liquid Glass OLMAMASI Gereken Katmanlar
- **Ana Okuma İçeriği ve Belgeler (`.pdf-document-sheet`, `.pdf-doc-section`):** Sözleşme, kod veya doküman okurken arka plan kırılması/saydamlığı göz yorgunluğu ve kontrast kaybı yaratır. Mat ve sabit koyu (`#0f172a`) veya kâğıt yüzeyi olarak kalmalıdır.
- **Yoğun Metin Kartları ve Liste Öğeleri (`.gen-card-body`, `.card-item`):** Kartın *dış kabuğu* hafif buzlu derinlik taşıyabilir, ancak içindeki metin ve liste satırları şeffaf olmamalıdır.
- **Gömülü Harici Uygulama Yüzeyi (`EmbeddedSurfaceFrame` ana tuvali):** Niri compositor (`gaps 0`, `prefer-no-csd`) ile gömülen Evince/Firefox/LibreOffice gibi Wayland yüzeylerine ekstra şeffaflık/kırılma uygulanmamalıdır; bu hem okunabilirliği bozar hem compositor üzerinde çift compositing maliyeti doğurur.
- **"Glass-on-Glass" (Cam Üstüne Cam) Yığılımı:** Aynı anda birden fazla yüksek bulanıklıklı cam paneli üst üste bindirmek (*ör. bulanık modal backdrop + bulanık kart + bulanık iç kutu*) hem görsel karmaşa yaratır hem GPU'yu kilitler.

---

## 3. Okunabilirlik, Erişilebilirlik ve Performans (Laptop Pil / GPU)

### 3.1. WCAG Kontrast ve Okunabilirlik Kuralları
- **En Kötü Senaryo (*Worst-Case Backdrop*) Testi:** Cam üzerindeki metin ve ikonlar, arkadan saf beyaz, canlı gradyan veya yüksek kontrastlı görsel geçerken dahi WCAG eşiklerini sağlamalıdır:
  - Normal metin: **en az 4.5:1** kontrast oranı
  - Büyük metin, birincil ikonlar ve etkileşimli sınırlar: **en az 3:1** kontrast oranı
- **İç Kontrast Kalkanı (*Scrim*):** Ham saydam cam üzerine doğrudan metin basmak yerine, metin bloğunun altında yüksek opaklıklı (`alpha: 0.78–0.92`) koyu bir taban katmanı (*scrim*) kullanılmalıdır.
- **Yapısal Sınır Tanımı:** Buton ve kart vurgu alanları yalnızca saydamlık farkına bırakılmamalı; en az `1px` net kenarlık + odak halkası (`:focus-visible`) ile tıklanabilir alan sınırları belirginleştirilmelidir.

### 3.2. Erişilebilirlik ve Düşük Pil Degrade Stratejisi
Aether AI OS bir **dizüstü bilgisayar** işletim sistemi olduğu için (`batteryPercent` telemetrisi `App.tsx` içinde canlı takip edilir) aşağıdaki durumlarda Liquid Glass efektleri otomatik olarak sadeleştirilmelidir:

1. **`prefers-reduced-transparency: reduce` ve `prefers-contrast: more`:**
   - Tüm `backdrop-filter` değerleri `none` yapılır.
   - Yarı saydam yüzeyler yüksek kontrastlı opak koyu renklere (`#0d1320`, `#111827`) ve `1.5px–2px` net kenarlıklara çekilir.
   - *Not:* Bazı WebKit/Tarayıcı sürümlerinde OS düzeyindeki "Reduce Transparency" ayarı yalnızca `prefers-reduced-transparency` yerine `prefers-contrast: more` ile eşlenebildiği için iki medya sorgusu birlikte yazılmalıdır.
2. **`prefers-reduced-motion: reduce`:**
   - Speküler ışık kaymaları, pulse halkaları (`.ptt-orb-ring`) ve akışkan boyut morphing geçişleri (`transition`) kapatılır veya anlık opaklık geçişine indirgenir.
3. **Düşük Pil Modu (`batteryPercent < 20` veya `data-power-mode="low"`):**
   - `App.tsx` hâlihazırda `%20` altında `wakeWordEnabled` kapatıp pil chip'ini uyarır; aynı eşikte `ai-shell-root` üzerine `.power-save` sınıfı eklenerek ağır `backdrop-filter: blur(26px)` katmanları kapatılıp tek geçişli opak koyu yüzeye düşülmelidir.

### 3.3. WebKitGTK / GTK4 / Wayland Performans Gerçekleri
`services/aios-shell-host/csrc/layer_host.c` dosyamız `gtk4` + `gtk4-layer-shell` (`aios-ambient-shell`) üzerinde tam ekran bir `WebKitWebView` çalıştırır. Bu grafik yığını için kritik teknik kısıtlar:

- **`backdrop-filter: url(#svg-filter)` ve `<feDisplacementMap>` Kısıtı:**
  - `backdrop-filter: url(#...)` zincirlemesi şu an yalnızca **Chromium (Blink)** motorunda güvenilir biçimde çalışır. **WebKit / WebKitGTK** tarafında SVG filtrelerini canlı `backdrop-filter` bağlamına yönlendirmek bilinen motor kısıtları/hataları (WebKit Bug #245510) nedeniyle çoğu sistemde sessizce yok sayılır veya render edilmez.
  - Çalıştığı motorlarda bile `<feDisplacementMap>` her karede arka plan piksellerini tek tek yeniden örneklediği için **ağır CPU/GPU fragment shader maliyeti** doğurur; Wayland üzerinde 60/120Hz kaydırma ve pencere geçişlerinde kare düşmesine (*frame drop*) yol açar.
- **Bu Nedenle Aether AI OS Stratejisi:**
  1. **Temel Katman (Evrensel & WebKitGTK Güvenli):** Donanım hızlandırmalı CSS `backdrop-filter: blur(...) saturate(...)` + çift iç gölge (`specular rim`) + radyal/konik CSS kırılma parlama katmanı (`::before` pseudo-element) kullanılmalıdır. Bu yaklaşım WebKitGTK DMABUF/TextureMapper hattında ek offscreen piksel kopyalaması olmadan pürüzsüz çalışır.
  2. **İlerici Zenginleştirme (*Progressive Enhancement*):** Eğer gelecekte WebGPU canvas katmanı veya Chromium tabanlı alt yüzey kullanılırsa, yalnızca aktif **VoicePill orb** gibi küçük (<%5 ekran alanı) odak bileşenlerinde kırılma/dispersiyon shader'ı etkinleştirilmelidir.
- **GPU Compositing Hijyeni:**
  - `backdrop-filter` içeren öğelerde **asla** `blur()` yarıçapını (`12px -> 24px`) animasyonla değiştirmeyin; her karede GPU yeniden bulanıklaştırma yapar.
  - Yalnızca compositor-only özellikler (`transform`, `opacity`) anime edilmeli; sürekli hareket eden `VoicePill` gibi kapsüllere `contain: layout style paint` uygulanmalıdır.
  - Aynı anda ekranda aktif `backdrop-filter` alanı ekranın **%35'ini geçmemeli**, katmanlar üst üste bindirilmemelidir (Niri `eDP-1` ekranında `scale 2.0` HiDPI kullanıldığı için piksel maliyeti 4x çarpanlıdır!).

---

## 4. `ai-shell` (Aether AI OS) İçin Somut Uygulama Önerisi

Mevcut `shell/ai-shell/src/styles.css` ve bileşenlerimizde zaten temiz bir koyu obsidian (`#06080d`) zemin, `ambient-aura` durum ışıkları ve `backdrop-filter` temeli bulunuyor. Aşağıdaki mimari reçete, mevcut yapıyı bozmadan gerçek **Liquid Glass** optik derinliğine yükseltir.

### 4.1. CSS Tasarım Token'ları (`styles.css` `:root` Genişletmesi)

Mevcut `--bg-surface` ve `--border-subtle` değişkenlerini koruyarak üstüne **Liquid Glass optik token katmanı** eklenmelidir:

```css
:root {
  /* Mevcut temel palet korunur */
  --glass-tint-base: rgba(12, 18, 30, 0.68);
  --glass-tint-strong: rgba(14, 20, 34, 0.84);
  --glass-tint-clear: rgba(16, 24, 40, 0.42);

  /* Adaptif durum rengi (Voice/UX state ile güncellenir) */
  --glass-adaptive-accent: var(--accent-cyan);
  --glass-surface-adaptive: color-mix(in srgb, var(--glass-tint-base) 92%, var(--glass-adaptive-accent) 8%);

  /* Optik backdrop parametreleri (HiDPI eDP-1 scale 2.0 için dengeli değerler) */
  --glass-blur-regular: blur(18px) saturate(165%) contrast(104%);
  --glass-blur-pill: blur(22px) saturate(180%) brightness(1.06);
  --glass-blur-modal: blur(14px) saturate(140%);

  /* Specular Rim Highlights & İç Hacim Derinliği */
  --glass-rim-border: rgba(255, 255, 255, 0.18);
  --glass-specular-shadow:
    inset 0 1px 0.5px 0 rgba(255, 255, 255, 0.34),
    inset 1px 0 0 0 rgba(255, 255, 255, 0.10),
    inset 0 -1.5px 3px 0 rgba(0, 0, 0, 0.35),
    0 20px 48px -8px rgba(0, 0, 0, 0.58);

  /* Eşmerkezlilik (Concentricity) yarıçap token'ları */
  --radius-outer-card: 22px;
  --radius-inner-item: 12px; /* outer (22) - padding (10..18) uyumu */
  --radius-pill: 999px;
}

/* Duruma bağlı adaptif tonlama (.ai-shell-root sınıfları üzerinden) */
.ai-shell-root.state-listening { --glass-adaptive-accent: var(--accent-emerald); }
.ai-shell-root.state-streaming { --glass-adaptive-accent: var(--accent-violet); }
.ai-shell-root.state-approval  { --glass-adaptive-accent: var(--accent-amber); }
```

### 4.2. Bileşen Bazlı Liquid Glass Reçetesi

#### A. `VoicePill` (`shell/ai-shell/src/components/VoicePill.tsx`) — *Birincil Liquid Glass Vitrin Bileşeni*
- **Rolü:** Ekranın altında süzülen, en yüksek görsel öncelikli yüzen kapsül.
- **Uygulama:**
  - `.voice-pill-glass`: `--glass-surface-adaptive` tabanı + `--glass-blur-pill` + `--glass-specular-shadow`.
  - Üst kenarda ince Fresnel parıltısı için `::before` pseudo-elementi ile yatay `linear-gradient(90deg, transparent, rgba(255,255,255,0.42) 35%, rgba(255,255,255,0.12) 65%, transparent)` (`height: 1px`) eklenir.
  - `.ptt-orb`: Küresel mercek hissi vermek için iç parlama (`inset 0 2px 4px rgba(255,255,255,0.45)`) ve aktif dinlemede `.ptt-orb-ring` ile yumuşak yayılma.
  - **Morphing:** `isListening || isStreaming` durumunda yalnızca `transform` ve kenarlık renk sızıntısı (`color-mix`) geçişi yapılır; `backdrop-filter` değeri sabit tutulur.

#### B. `CardRenderer` (`shell/ai-shell/src/components/CardRenderer.tsx`) — *Dış Kabuk Cam, İçerik Scrim*
- **Rolü:** Bilgi ve üretken eylem kartları. **Okunabilirlik her şeyden önce gelir.**
- **Uygulama:**
  - `.gen-card`: Dış çerçevede orta yoğunluklu yarı saydam cam (`--glass-blur-regular`) ve ince üst speküler yansıma (`inset 0 1px 0 rgba(255,255,255,0.22)`).
  - **İçerik Koruması:** `.gen-card-body` ve `.card-item` kesinlikle ekstra `backdrop-filter` almaz (*glass-on-glass yasak*). `.card-item` opaklığa yakın mat koyu (`rgba(9, 13, 22, 0.72)`) kalır; köşe yarıçapı `--radius-inner-item` ile dış kartla eşmerkezli olur.
  - **Transient Eylem Vurgusu:** `.card-action-btn` ve `.timer-readout-box` yalnızca hover/aktif durumda hafif speküler kenar parlaması kazanır.

#### C. `EmbeddedSurfaceFrame` (`shell/ai-shell/src/components/EmbeddedSurfaceFrame.tsx`) — *Çerçevesiz Yüzey + Yüzen Hap*
- **Rolü:** %70 Niri Wayland gömülü uygulama alanı + %30 AI Bağlam Rayı.
- **Uygulama:**
  - **`.embedded-app-pane` & `.pdf-document-sheet`:** **Liquid Glass KULLANILMAZ.** Belge (`#0f172a`) ve harici uygulama yüzeyi tamamen opak ve net okunabilir kalır.
  - **`.surface-floating-controls`:** Üstte yapışık koyu şerit yerine, içeriğin üzerinde yüzen kopuk bir **Liquid Glass kontrol kapsülü**ne (`margin: 10px 14px 0`, `border-radius: 999px`, `box-shadow: var(--glass-specular-shadow)`) dönüştürülmesi önerilir; böylece alttaki belge kaydırılırken *scroll edge* ayrımı netleşir.
  - **`.embedded-context-rail`:** Tek bir yumuşak buzlu cam taşıyıcıdır; içindeki `CardRenderer compact` kartlarının kendi `backdrop-filter` değeri kapatılmalıdır (`backdrop-filter: none`), aksi hâlde ray + kart çift blur maliyeti oluşturur!

#### D. `Approval` Modalı ve `Command Palette` (`App.tsx` — `.approval-modal`, `.command-palette`)
- **Rolü:** Yüksek riskli Tier 2 imza ekranı ve `Ctrl+K` sessiz komut arayüzü.
- **Uygulama:**
  - `.modal-backdrop`: Arka planı yumuşatan tek geçişli `backdrop-filter: blur(10px)` + `rgba(3, 5, 10, 0.74)` koyu perde.
  - `.approval-modal`: Backdrop zaten bulanık olduğu için modalın kendi içinde `backdrop-filter` kullanmak yerine **yüksek opaklıklı koyu cam** (`--glass-tint-strong`) + **amber speküler kenarlık** (`inset 0 1px 0 rgba(253, 230, 138, 0.45)`, dış kenar `rgba(251, 191, 36, 0.45)`) kullanılmalıdır. `.approval-target-box` içindeki `<code>` hedef yolları mutlaka yüksek kontrastlı opak kutu içinde sunulmalıdır.
  - `.command-palette`: Benzer biçimde backdrop blur üzerine yüksek kontrastlı koyu yüzey + üst cam kenar parlaması ile hızlı klavye odaklı netlik sağlar.

### 4.3. Otomatik Erişilebilirlik & Pil Tasarrufu CSS Kuralı

`styles.css` sonuna eklenecek birleşik degrade kuralı, hem sistem erişilebilirlik tercihlerini hem düşük pil durumunu tek noktadan garanti altına alır:

```css
@media (prefers-reduced-transparency: reduce), (prefers-contrast: more) {
  .voice-pill-glass,
  .gen-card,
  .embedded-context-rail,
  .surface-floating-controls,
  .live-push-pill,
  .status-toast,
  .modal-backdrop {
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
  }

  .voice-pill-glass,
  .gen-card,
  .approval-modal,
  .command-palette,
  .embedded-context-rail {
    background: #0d1322;
    border-color: rgba(241, 245, 249, 0.35);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.75);
  }
}

/* Pil <%20 olduğunda App.tsx üzerinden root'a eklenen .power-save sınıfı için */
.ai-shell-root.power-save .gen-card,
.ai-shell-root.power-save .embedded-context-rail,
.ai-shell-root.power-save .live-push-pill,
.ai-shell-root.power-save .ambient-aura {
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  transition: none;
}

@media (prefers-reduced-motion: reduce) {
  .ptt-orb-ring,
  .wave-bar,
  .skeleton-card {
    animation: none !important;
  }
  .ambient-aura,
  .live-push-pill {
    transition: none !important;
  }
}
```

---

## 5. Özet Kontrol Listesi (Uygulama Öncesi Doğrulama)

1. **Tek Cam Katmanı Kuralı:** `EmbeddedContextRail` içindeki kompakt kartlarda ve `.modal-backdrop` üzerindeki modallarda çift `backdrop-filter` yok.
2. **İçerik Dokunulmazlığı:** `.pdf-document-sheet`, `.generic-wayland-surface` ve `.card-item` metin blokları yüksek kontrastlı, bulanıklaştırılmamış zemin üzerinde.
3. **WebKitGTK Güvenliği:** Kritik görsel hiyerarşi yalnızca Chromium'a özel `backdrop-filter: url(#feDisplacementMap)` filtresine bağlanmıyor; CSS speküler iç gölgeler ve `color-mix` ile her GTK4/WebKitGTK sürümünde aynı kalitede çalışıyor.
4. **HiDPI & Pil Korunumu:** Ekranda eşzamanlı bulanık yüzey alanı kısıtlı ve `batteryPercent < 20` / `prefers-reduced-transparency` durumlarında otomatik opak düşüş (*fallback*) hazır.
