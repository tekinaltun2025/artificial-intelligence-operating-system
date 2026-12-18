import React from 'react';
import type { ConnectionMode } from '../ipc/client';
import {
  IconBattery,
  IconBluetooth,
  IconLock,
  IconMic,
  IconPrismLogo,
  IconSettings,
  IconWifi,
} from './Icons';

interface TopBarProps {
  clockText: string;
  batteryPercent: number | null;
  wakeWordEnabled: boolean;
  wifiEnabled: boolean | null;
  bluetoothConnected: boolean | null;
  activeJobs?: number;
  recordingActive?: boolean;
  connectionMode: ConnectionMode;
  quickControlOpen: boolean;
  settingsOpen: boolean;
  minimal?: boolean;
  onGoHome: () => void;
  onToggleQuickControl: () => void;
  onToggleSettings: () => void;
  onOpenJobs?: () => void;
  onLock: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  clockText,
  batteryPercent,
  wakeWordEnabled,
  wifiEnabled,
  bluetoothConnected,
  activeJobs = 0,
  recordingActive = false,
  connectionMode,
  quickControlOpen,
  settingsOpen,
  minimal = false,
  onGoHome,
  onToggleQuickControl,
  onToggleSettings,
  onOpenJobs,
  onLock,
}) => {
  if (minimal) {
    return (
      <header className="topbar-wrap">
        <div className="lg-surface lg-pill topbar-pill">
          <div className="topbar-brand-btn">
            <span className="aether-prism-icon">
              <IconPrismLogo size={13} />
            </span>
            <span>Aether OS</span>
          </div>
        </div>

        <div className="lg-surface lg-pill topbar-pill right-pill">
          {wifiEnabled !== null && (
            <>
              <span className="topbar-item">
                <IconWifi size={14} />
                <span>{wifiEnabled ? 'Wi-Fi' : 'Wi-Fi Kapalı'}</span>
              </span>
              <span className="topbar-sep" />
            </>
          )}
          {batteryPercent !== null && (
            <span className="topbar-item">
              <IconBattery size={15} />
              <span>%{batteryPercent}</span>
            </span>
          )}
        </div>
      </header>
    );
  }

  return (
    <header className="topbar-wrap">
      <div className="lg-surface lg-pill topbar-pill">
        <button
          type="button"
          className="topbar-brand-btn"
          onClick={onGoHome}
          title="Ana Ekrana Dön"
        >
          <span className="aether-prism-icon">
            <IconPrismLogo size={13} />
          </span>
          <span>Aether OS</span>
        </button>
        <span className="topbar-sep" />
        <span className="topbar-item" title="Sistem Ajan Bağlantısı">
          <span className={`live-dot ${connectionMode === 'live' ? 'emerald' : 'amber'}`} />
          <span>{connectionMode === 'live' ? (wakeWordEnabled ? 'Wake-Word Aktif' : 'Ses Hazır') : 'Servis Bağlanıyor'}</span>
        </span>
        {recordingActive && (
          <>
            <span className="topbar-sep" />
            <button
              type="button"
              className="topbar-item"
              onClick={onToggleQuickControl}
              title="Toplantı Kaydı Aktif — Durdurmak için tıklayın"
              style={{ color: '#dc2626', fontWeight: 700 }}
            >
              <span
                className="live-dot"
                style={{ background: '#dc2626', boxShadow: '0 0 8px rgba(220,38,38,0.65)' }}
              />
              <span>KAYIT</span>
            </button>
          </>
        )}
        {activeJobs > 0 && (
          <>
            <span className="topbar-sep" />
            <button
              type="button"
              className="topbar-item"
              onClick={onOpenJobs ?? onToggleSettings}
              title="Arka Plan Görevleri"
            >
              <span className="pkg-spinner" style={{ width: 11, height: 11 }} />
              <span>{activeJobs} görev</span>
            </button>
          </>
        )}
      </div>

      <div className="lg-surface lg-pill topbar-pill right-pill">
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Hızlı Denetim">
          <IconMic size={14} />
          <span>PipeWire</span>
        </button>
        <span className="topbar-sep" />
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Wi-Fi">
          <IconWifi size={14} />
          <span>{wifiEnabled === null ? 'Wi-Fi' : wifiEnabled ? 'Wi-Fi Açık' : 'Wi-Fi Kapalı'}</span>
        </button>
        <span className="topbar-sep" />
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Bluetooth">
          <IconBluetooth size={14} />
          <span>{bluetoothConnected ? 'BT Bağlı' : 'BT'}</span>
        </button>
        {batteryPercent !== null && (
          <>
            <span className="topbar-sep" />
            <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Pil">
              <IconBattery size={15} />
              <span>%{batteryPercent}</span>
            </button>
          </>
        )}
        <span className="topbar-sep" />
        <button
          type="button"
          className={`topbar-icon-btn ${settingsOpen || quickControlOpen ? 'is-active' : ''}`}
          onClick={onToggleSettings}
          title="Ayarlar"
          aria-label="Ayarlar"
        >
          <IconSettings size={14} />
        </button>
        <button
          type="button"
          className="topbar-icon-btn"
          onClick={onLock}
          title="Kilitle (Ctrl+L)"
          aria-label="Kilitle"
        >
          <IconLock size={14} />
        </button>
        <span className="topbar-clock">{clockText}</span>
      </div>
    </header>
  );
};
