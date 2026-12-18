import React, { useState } from 'react';
import {
  IconBluetooth,
  IconCheck,
  IconLock,
  IconMic,
  IconSpeaker,
  IconSun,
  IconVolume,
  IconWifi,
} from './Icons';

interface QuickControlPopoverProps {
  open: boolean;
  brightness: number;
  volume: number;
  powerSave: boolean;
  onChangeBrightness: (v: number) => void;
  onChangeVolume: (v: number) => void;
  onChangePowerSave: (low: boolean) => void;
  onClose: () => void;
}

export const QuickControlPopover: React.FC<QuickControlPopoverProps> = ({
  open,
  brightness,
  volume,
  powerSave,
  onChangeBrightness,
  onChangeVolume,
  onChangePowerSave,
}) => {
  const [selectedWifi, setSelectedWifi] = useState('Aether-Lab 6E');
  const [selectedAudio, setSelectedAudio] = useState<'bt' | 'speaker'>('bt');
  const [aecEnabled, setAecEnabled] = useState(true);

  if (!open) return null;

  return (
    <div className="quick-popover-anchor" role="dialog" aria-label="Hızlı Sistem Denetimi">
      <div className="lg-surface with-glint quick-popover-glass">
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '0 4px' }}>
          <span style={{ fontSize: 16, fontWeight: 700, color: '#0f172a' }}>Hızlı Denetim</span>
          <span className="tier-tag t0">T0</span>
        </div>

        {/* WI-FI Card */}
        <div className="quick-white-box">
          <div className="quick-sec-label">WI-FI</div>
          <button
            type="button"
            className={`quick-net-row ${selectedWifi === 'Aether-Lab 6E' ? 'is-active' : ''}`}
            onClick={() => setSelectedWifi('Aether-Lab 6E')}
          >
            <span className="quick-net-left">
              <IconWifi size={15} />
              <span>Aether-Lab 6E</span>
            </span>
            {selectedWifi === 'Aether-Lab 6E' && (
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, fontSize: 12.5, fontWeight: 600, color: '#059669' }}>
                <IconCheck size={13} />
                Bağlı
              </span>
            )}
          </button>

          <button
            type="button"
            className={`quick-net-row ${selectedWifi === 'Ofis-5G' ? 'is-active' : ''}`}
            onClick={() => setSelectedWifi('Ofis-5G')}
          >
            <span className="quick-net-left">
              <IconWifi size={15} />
              <span>Ofis-5G</span>
            </span>
            <IconLock size={14} />
          </button>

          <button
            type="button"
            className={`quick-net-row ${selectedWifi === 'Misafir' ? 'is-active' : ''}`}
            onClick={() => setSelectedWifi('Misafir')}
          >
            <span className="quick-net-left">
              <IconWifi size={15} />
              <span>Misafir</span>
            </span>
          </button>
        </div>

        {/* BLUETOOTH SES Card */}
        <div className="quick-white-box">
          <div className="quick-sec-label">BLUETOOTH SES</div>
          <button
            type="button"
            className={`quick-net-row ${selectedAudio === 'bt' ? 'is-active' : ''}`}
            onClick={() => setSelectedAudio('bt')}
          >
            <span className="quick-net-left">
              <IconBluetooth size={15} />
              <span>Sony WH-1000XM5</span>
            </span>
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
              <span className="tier-tag t1" style={{ fontSize: 10.5 }}>LDAC</span>
              <span className={`radio-dot ${selectedAudio === 'bt' ? 'is-on' : ''}`} />
            </span>
          </button>

          <button
            type="button"
            className={`quick-net-row ${selectedAudio === 'speaker' ? 'is-active' : ''}`}
            onClick={() => setSelectedAudio('speaker')}
          >
            <span className="quick-net-left">
              <IconSpeaker size={15} />
              <span>Dahili hoparlör</span>
            </span>
            <span className={`radio-dot ${selectedAudio === 'speaker' ? 'is-on' : ''}`} />
          </button>
        </div>

        {/* PipeWire AEC Toggle Card */}
        <div className="quick-white-box" style={{ flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 11 }}>
            <IconMic size={16} />
            <div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>PipeWire AEC</div>
              <div style={{ fontSize: 12, color: '#64748b' }}>
                {aecEnabled ? 'Yankı engelleme açık' : 'Yankı engelleme kapalı'}
              </div>
            </div>
          </div>
          <button
            type="button"
            className={`toggle-switch ${aecEnabled ? 'is-on' : ''}`}
            onClick={() => setAecEnabled((p) => !p)}
            role="switch"
            aria-checked={aecEnabled}
            aria-label="PipeWire AEC"
          >
            <span className="toggle-thumb" />
          </button>
        </div>

        {/* Brightness & Volume Sliders Card */}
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
              Düşük Pil &lt;%20
            </button>
          </div>
          <div style={{ fontSize: 11.5, color: '#64748b' }}>
            Pil %20&apos;nin altına inince otomatik açılır
          </div>
        </div>
      </div>
    </div>
  );
};
