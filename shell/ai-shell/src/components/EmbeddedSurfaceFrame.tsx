import React from 'react';
import type { Card, CardAction, EmbeddedSurface, SurfaceMode } from '../types/protocol';
import {
  IconBluetooth,
  IconColumns,
  IconEdit,
  IconFileText,
  IconMail,
  IconMaximize,
  IconMic,
  IconSidebarRight,
  IconUndo,
} from './Icons';

interface EmbeddedSurfaceFrameProps {
  surface: EmbeddedSurface;
  surfaceMode: SurfaceMode;
  cards: Card[];
  railCollapsed: boolean;
  onToggleRail: () => void;
  onChangeMode: (mode: SurfaceMode) => void;
  onCardAction: (action: CardAction, card: Card) => void;
  onTriggerVoice?: () => void;
}

export const EmbeddedSurfaceFrame: React.FC<EmbeddedSurfaceFrameProps> = ({
  surface,
  surfaceMode,
  cards,
  railCollapsed,
  onToggleRail,
  onChangeMode,
  onCardAction,
  onTriggerVoice,
}) => {
  const isImmersive = surfaceMode === 'immersive' || surface.layout === 'fullscreen';
  const fallbackCard: Card = cards[0] ?? {
    id: 'contract-analysis',
    type: 'summary',
    title: 'Sözleşme risk analizi',
  };

  // Screen 03: Immersive 100% Dual-Page PDF View + Compact Floating Bottom Pill
  if (isImmersive) {
    return (
      <>
        <div className="immersive-spread">
          {/* Page 8 */}
          <article className="immersive-page">
            <div className="pdf-page-header">
              <span>Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</span>
              <span>Sayfa 8</span>
            </div>

            <div className="pdf-clause-h">Madde 8 — Fesih</div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.1</span>
              <p>
                Taraflardan her biri, diğer tarafa en az otuz (30) gün önceden yazılı bildirimde
                bulunmak suretiyle sözleşmeyi sona erdirebilir. Bildirim süresi, bildirimin karşı
                tarafa ulaştığı tarihte başlar.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.2</span>
              <p>
                Müşteri, sözleşme süresi dolmadan önce haklı bir neden olmaksızın sözleşmeyi
                feshederse{' '}
                <span className="hl-high">sözleşme bedelinin %18&apos;i oranında fesih cezası</span>{' '}
                ödemeyi kabul eder. Ceza, fesih bildiriminin tebliğinden itibaren on (10) iş günü
                içinde ve tek seferde ödenir.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.3</span>
              <p>
                Taraflardan birinin ağır ihlali halinde, yazılı ihtarın tebliğinden itibaren on beş
                (15) gün içinde ihlal giderilmezse diğer taraf sözleşmeyi derhal feshedebilir.
              </p>
            </div>

            <div className="pdf-clause-h" style={{ marginTop: 10 }}>Madde 12 — Veri Saklama</div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">12.1</span>
              <p>
                Hizmetin ifası kapsamında işlenen kişisel veriler ve işletme kayıtları, sözleşmenin
                sona ermesinden itibaren{' '}
                <span className="hl-med">36 ay süreyle AB sınırları içinde saklanır</span> ve bu
                sürenin sonunda geri döndürülemez biçimde imha edilir.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">12.2</span>
              <p>
                Tedarikçi, saklanan verilere yetkisiz erişimi önlemek için makul teknik ve idari
                tedbirleri alır; Müşteri talep ettiğinde saklama konumunu yazılı olarak bildirir.
              </p>
            </div>
          </article>

          {/* Page 9 */}
          <article className="immersive-page">
            <div className="pdf-page-header">
              <span>Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</span>
              <span>Sayfa 9</span>
            </div>

            <div className="pdf-clause-h">Madde 9 — Sorumluluğun Sınırı</div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">9.1</span>
              <p>
                Taraflardan her birinin bu sözleşmeden doğan toplam sorumluluğu, zararı doğuran
                olaydan önceki on iki (12) ay içinde ödenen hizmet bedelinin toplamı ile sınırlıdır.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">9.2</span>
              <p>
                Kasıt ve ağır kusur halleri ile kanunen sınırlandırılamayan sorumluluklar bu
                sınırlamanın dışındadır.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">9.3</span>
              <p>
                Hiçbir taraf, dolaylı zararlardan, kâr kaybından veya itibar kaybından sorumlu
                tutulamaz. Mücbir sebep halleri bu madde kapsamında ayrıca değerlendirilir.
              </p>
            </div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">9.4</span>
              <p>
                Tedarikçi, hizmetin ifasından doğabilecek zararları karşılamak üzere sözleşme
                süresince geçerli bir mesleki sorumluluk sigortası bulundurur ve talep halinde
                poliçe örneğini Müşteri&apos;ye sunar.
              </p>
            </div>
          </article>
        </div>

        {/* Screen 03 Compact Floating Bottom Control Capsule */}
        <div className="voice-dock-fixed">
          <div className="lg-surface lg-pill with-glint voice-pill-shell is-immersive-bar">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 13, fontWeight: 600 }}>
              <span className="live-dot emerald" />
              Aether hazır
            </span>
            <span className="topbar-sep" />
            <span className="mono" style={{ fontSize: 12.5, color: '#334155' }}>
              {surface.app_id || 'org.gnome.Evince'}
            </span>
            <span style={{ fontSize: 13, fontWeight: 600 }}>Sayfa 8–9 / 42</span>
            <span className="topbar-sep" />
            <button type="button" className="split-bar-btn" onClick={() => onChangeMode('split')}>
              <IconColumns size={14} />
              <span>Bölünmüş Görünüm</span>
            </button>
            <button type="button" className="split-bar-btn" onClick={() => onChangeMode('ambient')}>
              <IconUndo size={14} />
              <span>Ambient&apos;e Dön</span>
            </button>
            <button
              type="button"
              className="voice-mic-circle"
              style={{ width: 38, height: 38 }}
              onClick={onTriggerVoice}
              aria-label="Sesli komut başlat"
            >
              <IconMic size={16} />
            </button>
          </div>
        </div>
      </>
    );
  }

  // Screen 02: 70% / 30% Split Workspace
  return (
    <div className={`split-workspace ${railCollapsed ? 'rail-collapsed' : ''}`}>
      {/* Left 70% Frameless Embedded Surface */}
      <section className="lg-surface split-left-glass" aria-label={`Gömülü Yüzey: ${surface.app_id}`}>
        <div className="lg-surface lg-pill split-floating-bar">
          <span className="mono" style={{ fontSize: 12.5, fontWeight: 600 }}>
            {surface.app_id || 'org.gnome.Evince'}
          </span>
          <span className="topbar-sep" />
          <span style={{ fontWeight: 600 }}>Sayfa 8/42</span>
          <span style={{ color: '#475569' }}>%100</span>
          <span className="topbar-sep" />
          <button type="button" className="split-bar-btn" onClick={onToggleRail}>
            <IconSidebarRight size={14} />
            <span>{railCollapsed ? 'Rayı Aç' : 'Rayı Daralt'}</span>
          </button>
          <button type="button" className="split-bar-btn" onClick={() => onChangeMode('immersive')}>
            <IconMaximize size={13} />
            <span>Tam Ekran</span>
          </button>
          <button type="button" className="split-bar-btn" onClick={() => onChangeMode('ambient')}>
            <IconUndo size={13} />
            <span>Ambient&apos;e Dön</span>
          </button>
        </div>

        <div className="pdf-scroll-well">
          <article className="pdf-paper-page" style={{ position: 'relative', maxWidth: 640, marginRight: 96 }}>
            <div className="pdf-page-header">
              <span>Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</span>
              <span>Sayfa 8</span>
            </div>

            <div className="pdf-clause-h">Madde 8 — Fesih</div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.1</span>
              <p>
                Taraflardan her biri, diğer tarafa en az otuz (30) gün önceden yazılı bildirimde
                bulunmak suretiyle sözleşmeyi sona erdirebilir. Bildirim süresi, bildirimin karşı
                tarafa ulaştığı tarihte başlar.
              </p>
            </div>

            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.2</span>
              <p>
                Müşteri, sözleşme süresi dolmadan önce haklı bir neden olmaksızın sözleşmeyi
                feshederse{' '}
                <span className="hl-high">sözleşme bedelinin %18&apos;i oranında fesih cezası</span>{' '}
                ödemeyi kabul eder. Ceza, fesih bildiriminin tebliğinden itibaren on (10) iş günü
                içinde ve tek seferde ödenir.
              </p>
              <span className="margin-risk-callout" style={{ top: 20 }}>
                <span className="margin-risk-line high" />
                <span className="severity-pill high">Risk · Yüksek</span>
              </span>
            </div>

            <div className="pdf-clause-row">
              <span className="pdf-clause-num">8.3</span>
              <p>
                Taraflardan birinin ağır ihlali halinde, yazılı ihtarın tebliğinden itibaren on beş
                (15) gün içinde ihlal giderilmezse diğer taraf sözleşmeyi derhal feshedebilir.
              </p>
            </div>

            <div className="pdf-clause-h" style={{ marginTop: 6 }}>Madde 12 — Veri Saklama</div>
            <div className="pdf-clause-row">
              <span className="pdf-clause-num">12.1</span>
              <p>
                Hizmetin ifası kapsamında işlenen kişisel veriler ve işletme kayıtları, sözleşmenin
                sona ermesinden itibaren{' '}
                <span className="hl-med">36 ay süreyle AB sınırları içinde saklanır</span> ve bu
                sürenin sonunda geri döndürülemez biçimde imha edilir.
              </p>
              <span className="margin-risk-callout" style={{ top: 24 }}>
                <span className="margin-risk-line med" />
                <span className="severity-pill med">Risk · Orta</span>
              </span>
            </div>

            <div className="pdf-clause-row">
              <span className="pdf-clause-num">12.2</span>
              <p>
                Tedarikçi, saklanan verilere yetkisiz erişimi önlemek için makul teknik ve idari
                tedbirleri alır; Müşteri talep ettiğinde saklama konumunu yazılı olarak bildirir.
              </p>
            </div>
          </article>
        </div>
      </section>

      {/* Right 30% AI Context Rail */}
      {!railCollapsed && (
        <aside className="lg-surface split-rail-glass" aria-label="AI Bağlam Rayı">
          <div>
            <div className="kicker-text" style={{ color: '#475569' }}>AI BAĞLAM RAYI</div>
            <h2 className="rail-main-title">Sözleşme risk analizi</h2>
          </div>

          {/* Semicircle Risk Gauge (68) */}
          <div className="rail-white-card">
            <div className="gauge-wrap">
              <svg width="208" height="114" viewBox="0 0 208 114" aria-hidden="true">
                <defs>
                  <linearGradient id="riskArcGrad" x1="0%" y1="100%" x2="100%" y2="0%">
                    <stop offset="0%" stopColor="#f59e0b" />
                    <stop offset="65%" stopColor="#f97316" />
                    <stop offset="100%" stopColor="#ef4444" />
                  </linearGradient>
                </defs>
                <path
                  d="M 22 102 A 82 82 0 0 1 186 102"
                  fill="none"
                  stroke="#e2e8f0"
                  strokeWidth="12"
                  strokeLinecap="round"
                />
                <path
                  d="M 22 102 A 82 82 0 0 1 154 36"
                  fill="none"
                  stroke="url(#riskArcGrad)"
                  strokeWidth="12"
                  strokeLinecap="round"
                />
              </svg>
              <div className="gauge-val">68</div>
              <div className="gauge-sub">Risk skoru · Orta-Yüksek</div>
            </div>
          </div>

          {/* Findings Card */}
          <div className="rail-white-card">
            <div style={{ fontSize: 14, fontWeight: 700 }}>Bulgular</div>
            <div className="finding-list">
              <div className="finding-row">
                <span className="live-dot rose" />
                <span>Fesih cezası piyasa ortalamasının üstünde</span>
              </div>
              <div className="finding-row">
                <span className="live-dot amber" />
                <span>36 ay saklama KVKK/GDPR değerlendirmesi gerektirir</span>
              </div>
              <div className="finding-row">
                <span className="live-dot amber" />
                <span>Otomatik yenileme için 60 gün önce bildirim gerekir</span>
              </div>
              <div className="finding-row">
                <span className="live-dot emerald" />
                <span>Sorumluluk sınırı tanımlı</span>
              </div>
            </div>
          </div>

          {/* Connected Audio Pill */}
          <div className="rail-bt-pill">
            <span className="live-dot emerald" />
            <IconBluetooth size={13} />
            <span>Sony WH-1000XM5 · LDAC bağlı</span>
          </div>

          {/* Interactive Next-Step Actions */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 9 }}>
            <button
              type="button"
              className="rail-action-btn"
              onClick={() =>
                onCardAction(
                  { id: 'draft-counter', label: 'Karşı teklif taslağı hazırla', tier: 1, tool: 'doc.draft_counter' },
                  fallbackCard,
                )
              }
            >
              <span className="rail-action-left">
                <IconEdit size={15} />
                <span>Karşı teklif taslağı hazırla</span>
              </span>
              <span className="tier-tag t1">T1</span>
            </button>

            <button
              type="button"
              className="rail-action-btn"
              onClick={() =>
                onCardAction(
                  {
                    id: 'email-legal',
                    label: 'Hukuk ekibine e-posta gönder',
                    tier: 2,
                    tool: 'mail.send_summary',
                    target: 'hukuk@herdr.local',
                  },
                  {
                    id: 'approval-legal',
                    type: 'approval',
                    title: 'Hukuk Ekibine E-posta Onayı',
                    body: 'Ajan sözleşme risk özetini hukuk ekibine göndermek istiyor.',
                  },
                )
              }
            >
              <span className="rail-action-left">
                <IconMail size={15} />
                <span>Hukuk ekibine e-posta gönder</span>
              </span>
              <span className="tier-tag t2">T2</span>
            </button>

            <button
              type="button"
              className="rail-action-btn"
              onClick={() =>
                onCardAction(
                  { id: 'save-notes', label: 'Maddeleri notlara ekle', tier: 1, tool: 'notes.append' },
                  fallbackCard,
                )
              }
            >
              <span className="rail-action-left">
                <IconFileText size={15} />
                <span>Maddeleri notlara ekle</span>
              </span>
              <span className="tier-tag t1">T1</span>
            </button>
          </div>
        </aside>
      )}
    </div>
  );
};
