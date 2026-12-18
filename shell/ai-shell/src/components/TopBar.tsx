import React from 'react';
import {
  IconBattery,
  IconHeadphones,
  IconLock,
  IconMic,
  IconPrismLogo,
  IconSettings,
  IconWifi,
} from './Icons';

interface TopBarProps {
  clockText: string;
  batteryPercent: number;
  wakeWordEnabled: boolean;
  wifiEnabled: boolean;
  bluetoothDevice: string;
  quickControlOpen: boolean;
  settingsOpen: boolean;
  notificationsOpen: boolean;
  minimal?: boolean;
  onGoHome: () => void;
  onToggleQuickControl: () => void;
  onToggleSettings: () => void;
  onToggleNotifications: () => void;
  onLock: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  clockText,
  batteryPercent,
  wakeWordEnabled,
  wifiEnabled,
  bluetoothDevice,
  quickControlOpen,
  settingsOpen,
  notificationsOpen,
  minimal = false,
  onGoHome,
  onToggleQuickControl,
  onToggleSettings,
  onToggleNotifications,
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
          <span className="topbar-item">
            <IconWifi size={14} />
            <span>{wifiEnabled ? 'Wi-Fi 6E' : 'Wi-Fi Kapalı'}</span>
          </span>
          <span className="topbar-sep" />
          <span className="topbar-item">
            <IconBattery size={15} />
            <span>%{batteryPercent}</span>
          </span>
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
          title="Ambient Kanvasa Dön"
        >
          <span className="aether-prism-icon">
            <IconPrismLogo size={13} />
          </span>
          <span>Aether OS</span>
        </button>
        <span className="topbar-sep" />
        <button
          type="button"
          className={`topbar-item ${notificationsOpen ? 'is-active' : ''}`}
          onClick={onToggleNotifications}
          title="Canlı Ajan Bildirimleri"
        >
          <span className={`live-dot ${wakeWordEnabled ? 'emerald' : 'amber'}`} />
          <span>{wakeWordEnabled ? 'Wake-Word Aktif' : 'Wake-Word Duraklatıldı'}</span>
        </button>
      </div>

      <div className="lg-surface lg-pill topbar-pill right-pill">
        <button
          type="button"
          className="topbar-item"
          onClick={onToggleQuickControl}
          title="Hızlı Sistem Denetimi"
        >
          <IconMic size={14} />
          <span>PipeWire AEC</span>
        </button>
        <span className="topbar-sep" />
        <button
          type="button"
          className="topbar-item"
          onClick={onToggleQuickControl}
          title="Wi-Fi Ağları"
        >
          <IconWifi size={14} />
          <span>{wifiEnabled ? 'Wi-Fi 6E' : 'Wi-Fi Kapalı'}</span>
        </button>
        <span className="topbar-sep" />
        <button
          type="button"
          className="topbar-item"
          onClick={onToggleQuickControl}
          title="Bluetooth Ses"
        >
          <IconHeadphones size={14} />
          <span>{bluetoothDevice}</span>
        </button>
        <span className="topbar-sep" />
        <button
          type="button"
          className="topbar-item"
          onClick={onToggleQuickControl}
          title="Pil & Güç Modu"
        >
          <IconBattery size={15} />
          <span>Pil %{batteryPercent}</span>
        </button>
        <span className="topbar-sep" />
        <button
          type="button"
          className={`topbar-icon-btn ${settingsOpen || quickControlOpen ? 'is-active' : ''}`}
          onClick={onToggleSettings}
          title="Ayarlar ve Denetim Günlüğü"
          aria-label="Ayarlar"
        >
          <IconSettings size={14} />
        </button>
        <button
          type="button"
          className="topbar-icon-btn"
          onClick={onLock}
          title="Ekranı Kilitle (Ctrl+L)"
          aria-label="Ekranı Kilitle"
        >
          <IconLock size={14} />
        </button>
        <span className="topbar-clock">{clockText}</span>
      </div>
    </header>
  );
};
