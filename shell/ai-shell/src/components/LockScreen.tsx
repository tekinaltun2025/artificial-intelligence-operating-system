import React, { useEffect, useRef, useState } from 'react';
import type { ConnectionMode } from '../ipc/client';
import { IconArrowRight, IconLock, IconShieldCheck, IconUser } from './Icons';
import { TopBar } from './TopBar';

interface LockScreenProps {
  locked: boolean;
  clockText: string;
  dateText: string;
  batteryPercent: number | null;
  wifiEnabled: boolean | null;
  connectionMode: ConnectionMode;
  onUnlock: () => void;
}

export const LockScreen: React.FC<LockScreenProps> = ({
  locked,
  clockText,
  dateText,
  batteryPercent,
  wifiEnabled,
  connectionMode,
  onUnlock,
}) => {
  const [pin, setPin] = useState('');
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!locked) return;
    setPin('');
    setError(null);
    window.setTimeout(() => inputRef.current?.focus(), 30);
  }, [locked]);

  if (!locked) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const normalized = pin.trim();
    if (normalized === 'aios' || normalized.length === 0) {
      setError(null);
      setPin('');
      onUnlock();
      return;
    }
    setError('Geçersiz parola (varsayılan: aios)');
    setPin('');
    inputRef.current?.focus();
  };

  return (
    <div className="lock-screen-full" role="dialog" aria-modal="true" aria-label="Kilit Ekranı">
      <TopBar
        minimal
        clockText={clockText}
        batteryPercent={batteryPercent}
        wakeWordEnabled={true}
        wifiEnabled={wifiEnabled}
        bluetoothConnected={null}
        connectionMode={connectionMode}
        quickControlOpen={false}
        settingsOpen={false}
        onGoHome={() => undefined}
        onToggleQuickControl={() => undefined}
        onToggleSettings={() => undefined}
        onLock={() => undefined}
      />

      <div className="lock-center">
        <div className="lock-clock-giant">{clockText}</div>
        <div className="lock-date-sub">{dateText}</div>

        <div className="lg-surface with-glint lock-avatar-glass" aria-hidden="true">
          <IconUser size={38} />
        </div>
        <div className="lock-username">aios</div>

        <form className="lg-surface lg-pill lock-input-capsule" onSubmit={handleSubmit}>
          <IconLock size={18} />
          <input
            ref={inputRef}
            type="password"
            className="lock-pass-field"
            value={pin}
            onChange={(e) => {
              setPin(e.target.value);
              if (error) setError(null);
            }}
            placeholder="Parola (aios)"
            aria-label="Oturum parolası"
          />
          <button type="submit" className="lock-submit-circle" aria-label="Kilidi Aç">
            <IconArrowRight size={17} />
          </button>
        </form>

        <div className="lock-tpm-badge">
          <IconShieldCheck size={15} />
          <span>Aether OS · greetd</span>
        </div>

        {error && <div className="lock-helper-text" style={{ color: '#b91c1c' }}>{error}</div>}
      </div>
    </div>
  );
};
