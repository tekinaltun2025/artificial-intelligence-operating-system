import React from 'react';
import { useI18n, type UiLanguage } from '../i18n';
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
  onChangeLanguage?: (next: UiLanguage) => void;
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
  onChangeLanguage,
  onLock,
}) => {
  const { lang, setLang, t } = useI18n();
  const toggleLanguage = () => {
    const next: UiLanguage = lang === 'tr' ? 'en' : 'tr';
    setLang(next);
    onChangeLanguage?.(next);
  };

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
                <span>{wifiEnabled ? 'Wi-Fi' : t('Wi-Fi Kapalı', 'Wi-Fi Off')}</span>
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
          title={t('Ana Ekrana Dön', 'Return Home')}
        >
          <span className="aether-prism-icon">
            <IconPrismLogo size={13} />
          </span>
          <span>Aether OS</span>
        </button>
        <span className="topbar-sep" />
        <span className="topbar-item" title={t('Sistem Ajan Bağlantısı', 'System Agent Connection')}>
          <span className={`live-dot ${connectionMode === 'live' ? 'emerald' : 'amber'}`} />
          <span>
            {connectionMode === 'live'
              ? wakeWordEnabled
                ? t('Wake-Word Aktif', 'Wake-Word Active')
                : t('Ses Hazır', 'Voice Ready')
              : t('Servis Bağlanıyor', 'Connecting')}
          </span>
        </span>
        {recordingActive && (
          <>
            <span className="topbar-sep" />
            <button
              type="button"
              className="topbar-item"
              onClick={onToggleQuickControl}
              title={t('Toplantı Kaydı Aktif — Durdurmak için tıklayın', 'Meeting Recording Active — Click to stop')}
              style={{ color: '#dc2626', fontWeight: 700 }}
            >
              <span
                className="live-dot"
                style={{ background: '#dc2626', boxShadow: '0 0 8px rgba(220,38,38,0.65)' }}
              />
              <span>{t('KAYIT', 'REC')}</span>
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
              title={t('Arka Plan Görevleri', 'Background Jobs')}
            >
              <span className="pkg-spinner" style={{ width: 11, height: 11 }} />
              <span>{activeJobs} {t('görev', 'jobs')}</span>
            </button>
          </>
        )}
      </div>

      <div className="lg-surface lg-pill topbar-pill right-pill">
        <button
          type="button"
          className="topbar-item"
          onClick={toggleLanguage}
          title={t('Dili değiştir (Türkçe / English)', 'Switch language (Turkish / English)')}
          style={{ fontWeight: 700, fontSize: 11.5 }}
        >
          <span>{lang.toUpperCase()}</span>
        </button>
        <span className="topbar-sep" />
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title={t('Hızlı Denetim', 'Quick Control')}>
          <IconMic size={14} />
          <span>PipeWire</span>
        </button>
        <span className="topbar-sep" />
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Wi-Fi">
          <IconWifi size={14} />
          <span>
            {wifiEnabled === null
              ? 'Wi-Fi'
              : wifiEnabled
                ? t('Wi-Fi Açık', 'Wi-Fi On')
                : t('Wi-Fi Kapalı', 'Wi-Fi Off')}
          </span>
        </button>
        <span className="topbar-sep" />
        <button type="button" className="topbar-item" onClick={onToggleQuickControl} title="Bluetooth">
          <IconBluetooth size={14} />
          <span>{bluetoothConnected ? t('BT Bağlı', 'BT Connected') : 'BT'}</span>
        </button>
        {batteryPercent !== null && (
          <>
            <span className="topbar-sep" />
            <button type="button" className="topbar-item" onClick={onToggleQuickControl} title={t('Pil', 'Battery')}>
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
          title={t('Ayarlar', 'Settings')}
          aria-label={t('Ayarlar', 'Settings')}
        >
          <IconSettings size={14} />
        </button>
        <button
          type="button"
          className="topbar-icon-btn"
          onClick={onLock}
          title={t('Kilitle (Ctrl+L)', 'Lock Screen (Ctrl+L)')}
          aria-label={t('Kilitle', 'Lock')}
        >
          <IconLock size={14} />
        </button>
        <span className="topbar-clock">{clockText}</span>
      </div>
    </header>
  );
};
