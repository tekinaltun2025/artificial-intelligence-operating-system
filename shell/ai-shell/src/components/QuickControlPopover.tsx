import React from 'react';
import type { ConnectionMode } from '../ipc/client';
import type { SystemTelemetry } from '../types/protocol';
import {
  IconBattery,
  IconBluetooth,
  IconCpu,
  IconSun,
  IconVolume,
  IconWifi,
} from './Icons';

interface QuickControlPopoverProps {
  open: boolean;
  telemetry: SystemTelemetry | null;
  connectionMode: ConnectionMode;
  brightness: number;
  volume: number;
  powerSave: boolean;
  onToggleWifi: () => void;
  onChangeBrightness: (v: number) => void;
  onCommitBrightness: (v: number) => void;
  onChangeVolume: (v: number) => void;
  onCommitVolume: (v: number) => void;
  onChangePowerSave: (low: boolean) => void;
  onReconnect: () => void;
  onClose: () => void;
}

export const QuickControlPopover: React.FC<QuickControlPopoverProps> = ({
  open,
  telemetry,
  connectionMode,
  brightness,
  volume,
  powerSave,
  onToggleWifi,
  onChangeBrightness,
  onCommitBrightness,
  onChangeVolume,
  onCommitVolume,
  onChangePowerSave,
  onReconnect,
}) => {
  if (!open) return null;

  const wifiEnabled = telemetry?.wifi_enabled ?? null;
  const btConnected = telemetry?.bluetooth_connected ?? null;

  return (
    <div className="quick-popover-anchor" role="dialog" aria-label="Hızlı Sistem Denetimi">
      <div className="lg-surface with-glint quick-popover-glass">
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            padding: '0 4px',
          }}
        >
          <span style={{ fontSize: 16, fontWeight: 700, color: '#0f172a' }}>Hızlı Denetim</span>
          <span
            className={`tier-tag ${connectionMode === 'live' ? 't0' : 't2'}`}
            style={{ fontSize: 11 }}
          >
            {connectionMode === 'live' ? 'Canlı' : 'Çevrimdışı'}
          </span>
        </div>

        {/* Network & Bluetooth (Real Telemetry) */}
        <div className="quick-white-box">
          <div className="quick-sec-label">BAĞLANTI</div>

          <div className="quick-net-row">
            <span className="quick-net-left">
              <IconWifi size={15} />
              <span>
                Wi-Fi ·{' '}
                {wifiEnabled === null ? 'Bilinmiyor' : wifiEnabled ? 'Açık' : 'Kapalı'}
              </span>
            </span>
            <button
              type="button"
              className={`toggle-switch ${wifiEnabled ? 'is-on' : ''}`}
              onClick={onToggleWifi}
              role="switch"
              aria-checked={Boolean(wifiEnabled)}
              aria-label="Wi-Fi aç veya kapat"
              disabled={connectionMode !== 'live'}
            >
              <span className="toggle-thumb" />
            </button>
          </div>

          <div className="quick-net-row">
            <span className="quick-net-left">
              <IconBluetooth size={15} />
              <span>Bluetooth</span>
            </span>
            <span style={{ fontSize: 12.5, color: '#475569', fontWeight: 600 }}>
              {btConnected === null ? '—' : btConnected ? 'Bağlı' : 'Bağlı cihaz yok'}
            </span>
          </div>
        </div>

        {/* Real Battery & Daemon Status */}
        <div className="quick-white-box">
          <div className="quick-sec-label">SİSTEM DURUMU</div>

          <div className="quick-net-row">
            <span className="quick-net-left">
              <IconBattery size={15} />
              <span>Pil</span>
            </span>
            <span style={{ fontSize: 12.5, color: '#0f172a', fontWeight: 600 }}>
              {telemetry
                ? `%${telemetry.battery_percent} (${telemetry.battery_state})`
                : 'Okunamadı'}
            </span>
          </div>

          <div className="quick-net-row">
            <span className="quick-net-left">
              <IconCpu size={15} />
              <span>Yerel LLM / Ses</span>
            </span>
            <span style={{ fontSize: 12, color: '#475569', fontWeight: 600 }}>
              {telemetry
                ? `${telemetry.llm_ready ? 'LLM Hazır' : 'LLM Yok'} · ${
                    telemetry.voice_models_ready ? 'Ses Hazır' : 'Ses Yok'
                  }`
                : 'Servis bekleniyor'}
            </span>
          </div>

          {connectionMode !== 'live' && (
            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 32, fontSize: 12, border: '1px solid #e2e8f0', marginTop: 2 }}
              onClick={onReconnect}
            >
              Sistem Servisine Yeniden Bağlan
            </button>
          )}
        </div>

        {/* Brightness & Volume Sliders */}
        <div className="quick-white-box" style={{ gap: 12 }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div className="slider-label-row" style={{ fontSize: 13.5 }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <IconSun size={15} /> Parlaklık
              </span>
              <span style={{ fontWeight: 600 }}>%{brightness}</span>
            </div>
            <input
              type="range"
              min={10}
              max={100}
              value={brightness}
              onChange={(e) => onChangeBrightness(Number(e.target.value))}
              onPointerUp={(e) => onCommitBrightness(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitBrightness(Number((e.target as HTMLInputElement).value))}
              className="aether-range"
              style={{ ['--val' as string]: `${brightness}%` }}
              aria-label="Ekran parlaklığı"
            />
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div className="slider-label-row" style={{ fontSize: 13.5 }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <IconVolume size={15} /> Ses
              </span>
              <span style={{ fontWeight: 600 }}>%{volume}</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              value={volume}
              onChange={(e) => onChangeVolume(Number(e.target.value))}
              onPointerUp={(e) => onCommitVolume(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitVolume(Number((e.target as HTMLInputElement).value))}
              className="aether-range"
              style={{ ['--val' as string]: `${volume}%` }}
              aria-label="Ses düzeyi"
            />
          </div>
        </div>

        {/* Power Mode Card */}
        <div className="quick-white-box">
          <div className="quick-sec-label">GÜÇ MODU</div>
          <div className="power-seg">
            <button
              type="button"
              className={`power-seg-btn ${!powerSave ? 'is-active' : ''}`}
              onClick={() => onChangePowerSave(false)}
            >
              Dengeli
            </button>
            <button
              type="button"
              className={`power-seg-btn ${powerSave ? 'is-active' : ''}`}
              onClick={() => onChangePowerSave(true)}
            >
              Düşük Güç
            </button>
          </div>
          <div style={{ fontSize: 11.5, color: '#64748b' }}>
            Pil %20&apos;nin altına inince düşük güç modu otomatik etkinleşir.
          </div>
        </div>
      </div>
    </div>
  );
};
