import React from 'react';
import { IconBattery, IconCheck, IconClock, IconDownload } from './Icons';

interface NotificationsViewProps {
  clockText: string;
  dateText: string;
  onOpenContract: () => void;
  onOpenSettings: () => void;
  onPauseTimer: () => void;
}

export const NotificationsView: React.FC<NotificationsViewProps> = ({
  clockText,
  dateText,
  onOpenContract,
  onOpenSettings,
  onPauseTimer,
}) => {
  return (
    <div className="notif-canvas-layout">
      <div className="ambient-clock-col" style={{ paddingTop: 12 }}>
        <div className="ambient-clock-big">{clockText}</div>
        <div className="ambient-date-line">{dateText}</div>
        <div className="ambient-tagline-line">Masaüstü yok, yalnızca niyetiniz var.</div>
      </div>

      <section className="notif-stack-col" aria-label="Canlı Ajan Bildirimleri">
        {/* 1. Focus Timer Pill */}
        <div className="notif-group">
          <span className="kicker-text">ODAK ZAMANLAYICI</span>
          <div className="lg-surface lg-pill with-glint notif-pill-card">
            <div className="notif-icon-disc" style={{ color: '#7c3aed', border: '2px solid rgba(124,58,237,0.35)' }}>
              <IconClock size={20} />
            </div>
            <div className="notif-body">
              <div className="notif-sub" style={{ marginTop: 0 }}>Odak oturumu</div>
              <div style={{ fontFamily: 'var(--font-display)', fontSize: 24, fontWeight: 400, lineHeight: 1.1 }}>
                25:00
              </div>
            </div>
            <button type="button" className="notif-action-btn" onClick={onPauseTimer}>
              Duraklat
            </button>
          </div>
        </div>

        {/* 2. Background Download Pill */}
        <div className="notif-group">
          <span className="kicker-text">ARKA PLAN İNDİRME</span>
          <div className="lg-surface lg-pill with-glint notif-pill-card">
            <div className="notif-icon-disc" style={{ color: '#0f172a' }}>
              <IconDownload size={18} />
            </div>
            <div className="notif-body">
              <div className="notif-title">Ollama indiriliyor</div>
              <div className="notif-sub">1.2 / 1.9 GB · korumalı alan</div>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <div style={{ width: 92, height: 6, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
                <div style={{ width: '63%', height: '100%', background: 'linear-gradient(90deg, #8b5cf6, #7c3aed)', borderRadius: 999 }} />
              </div>
              <span style={{ fontSize: 13.5, fontWeight: 700, fontVariantNumeric: 'tabular-nums' }}>%63</span>
            </div>
          </div>
        </div>

        {/* 3. Task Completed (Emerald Liquid Glass) */}
        <div className="notif-group">
          <span className="kicker-text">GÖREV TAMAMLANDI</span>
          <div className="lg-surface lg-pill lg-emerald with-glint notif-pill-card">
            <div className="notif-icon-disc" style={{ color: '#047857' }}>
              <IconCheck size={19} />
            </div>
            <div className="notif-body">
              <div className="notif-title">Ajan görevi tamamladı</div>
              <div className="notif-sub">Sözleşme özeti hazır · 2 risk</div>
            </div>
            <button type="button" className="notif-action-btn" onClick={onOpenContract}>
              Aç
            </button>
          </div>
        </div>

        {/* 4. Low Battery (Amber Liquid Glass) */}
        <div className="notif-group">
          <span className="kicker-text">DÜŞÜK PİL</span>
          <div className="lg-surface lg-pill lg-amber with-glint notif-pill-card">
            <div className="notif-icon-disc" style={{ color: '#b45309' }}>
              <IconBattery size={19} />
            </div>
            <div className="notif-body">
              <div className="notif-title">Pil %18 — Güç Tasarrufu açıldı</div>
              <div className="notif-sub">Liquid Glass efektleri azaltıldı</div>
            </div>
            <button type="button" className="notif-action-btn" onClick={onOpenSettings}>
              Ayarlar
            </button>
          </div>
        </div>
      </section>
    </div>
  );
};
