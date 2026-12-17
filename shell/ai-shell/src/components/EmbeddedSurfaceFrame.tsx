import React from 'react';
import type { Card, CardAction, EmbeddedSurface, SurfaceMode } from '../types/protocol';
import { CardRenderer } from './CardRenderer';

interface EmbeddedSurfaceFrameProps {
  surface: EmbeddedSurface;
  surfaceMode: SurfaceMode;
  cards: Card[];
  railCollapsed: boolean;
  onToggleRail: () => void;
  onChangeMode: (mode: SurfaceMode) => void;
  onCardAction: (action: CardAction, card: Card) => void;
}

export const EmbeddedSurfaceFrame: React.FC<EmbeddedSurfaceFrameProps> = ({
  surface,
  surfaceMode,
  cards,
  railCollapsed,
  onToggleRail,
  onChangeMode,
  onCardAction,
}) => {
  const isImmersive = surfaceMode === 'immersive' || surface.layout === 'fullscreen';
  const isRightPrimary = surface.layout === 'right_70';
  const isPdf =
    surface.app_id.includes('Evince') || (surface.target ?? '').toLowerCase().endsWith('.pdf');

  const appSurfacePane = (
    <section
      className={`embedded-app-pane ${isImmersive ? 'is-immersive' : ''} ${railCollapsed ? 'is-expanded' : ''}`}
      aria-label={`Gömülü Yüzey: ${surface.app_id}`}
    >
      {/* Frameless Wayland overlay control pill (no window titlebar) */}
      <div className="surface-floating-controls">
        <span className="surface-badge">
          <span className="surface-live-dot" />
          <span>{surface.app_id}</span>
          <span className="surface-layout-tag">
            {isImmersive ? 'immersive • %100' : `${surface.layout} • %70`}
          </span>
        </span>
        <div className="surface-control-actions">
          {!isImmersive && (
            <button type="button" className="surface-ctrl-btn" onClick={onToggleRail}>
              {railCollapsed ? 'Bağlam Rayını Aç (%30)' : 'Rayı Daralt'}
            </button>
          )}
          <button
            type="button"
            className="surface-ctrl-btn"
            onClick={() => onChangeMode(isImmersive ? 'split' : 'immersive')}
          >
            {isImmersive ? 'Split Moda Dön' : 'Tam Ekran (Immersive)'}
          </button>
          <button
            type="button"
            className="surface-ctrl-btn surface-ctrl-btn--muted"
            onClick={() => onChangeMode('ambient')}
          >
            Ambient’e Dön
          </button>
        </div>
      </div>

      {/* Embedded Wayland client surface canvas */}
      <div className="embedded-app-canvas">
        {isPdf ? (
          <div className="pdf-surface-preview">
            <div className="pdf-page-meta">
              <span>{surface.target ?? '/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf'}</span>
              <span>Wayland Subsurface • Çerçevesiz</span>
            </div>
            <article className="pdf-document-sheet">
              <div className="pdf-doc-header">
                <span className="pdf-doc-kicker">2026 TEDARİK ÇERÇEVE SÖZLEŞMESİ</span>
                <h2>Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</h2>
                <p className="pdf-doc-sub">Taraflar: Herdr Sentinel A.Ş. &amp; Kuzey Bulut Sistemleri Ltd.</p>
              </div>
              <div className="pdf-doc-section">
                <h4>Madde 4 — Hizmet Seviyesi ve Ödeme Takvimi</h4>
                <p>
                  Aylık faturalar hizmet dönemini takip eden 15 iş günü içinde ödenir. SLA erişilebilirlik
                  taahhüdü yıllık %99.95 olarak belirlenmiştir.
                </p>
              </div>
              <div className="pdf-doc-section pdf-highlight-high">
                <div className="pdf-clause-tag">AI Risk Vurgusu • Yüksek</div>
                <h4>Madde 8.2 — Tek Taraflı Fesih Cezası</h4>
                <p>
                  Taraflardan biri 30 gün önceden yazılı bildirim yapmaksızın sözleşmeyi feshederse,
                  kalan yıllık sözleşme bedelinin <strong>%18’i oranında cezai şart</strong> öder.
                </p>
              </div>
              <div className="pdf-doc-section pdf-highlight-medium">
                <div className="pdf-clause-tag pdf-clause-tag--medium">AI Risk Vurgusu • Orta</div>
                <h4>Madde 12.1 — Veri Saklama ve Denetim Yetkisi</h4>
                <p>
                  Alt yüklenicilere ait erişim ve işlem logları <strong>36 ay süreyle AB veri merkezlerinde</strong>
                  saklanacak ve yılda bir bağımsız denetime açılacaktır.
                </p>
              </div>
            </article>
          </div>
        ) : (
          <div className="generic-wayland-surface">
            <div className="generic-surface-emblem">{surface.app_id}</div>
            <p className="generic-surface-target">{surface.target ?? 'Aktif Wayland Yüzeyi'}</p>
            <p className="generic-surface-note">
              Niri IPC (`surface-ctl.sh`) ile çerçevesiz olarak gömüldü • Pencere başlığı ve kenarlık yok.
            </p>
          </div>
        )}
      </div>
    </section>
  );

  const contextRail = !isImmersive && !railCollapsed && (
    <aside className="embedded-context-rail" aria-label="AI Bağlam Kart Rayı">
      <div className="rail-header">
        <span className="rail-title">AI Bağlam Rayı (%30)</span>
        <button type="button" className="rail-collapse-btn" onClick={onToggleRail} title="Rayı Gizle">
          Gizle
        </button>
      </div>
      <div className="rail-cards-stack">
        {cards.map((card) => (
          <CardRenderer key={card.id} card={card} compact onAction={onCardAction} />
        ))}
      </div>
    </aside>
  );

  return (
    <div className={`embedded-split-grid ${isRightPrimary ? 'layout-right-70' : 'layout-left-70'} ${isImmersive ? 'is-immersive' : ''} ${railCollapsed ? 'rail-collapsed' : ''}`}>
      {isRightPrimary ? (
        <>
          {contextRail}
          {appSurfacePane}
        </>
      ) : (
        <>
          {appSurfacePane}
          {contextRail}
        </>
      )}
    </div>
  );
};
