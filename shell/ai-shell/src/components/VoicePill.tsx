import React from 'react';
import type { ShellUxState, VoiceState } from '../types/protocol';

interface VoicePillProps {
  uxState: ShellUxState;
  voiceState: VoiceState;
  partialTranscript: string;
  pttActive: boolean;
  wakeWordEnabled: boolean;
  onPttStart: () => void;
  onPttStop: () => void;
  onBargeIn: () => void;
  onOpenPalette: () => void;
}

const WAVE_BARS = [0.35, 0.72, 0.96, 0.64, 0.88, 0.48, 0.78, 0.42];

export const VoicePill: React.FC<VoicePillProps> = ({
  uxState,
  voiceState,
  partialTranscript,
  pttActive,
  wakeWordEnabled,
  onPttStart,
  onPttStop,
  onBargeIn,
  onOpenPalette,
}) => {
  const isListening = uxState === 'listening' || voiceState === 'listening' || pttActive;
  const isStreaming = uxState === 'streaming' || voiceState === 'speaking' || voiceState === 'processing';

  return (
    <div className={`voice-pill-dock ${isListening ? 'is-listening' : ''} ${isStreaming ? 'is-streaming' : ''}`}>
      <div className="voice-pill-glass">
        <button
          type="button"
          className={`ptt-orb ${isListening ? 'active' : ''} ${isStreaming ? 'streaming' : ''}`}
          onPointerDown={(e) => {
            e.preventDefault();
            onPttStart();
          }}
          onPointerUp={(e) => {
            e.preventDefault();
            onPttStop();
          }}
          onPointerLeave={() => {
            if (pttActive) onPttStop();
          }}
          title="Basılı Tut: Konuş (AltRight)"
          aria-label="Bas Konuş Mikrofon"
        >
          <span className="ptt-orb-ring" />
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round">
            <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
            <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
            <line x1="12" x2="12" y1="19" y2="22" />
          </svg>
        </button>

        <div className="voice-pill-status">
          {isListening || isStreaming ? (
            <div className="waveform-row" aria-live="polite">
              <div className="waveform-bars" aria-hidden="true">
                {WAVE_BARS.map((height, idx) => (
                  <span
                    key={idx}
                    className={`wave-bar ${isListening ? 'listening' : 'streaming'}`}
                    style={{
                      animationDelay: `${idx * 75}ms`,
                      ['--bar-scale' as string]: height,
                    }}
                  />
                ))}
              </div>
              <span className="voice-transcript-live">
                {partialTranscript || (isListening ? 'Dinleniyor... (AltRight bırakınca gönderilir)' : 'Yanıt akıyor...')}
              </span>
            </div>
          ) : (
            <div className="voice-idle-copy">
              <span className="voice-idle-title">
                {wakeWordEnabled ? 'Ambient Dinleme Hazır' : 'Pil Tasarrufu • PTT Modu'}
              </span>
              <span className="voice-idle-hint">
                <kbd>Right Alt</kbd> basılı tut • <kbd>Ctrl+K</kbd> sessiz palet
              </span>
            </div>
          )}
        </div>

        <div className="voice-pill-actions">
          {(isListening || isStreaming) && (
            <button
              type="button"
              className="barge-in-btn"
              onClick={onBargeIn}
              title="Anında Kes (Barge-in / Esc)"
            >
              <span className="barge-dot" />
              Kes
            </button>
          )}
          <button
            type="button"
            className="palette-trigger-btn"
            onClick={onOpenPalette}
            title="Sessiz Klavye Paleti (Ctrl+K)"
          >
            <kbd>Ctrl+K</kbd>
          </button>
        </div>
      </div>
    </div>
  );
};
