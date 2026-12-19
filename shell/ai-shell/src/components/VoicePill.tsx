import React from 'react';
import { useI18n } from '../i18n';
import type { ShellUxState, VoiceState } from '../types/protocol';
import { IconMic, IconMicOff } from './Icons';

interface VoicePillProps {
  uxState: ShellUxState;
  voiceState: VoiceState;
  partialTranscript: string;
  spokenText: string;
  pttActive: boolean;
  wakeWordEnabled: boolean;
  silentModeActive?: boolean;
  onPttStart: () => void;
  onPttStop: () => void;
  onBargeIn: () => void;
  onOpenPalette: () => void;
}

const LIVE_WAVE = [10, 18, 12, 24, 15, 22, 11, 26, 16, 20, 12, 24, 14, 18, 10, 22];

export const VoicePill: React.FC<VoicePillProps> = ({
  uxState,
  voiceState,
  partialTranscript,
  spokenText,
  pttActive,
  wakeWordEnabled,
  silentModeActive = false,
  onPttStart,
  onPttStop,
  onBargeIn,
  onOpenPalette,
}) => {
  const { t } = useI18n();
  const isListening = uxState === 'listening' || voiceState === 'listening' || pttActive;
  const isStreaming = uxState === 'streaming' || voiceState === 'speaking' || voiceState === 'processing';

  if (silentModeActive) {
    return (
      <div className="voice-dock-fixed">
        <div className="lg-surface lg-pill voice-pill-shell">
          <div className="voice-mic-circle is-muted">
            <IconMicOff size={17} />
          </div>
          <span className="voice-idle-text">
            {t('Sessiz komut modu — mikrofon kapalı', 'Silent command mode — microphone muted')}
          </span>
        </div>
      </div>
    );
  }

  if (isListening || isStreaming) {
    const liveLabel =
      partialTranscript ||
      spokenText ||
      (isListening ? t('Dinleniyor...', 'Listening...') : t('İşleniyor...', 'Processing...'));
    return (
      <div className="voice-dock-fixed">
        <div className="lg-surface lg-pill lg-voice-active with-glint voice-pill-shell is-split-active">
          <button
            type="button"
            className="voice-mic-circle is-violet"
            onPointerDown={(e) => { e.preventDefault(); onPttStart(); }}
            onPointerUp={(e) => { e.preventDefault(); onPttStop(); }}
            aria-label={t('Mikrofon', 'Microphone')}
          >
            <IconMic size={17} />
          </button>

          <div className="wave-bars is-emerald-violet" aria-hidden="true">
            {LIVE_WAVE.map((h, i) => (
              <span key={i} style={{ height: `${h}px`, animationDelay: `${i * 55}ms` }} />
            ))}
          </div>

          <span style={{ flex: 1, fontSize: 14, fontWeight: 600, color: '#0f172a', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
            {liveLabel}
          </span>

          <button type="button" className="btn-kes-red" onClick={onBargeIn}>
            <span style={{ width: 9, height: 9, borderRadius: 2, background: '#fff', display: 'inline-block' }} />
            <span>{t('Kes', 'Stop')}</span>
          </button>

          <button type="button" className="kbd-chip" onClick={onBargeIn} style={{ height: 30 }}>
            Esc
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="voice-dock-fixed">
      <div className="lg-surface lg-pill with-glint voice-pill-shell">
        <button
          type="button"
          className="voice-mic-circle"
          onPointerDown={(e) => { e.preventDefault(); onPttStart(); }}
          onPointerUp={(e) => { e.preventDefault(); onPttStop(); }}
          onPointerLeave={() => { if (pttActive) onPttStop(); }}
          title={t('Basılı Tut: Konuş (Right Alt)', 'Hold to Talk (Right Alt)')}
          aria-label={t('Bas Konuş Mikrofon', 'Push-to-Talk Microphone')}
        >
          <IconMic size={18} />
        </button>

        <div className="voice-idle-text">
          <span>{wakeWordEnabled ? t('Dinlemeye Hazır', 'Ready to Listen') : t('Bas Konuş Modu', 'Push-to-Talk')}</span>
          <span style={{ color: '#64748b' }}>—</span>
          <span className="kbd-chip">Right Alt</span>
          <span style={{ color: '#64748b' }}>•</span>
          <button
            type="button"
            onClick={onOpenPalette}
            style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}
            title={t('Komut Paleti (Ctrl+K)', 'Command Palette (Ctrl+K)')}
          >
            <span className="kbd-chip">Ctrl</span>
            <span className="kbd-chip">K</span>
          </button>
        </div>
      </div>
    </div>
  );
};
