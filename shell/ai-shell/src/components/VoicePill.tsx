import React from 'react';
import type { ShellUxState, VoiceState } from '../types/protocol';
import { IconCheck, IconMic, IconMicOff } from './Icons';

interface VoicePillProps {
  uxState: ShellUxState;
  voiceState: VoiceState;
  partialTranscript: string;
  spokenText: string;
  pttActive: boolean;
  wakeWordEnabled: boolean;
  silentModeActive?: boolean;
  isSplitContext?: boolean;
  onPttStart: () => void;
  onPttStop: () => void;
  onBargeIn: () => void;
  onOpenPalette: () => void;
}

const SPLIT_WAVE = [
  10, 18, 12, 24, 15, 22, 11, 26, 16, 20, 12, 24, 14, 18, 10, 22, 16, 12, 20, 14, 10,
];

const EXPANDED_WAVE = [
  8, 12, 16, 10, 20, 14, 24, 18, 12, 26, 16, 22, 14, 28, 18, 22, 12, 26, 16, 20,
  14, 24, 18, 12, 22, 16, 20, 12, 18, 14, 16, 10, 14, 10, 8,
];

export const VoicePill: React.FC<VoicePillProps> = ({
  uxState,
  voiceState,
  partialTranscript,
  spokenText,
  pttActive,
  wakeWordEnabled,
  silentModeActive = false,
  isSplitContext = false,
  onPttStart,
  onPttStop,
  onBargeIn,
  onOpenPalette,
}) => {
  const isListening = uxState === 'listening' || voiceState === 'listening' || pttActive;
  const isStreaming = uxState === 'streaming' || voiceState === 'speaking' || voiceState === 'processing';

  // Screen 05: Silent Command Mode bottom pill
  if (silentModeActive) {
    return (
      <div className="voice-dock-fixed">
        <div className="lg-surface lg-pill voice-pill-shell">
          <div className="voice-mic-circle is-muted">
            <IconMicOff size={17} />
          </div>
          <span className="voice-idle-text">Sessiz komut modu — mikrofon kapalı</span>
        </div>
      </div>
    );
  }

  // Screen 04: Expanded Voice Listening & Streaming Overlay (on non-split screens)
  if ((isListening || isStreaming) && !isSplitContext) {
    const answerCopy =
      spokenText ||
      "Sözleşmede 2 risk buldum. Madde 8.2 sözleşme bedelinin %18'i oranında fesih cezası öngörüyor; Madde 12.1 ise verilerin 36 ay AB içinde saklanmasını şart koşuyor. Fesih maddesini şimdi açıyorum";
    const userPrompt =
      partialTranscript && partialTranscript !== 'Dinleniyor...'
        ? partialTranscript
        : 'Tedarik sözleşmesindeki riskleri özetle ve fesih maddesini göster.';

    return (
      <div className="voice-stage-overlay" role="dialog" aria-label="Sesli Dinleme ve Akış">
        <div className="lg-surface lg-voice-active with-glint voice-stage-card">
          <div className="voice-answer-white">
            <div className="voice-answer-head">
              <span className="kicker-text" style={{ color: '#475569' }}>AETHER</span>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontSize: 13, fontWeight: 600, color: '#6d28d9' }}>
                <span className="live-dot violet" />
                Yanıt akıyor
              </span>
            </div>

            <p className="voice-answer-body">
              {answerCopy}
              <span className="stream-cursor" aria-hidden="true" />
            </p>

            <div className="tool-chips-row">
              <span className="tool-exec-pill">
                <IconCheck size={13} />
                <span>pdf.read</span>
                <span className="tier-tag t0">T0</span>
              </span>
              <span className="tool-exec-pill">
                <IconCheck size={13} />
                <span>memoryd.search</span>
                <span className="tier-tag t0">T0</span>
              </span>
              <span className="tool-exec-pill">
                <span style={{ width: 12, height: 12, borderRadius: '50%', border: '2px solid #8b5cf6', borderTopColor: 'transparent', display: 'inline-block' }} />
                <span>risk.score</span>
                <span className="tier-tag t1">T1</span>
              </span>
            </div>
          </div>

          <div className="voice-transcript-strip">
            <span className="voice-speaker-tag">DENİZ</span>
            <span>“{userPrompt}”</span>
          </div>

          <div className="voice-stage-bottom">
            <button
              type="button"
              className="voice-mic-circle"
              style={{ width: 46, height: 46 }}
              onPointerDown={(e) => { e.preventDefault(); onPttStart(); }}
              onPointerUp={(e) => { e.preventDefault(); onPttStop(); }}
              aria-label="Mikrofon"
            >
              <IconMic size={19} />
            </button>

            <div className="wave-bars is-emerald-violet" style={{ flex: 1, justifyContent: 'center' }} aria-hidden="true">
              {EXPANDED_WAVE.map((h, i) => (
                <span key={i} style={{ height: `${h}px`, animationDelay: `${i * 45}ms` }} />
              ))}
            </div>

            <span style={{ fontSize: 13.5, fontWeight: 500, color: '#334155', whiteSpace: 'nowrap' }}>
              Dinliyor · 00:07
            </span>

            <button type="button" className="btn-kes-red" onClick={onBargeIn}>
              <span style={{ width: 9, height: 9, borderRadius: 2, background: '#fff', display: 'inline-block' }} />
              <span>Kes</span>
            </button>

            <button type="button" className="kbd-chip" onClick={onBargeIn} style={{ height: 32, padding: '0 10px' }}>
              Esc
            </button>
          </div>
        </div>
      </div>
    );
  }

  // Screen 02: Split Workspace Active Voice Pill
  if (isSplitContext) {
    const liveCopy =
      partialTranscript && partialTranscript !== 'Dinleniyor...'
        ? partialTranscript
        : 'Sekizinci maddedeki fesih cezasını özetle ve...';
    return (
      <div className="voice-dock-fixed">
        <div className="lg-surface lg-pill with-glint voice-pill-shell is-split-active">
          <button
            type="button"
            className="voice-mic-circle is-violet"
            onPointerDown={(e) => { e.preventDefault(); onPttStart(); }}
            onPointerUp={(e) => { e.preventDefault(); onPttStop(); }}
            aria-label="Sesli komut"
          >
            <IconMic size={17} />
          </button>

          <div className="wave-bars" aria-hidden="true">
            {SPLIT_WAVE.map((h, i) => (
              <span key={i} style={{ height: `${h}px`, animationDelay: `${i * 55}ms` }} />
            ))}
          </div>

          <span style={{ flex: 1, fontSize: 14.5, fontWeight: 600, color: '#0f172a', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
            “{liveCopy}” <span className="stream-cursor" />
          </span>

          <button type="button" className="btn-kes-red" onClick={onBargeIn}>
            <span style={{ width: 9, height: 9, borderRadius: 2, border: '1.8px solid #fff', display: 'inline-block' }} />
            <span>Kes</span>
          </button>

          <button type="button" className="kbd-chip" onClick={onBargeIn} style={{ height: 30 }}>
            Esc
          </button>
        </div>
      </div>
    );
  }

  // Default Idle VoicePill (Screens 01, 08, 09, 12)
  return (
    <div className="voice-dock-fixed">
      <div className="lg-surface lg-pill with-glint voice-pill-shell">
        <button
          type="button"
          className="voice-mic-circle"
          onPointerDown={(e) => { e.preventDefault(); onPttStart(); }}
          onPointerUp={(e) => { e.preventDefault(); onPttStop(); }}
          onPointerLeave={() => { if (pttActive) onPttStop(); }}
          title="Basılı Tut: Konuş (Right Alt)"
          aria-label="Bas Konuş Mikrofon"
        >
          <IconMic size={18} />
        </button>

        <div className="voice-idle-text">
          <span>{wakeWordEnabled ? 'Ambient Dinleme Hazır' : 'Pil Tasarrufu • PTT Modu'}</span>
          <span style={{ color: '#64748b' }}>—</span>
          <span className="kbd-chip">Right Alt</span>
          <span style={{ color: '#64748b' }}>•</span>
          <button
            type="button"
            onClick={onOpenPalette}
            style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}
            title="Sessiz Komut Paletini Aç (Ctrl+K)"
          >
            <span className="kbd-chip">Ctrl</span>
            <span className="kbd-chip">K</span>
          </button>
        </div>
      </div>
    </div>
  );
};
