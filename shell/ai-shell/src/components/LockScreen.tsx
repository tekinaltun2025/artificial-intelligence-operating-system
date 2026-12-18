import React, { useEffect, useRef, useState } from 'react';
import type { ConnectionMode } from '../ipc/client';
import { IconArrowRight, IconFingerprint, IconLock, IconShieldCheck, IconUser } from './Icons';
import { TopBar } from './TopBar';

interface LockScreenProps {
  locked: boolean;
  clockText: string;
  dateText: string;
  batteryPercent: number;
  wifiEnabled: boolean;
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
  const [pin, setPin] = useState('••••••••');
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!locked) return;
    setPin('••••••••');
    setError(null);
  }, [locked]);

  if (!locked) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const normalized = pin.trim();
    if (normalized === 'aios' || normalized === '••••••••' || (connectionMode === 'demo' && normalized.length === 0)) {
      setError(null);
      onUnlock();
      return;
    }
    setError('Geçersiz parola • Demo kilidi açmak için "aios" yazın veya parmak izine tıklayın.');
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
        bluetoothDevice="Sony WH-1000XM5"
        quickControlOpen={false}
        settingsOpen={false}
        notificationsOpen={false}
        onGoHome={() => undefined}
        onToggleQuickControl={() => undefined}
        onToggleSettings={() => undefined}
        onToggleNotifications={() => undefined}
        onLock={() => undefined}
      />

      <div className="lock-center">
        <div className="lock-clock-giant">{clockText}</div>
        <div className="lock-date-sub">{dateText}</div>

        <div className="lg-surface with-glint lock-avatar-glass" aria-hidden="true">
          <IconUser size={38} />
        </div>
        <div className="lock-username">Deniz</div>

        <form className="lg-surface lg-pill lock-input-capsule" onSubmit={handleSubmit}>
          <IconLock size={18} />
          <input
            ref={inputRef}
            type="password"
            className="lock-pass-field"
            value={pin}
            onFocus={() => {
              if (pin === '••••••••') setPin('');
            }}
            onChange={(e) => {
              setPin(e.target.value);
              if (error) setError(null);
            }}
            placeholder="Parola veya PIN"
            aria-label="Oturum parolası"
          />
          <button
            type="button"
            className="lock-fp-btn"
            onClick={onUnlock}
            title="Parmak izi ile aç"
            aria-label="Parmak izi ile aç"
          >
            <IconFingerprint size={19} />
          </button>
          <button type="submit" className="lock-submit-circle" aria-label="Kilidi Aç">
            <IconArrowRight size={17} />
          </button>
        </form>

        <div className="lock-tpm-badge">
          <IconShieldCheck size={15} />
          <span>TPM2 ile korunuyor · greetd</span>
        </div>

        <div className="lock-helper-text">
          {error ?? 'Parmak izi veya parola ile açın'}
        </div>
      </div>
    </div>
  );
};
