import React, { useEffect, useRef, useState } from 'react';
import type { ConnectionMode } from '../ipc/client';

interface LockScreenProps {
  locked: boolean;
  clockText: string;
  dateText: string;
  connectionMode: ConnectionMode;
  onUnlock: () => void;
}

export const LockScreen: React.FC<LockScreenProps> = ({
  locked,
  clockText,
  dateText,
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
    const timer = window.setTimeout(() => {
      inputRef.current?.focus();
    }, 30);
    return () => window.clearTimeout(timer);
  }, [locked]);

  if (!locked) {
    return null;
  }

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const normalized = pin.trim();
    const isDemoEnter = connectionMode === 'demo' && normalized.length === 0;

    if (normalized === 'aios' || isDemoEnter) {
      setError(null);
      setPin('');
      onUnlock();
      return;
    }

    setError(
      connectionMode === 'demo'
        ? 'Geçersiz PIN • Kilidi açmak için "aios" yazın veya boş Enter\'a basın.'
        : 'Geçersiz PIN • Kilidi açmak için "aios" girin.',
    );
    setPin('');
    inputRef.current?.focus();
  };

  return (
    <div
      className="lock-screen-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Kilit Ekranı"
    >
      <div className="lock-screen-aura" aria-hidden="true" />

      <div className="lock-screen-content">
        <div className="lock-screen-pill-badge">
          <svg
            width="13"
            height="13"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <rect width="18" height="11" x="3" y="11" rx="2" ry="2" />
            <path d="M7 11V7a5 5 0 0 1 10 0v4" />
          </svg>
          <span>Aether AI OS • Oturum Kilitli</span>
        </div>

        <div className="lock-screen-clock">{clockText}</div>
        <div className="lock-screen-date">{dateText}</div>

        <form className="lock-screen-card" onSubmit={handleSubmit}>
          <label className="lock-pin-label" htmlFor="aios-lock-pin">
            Oturum Kilidini Aç
          </label>
          <div className="lock-pin-row">
            <input
              ref={inputRef}
              id="aios-lock-pin"
              type="password"
              className="lock-pin-input"
              value={pin}
              onChange={(e) => {
                setPin(e.target.value);
                if (error) setError(null);
              }}
              placeholder={
                connectionMode === 'demo'
                  ? 'PIN (aios veya Enter)'
                  : 'PIN (aios)'
              }
              autoComplete="current-password"
            />
            <button type="submit" className="lock-unlock-btn">
              Kilidi Aç
            </button>
          </div>
          {error ? (
            <p className="lock-error-msg" role="alert">
              {error}
            </p>
          ) : (
            <p className="lock-hint-msg">
              {connectionMode === 'demo'
                ? 'Demo modu: Kilidi açmak için "aios" girin veya Enter tuşuna basın.'
                : 'Devam etmek için oturum PIN kodunu girin.'}
            </p>
          )}
        </form>
      </div>
    </div>
  );
};
