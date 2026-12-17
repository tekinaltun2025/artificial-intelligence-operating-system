import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { CardRenderer } from './components/CardRenderer';
import { EmbeddedSurfaceFrame } from './components/EmbeddedSurfaceFrame';
import { VoicePill } from './components/VoicePill';
import { AiosIpcClient, DEMO_SCENARIOS, type ConnectionMode } from './ipc/client';
import type {
  AgentResponse,
  ApprovalToken,
  Card,
  CardAction,
  EmbeddedSurface,
  ShellUxState,
  SurfaceMode,
  VoiceState,
} from './types/protocol';

interface PendingApproval {
  action: CardAction;
  card: Card;
}

interface LivePushToast {
  id: number;
  kind: 'tts_interrupted' | 'state_changed';
  message: string;
  fading: boolean;
}

function extractMemorySearchQuery(input: string): string | null {
  const trimmed = input.trim();
  const slashMatch = /^\/search\s+(.+)$/i.exec(trimmed);
  if (slashMatch) {
    return slashMatch[1].trim();
  }
  const naturalMatch = /^ara\s+(.+)$/i.exec(trimmed);
  if (naturalMatch) {
    return naturalMatch[1].trim();
  }
  return null;
}

function buildApprovalToken(action: CardAction): ApprovalToken {
  const randomHex = Math.random().toString(16).slice(2, 10);
  return {
    token_id: `tok-${Date.now()}-${randomHex}`,
    action: action.tool ?? action.id,
    target: action.target ?? '*',
    tier: 2,
    issued_at: new Date().toISOString(),
    signature: `ed25519:local-user-${randomHex}`,
  };
}

export const App: React.FC = () => {
  const ipc = useMemo(() => new AiosIpcClient(), []);
  const [connectionMode, setConnectionMode] = useState<ConnectionMode>('demo');
  const [uxState, setUxState] = useState<ShellUxState>('ambient');
  const [voiceState, setVoiceState] = useState<VoiceState>('idle');
  const [pttActive, setPttActive] = useState(false);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);
  const [batteryPercent, setBatteryPercent] = useState(84);
  const [partialTranscript, setPartialTranscript] = useState('');
  const [spokenText, setSpokenText] = useState('');
  const [silentResponse, setSilentResponse] = useState(false);

  const [cards, setCards] = useState<Card[]>([]);
  const [surfaceMode, setSurfaceMode] = useState<SurfaceMode>('ambient');
  const [embeddedSurface, setEmbeddedSurface] = useState<EmbeddedSurface | null>(null);
  const [railCollapsed, setRailCollapsed] = useState(false);

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState('');
  const [pendingApproval, setPendingApproval] = useState<PendingApproval | null>(null);
  const [approvalChecked, setApprovalChecked] = useState(false);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);
  const [livePushToast, setLivePushToast] = useState<LivePushToast | null>(null);
  const [clockText, setClockText] = useState(() =>
    new Date().toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }),
  );
  const [dateText, setDateText] = useState(() =>
    new Date().toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long' }),
  );

  const pttHoldTimerRef = useRef<number | null>(null);
  const streamTimerRef = useRef<number | null>(null);
  const pushToastFadeTimerRef = useRef<number | null>(null);
  const pushToastClearTimerRef = useRef<number | null>(null);
  const paletteInputRef = useRef<HTMLInputElement | null>(null);
  const preApprovalUxRef = useRef<ShellUxState>('card_canvas');

  const triggerLivePushToast = useCallback(
    (kind: LivePushToast['kind'], message: string) => {
      if (pushToastFadeTimerRef.current) {
        window.clearTimeout(pushToastFadeTimerRef.current);
      }
      if (pushToastClearTimerRef.current) {
        window.clearTimeout(pushToastClearTimerRef.current);
      }
      const id = Date.now();
      setLivePushToast({ id, kind, message, fading: false });
      pushToastFadeTimerRef.current = window.setTimeout(() => {
        setLivePushToast((curr) => (curr && curr.id === id ? { ...curr, fading: true } : curr));
      }, 2600);
      pushToastClearTimerRef.current = window.setTimeout(() => {
        setLivePushToast((curr) => (curr && curr.id === id ? null : curr));
      }, 3300);
    },
    [],
  );

  // Update clock once every 15s
  useEffect(() => {
    const id = window.setInterval(() => {
      const now = new Date();
      setClockText(now.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
      setDateText(now.toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long' }));
    }, 15000);
    return () => window.clearInterval(id);
  }, []);

  // Connect JSON-RPC 2.0 client & subscribe to live notifications
  useEffect(() => {
    const unsubConn = ipc.onConnectionChange((mode) => {
      setConnectionMode(mode);
      if (mode === 'live') {
        void ipc
          .getVoiceState()
          .then((state) => {
            if (state.state) setVoiceState(state.state);
            if (typeof state.wake_word_enabled === 'boolean') {
              setWakeWordEnabled(state.wake_word_enabled);
            }
            if (typeof state.battery_percent === 'number') {
              setBatteryPercent(state.battery_percent);
            }
          })
          .catch(() => {
            // Keep current defaults if voiced is not yet reachable
          });
      }
    });

    const unsubNotif = ipc.onNotification((note) => {
      switch (note.method) {
        case 'voice.state_changed': {
          const p = note.params as {
            state?: VoiceState;
            wake_word_enabled?: boolean;
            battery_percent?: number;
          };
          if (p.state) setVoiceState(p.state);
          if (typeof p.wake_word_enabled === 'boolean') setWakeWordEnabled(p.wake_word_enabled);
          if (typeof p.battery_percent === 'number') setBatteryPercent(p.battery_percent);
          const stateLabel = p.state ?? 'updated';
          const batteryNote =
            typeof p.battery_percent === 'number' && p.battery_percent < 20
              ? ' • Wake-Word PAUSED <20%'
              : p.wake_word_enabled === false
                ? ' • Wake-Word PAUSED'
                : '';
          triggerLivePushToast('state_changed', `voice.state_changed • ${stateLabel}${batteryNote}`);
          break;
        }
        case 'voice.transcript_partial':
          setPartialTranscript(String(note.params.text ?? ''));
          break;
        case 'voice.transcript_final':
          setPartialTranscript(String(note.params.text ?? ''));
          break;
        case 'voice.tts_interrupted': {
          const reason = String(note.params.reason ?? 'barge-in');
          const elapsed =
            typeof note.params.elapsed_ms === 'number' ? ` (${note.params.elapsed_ms}ms)` : '';
          triggerLivePushToast('tts_interrupted', `TTS kesildi • ${reason}${elapsed}`);
          break;
        }
        case 'policy.audit_event': {
          const p = note.params as { action?: string; decision?: string; tier?: number };
          setStatusNotice(`Denetim: ${p.action ?? 'eylem'} • Tier ${p.tier ?? 0} → ${p.decision ?? 'ok'}`);
          break;
        }
        default:
          break;
      }
    });

    ipc.connect();
    return () => {
      if (pushToastFadeTimerRef.current) window.clearTimeout(pushToastFadeTimerRef.current);
      if (pushToastClearTimerRef.current) window.clearTimeout(pushToastClearTimerRef.current);
      unsubConn();
      unsubNotif();
      ipc.disconnect();
    };
  }, [ipc, triggerLivePushToast]);

  // Auto-clear transient status notices
  useEffect(() => {
    if (!statusNotice) return;
    const id = window.setTimeout(() => setStatusNotice(null), 4000);
    return () => window.clearTimeout(id);
  }, [statusNotice]);

  // Focus command palette input when opened
  useEffect(() => {
    if (paletteOpen) {
      window.setTimeout(() => paletteInputRef.current?.focus(), 10);
    }
  }, [paletteOpen]);

  const applyAgentResponse = useCallback((resp: AgentResponse, isSilent: boolean) => {
    setCards(resp.cards);
    setSpokenText(resp.spoken_text);
    setSilentResponse(isSilent);
    setSurfaceMode(resp.surface_mode);
    setEmbeddedSurface(resp.embedded_surface ?? null);
    setRailCollapsed(false);

    const approvalCard = resp.cards.find((c) => c.type === 'approval');
    if (approvalCard && approvalCard.actions && approvalCard.actions.length > 0) {
      const tier2Action =
        approvalCard.actions.find((a) => a.tier === 2) ?? approvalCard.actions[0];
      preApprovalUxRef.current = 'card_canvas';
      setApprovalChecked(false);
      setPendingApproval({ action: tier2Action, card: approvalCard });
      setUxState('approval');
      setVoiceState('idle');
      return;
    }

    if (
      (resp.surface_mode === 'split' || resp.surface_mode === 'immersive') &&
      resp.embedded_surface
    ) {
      setUxState('embedded_split');
    } else if (resp.cards.length > 0) {
      setUxState('card_canvas');
    } else {
      setUxState('ambient');
    }
    setVoiceState(isSilent || !resp.spoken_text ? 'idle' : 'speaking');

    if (!isSilent && resp.spoken_text) {
      window.setTimeout(() => {
        setVoiceState((curr) => (curr === 'speaking' ? 'idle' : curr));
      }, 2400);
    }
  }, []);

  const executeTurn = useCallback(
    async (utterance: string, silentMode: boolean) => {
      const trimmed = utterance.trim();
      if (!trimmed) return;

      if (streamTimerRef.current) {
        window.clearTimeout(streamTimerRef.current);
      }

      setPaletteOpen(false);
      setPaletteQuery('');
      setUxState('streaming');
      setVoiceState('processing');
      setPartialTranscript(trimmed);

      const memoryQuery = extractMemorySearchQuery(trimmed);
      if (memoryQuery !== null) {
        try {
          const hits = await ipc.searchMemory(memoryQuery, 5);
          const response: AgentResponse = {
            turn_id: `mem-${Date.now()}`,
            surface_mode: 'ambient',
            spoken_text: silentMode
              ? ''
              : `"${memoryQuery}" için ${hits.length} bellek sonucu bulundu.`,
            embedded_surface: null,
            cards: [
              {
                id: `card-memory-search-${Date.now()}`,
                type: 'action_list',
                title: `Bellek Araması: "${memoryQuery}"`,
                subtitle: `memoryd • ${hits.length} sonuç (${connectionMode === 'live' ? 'LIVE WS' : 'DEMO'})`,
                status: hits.length > 0 ? 'ready' : 'empty',
                body:
                  hits.length > 0
                    ? 'Açmak veya incelemek istediğiniz dosya sonucuna tıklayın.'
                    : `"${memoryQuery}" ile eşleşen yerel bellek kaydı bulunamadı.`,
                actions: hits.map((hit, idx) => ({
                  id: `mem-hit-${hit.id || idx}`,
                  label: hit.title || hit.path,
                  tier: 0,
                  tool: 'memory.open',
                  target: hit.path,
                  snippet: hit.snippet,
                })),
              },
            ],
          };
          streamTimerRef.current = window.setTimeout(() => {
            applyAgentResponse(response, silentMode);
          }, 160);
        } catch (err) {
          const errMsg = err instanceof Error ? err.message : 'Bellek araması başarısız';
          setStatusNotice(`Bellek araması hatası: ${errMsg}`);
          setVoiceState('idle');
          setUxState(cards.length > 0 ? (embeddedSurface ? 'embedded_split' : 'card_canvas') : 'ambient');
        }
        return;
      }

      try {
        const response = await ipc.submitTurn({
          utterance: trimmed,
          silent_mode: silentMode,
        });

        streamTimerRef.current = window.setTimeout(() => {
          applyAgentResponse(response, silentMode);
        }, 260);
      } catch (err) {
        const errMsg = err instanceof Error ? err.message : 'Ajan isteği başarısız';
        setStatusNotice(`IPC hatası: ${errMsg}`);
        setVoiceState('idle');
        setUxState(cards.length > 0 ? (embeddedSurface ? 'embedded_split' : 'card_canvas') : 'ambient');
      }
    },
    [applyAgentResponse, cards.length, connectionMode, embeddedSurface, ipc],
  );

  const handlePttStart = useCallback(() => {
    if (pttActive) return;
    setPttActive(true);
    setUxState('listening');
    setPartialTranscript('Dinleniyor...');
    void ipc.pttStart();

    if (pttHoldTimerRef.current) window.clearTimeout(pttHoldTimerRef.current);
    pttHoldTimerRef.current = window.setTimeout(() => {
      setPartialTranscript("Bluetooth kulaklığı bağla ve geçen haftaki sözleşme PDF'ini özetle");
    }, 380);
  }, [ipc, pttActive]);

  const handlePttStop = useCallback(() => {
    if (!pttActive) return;
    setPttActive(false);
    if (pttHoldTimerRef.current) {
      window.clearTimeout(pttHoldTimerRef.current);
      pttHoldTimerRef.current = null;
    }
    void ipc.pttStop();

    const captured =
      partialTranscript && partialTranscript !== 'Dinleniyor...'
        ? partialTranscript
        : "Bluetooth kulaklığı bağla ve geçen haftaki sözleşme PDF'ini özetle";
    void executeTurn(captured, false);
  }, [executeTurn, ipc, partialTranscript, pttActive]);

  const handleBargeIn = useCallback(() => {
    if (streamTimerRef.current) {
      window.clearTimeout(streamTimerRef.current);
      streamTimerRef.current = null;
    }
    if (pttHoldTimerRef.current) {
      window.clearTimeout(pttHoldTimerRef.current);
      pttHoldTimerRef.current = null;
    }
    setPttActive(false);
    setPartialTranscript('');
    void ipc.bargeIn();
    setUxState(cards.length > 0 ? (embeddedSurface ? 'embedded_split' : 'card_canvas') : 'ambient');
  }, [cards.length, embeddedSurface, ipc]);

  // Global keyboard shortcuts: AltRight PTT hold, Ctrl+K silent palette, Escape barge-in
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
        return;
      }

      if (e.code === 'AltRight' && !e.repeat) {
        e.preventDefault();
        handlePttStart();
        return;
      }

      if (e.key === 'Escape') {
        if (paletteOpen) {
          setPaletteOpen(false);
          return;
        }
        if (pendingApproval) {
          setPendingApproval(null);
          setApprovalChecked(false);
          setUxState(preApprovalUxRef.current);
          return;
        }
        if (uxState === 'listening' || uxState === 'streaming' || voiceState === 'speaking') {
          handleBargeIn();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === 'AltRight') {
        e.preventDefault();
        handlePttStop();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [handleBargeIn, handlePttStart, handlePttStop, paletteOpen, pendingApproval, uxState, voiceState]);

  const handleSurfaceModeChange = useCallback(
    (nextMode: SurfaceMode) => {
      setSurfaceMode(nextMode);
      void ipc.sendSurfaceCommand({ action: 'set_mode', mode: nextMode });
      if (nextMode === 'ambient') {
        setEmbeddedSurface(null);
        setUxState(cards.length > 0 ? 'card_canvas' : 'ambient');
      } else if (embeddedSurface) {
        setUxState('embedded_split');
      }
    },
    [cards.length, embeddedSurface, ipc],
  );

  const handleCardAction = useCallback(
    (action: CardAction, card: Card) => {
      if (action.tool === 'surface.command' && (action.target === 'immersive' || action.target === 'ambient' || action.target === 'split')) {
        handleSurfaceModeChange(action.target);
        return;
      }

      if (action.tier === 2) {
        preApprovalUxRef.current = uxState === 'approval' ? 'card_canvas' : uxState;
        setApprovalChecked(false);
        setPendingApproval({ action, card });
        setUxState('approval');
        return;
      }

      if (action.tool === 'memory.open' && action.target) {
        setStatusNotice(`Bellek kaydı açıldı: ${action.target}`);
        return;
      }

      setStatusNotice(`Çalıştırıldı (Tier ${action.tier}): ${action.label}`);
    },
    [handleSurfaceModeChange, uxState],
  );

  const handleConfirmTier2 = useCallback(async () => {
    if (!pendingApproval || !approvalChecked) return;
    const { action } = pendingApproval;
    const token = buildApprovalToken(action);
    setPendingApproval(null);
    setApprovalChecked(false);
    setUxState('streaming');

    const response = await ipc.approveAction(action, token);
    applyAgentResponse(response, true);
  }, [applyAgentResponse, approvalChecked, ipc, pendingApproval]);

  const handleDenyTier2 = useCallback(() => {
    if (!pendingApproval) return;
    const deniedLabel = pendingApproval.action.label;
    setPendingApproval(null);
    setApprovalChecked(false);
    setStatusNotice(`İptal edildi: ${deniedLabel}`);
    setUxState(embeddedSurface ? 'embedded_split' : cards.length > 0 ? 'card_canvas' : 'ambient');
  }, [cards.length, embeddedSurface, pendingApproval]);

  const isPowerSave = batteryPercent < 20;
  const wakeWordPaused = !wakeWordEnabled || isPowerSave;
  const wakeWordLabel = isPowerSave
    ? 'Wake-Word PAUSED <20%'
    : wakeWordEnabled
      ? 'Wake-Word ON'
      : 'Wake-Word PAUSED <20%';
  const paletteMemoryQuery = extractMemorySearchQuery(paletteQuery);

  const filteredScenarios = DEMO_SCENARIOS.filter((s) => {
    const q = paletteQuery.trim().toLocaleLowerCase('tr-TR');
    if (!q) return true;
    return (
      s.label.toLocaleLowerCase('tr-TR').includes(q) ||
      s.prompt.toLocaleLowerCase('tr-TR').includes(q)
    );
  });

  return (
    <main
      className={`ai-shell-root state-${uxState} mode-${surfaceMode} ${isPowerSave ? 'power-save' : ''}`}
      data-power-mode={isPowerSave ? 'low' : 'normal'}
    >
      {/* Ambient neural aura backdrop (purely CSS, zero desktop chrome) */}
      <div className="ambient-aura" aria-hidden="true" />

      {/* Minimal top Live Status & Notification Strip (NOT a taskbar or window bar) */}
      {surfaceMode !== 'immersive' && (
        <header className="ambient-telemetry-bar">
          <div className="telemetry-left">
            <span className={`conn-indicator conn-${connectionMode}`}>
              <span className="conn-dot" />
              {connectionMode === 'live'
                ? 'LIVE WS'
                : connectionMode === 'connecting'
                  ? 'CONNECTING'
                  : 'DEMO'}
            </span>
            <span className={`telemetry-chip wake-word-chip ${wakeWordPaused ? 'is-paused' : 'is-on'}`}>
              {wakeWordLabel}
            </span>
            <span className="telemetry-chip">PipeWire AEC</span>
            <span className="telemetry-chip">UX: {uxState}</span>
          </div>

          <div className="telemetry-notify-strip" aria-live="polite">
            {livePushToast && (
              <div
                key={livePushToast.id}
                className={`live-push-pill kind-${livePushToast.kind} ${livePushToast.fading ? 'is-fading' : ''}`}
                role="status"
              >
                <span className="live-push-dot" />
                <span>{livePushToast.message}</span>
              </div>
            )}
          </div>

          <div className="telemetry-right">
            {uxState !== 'ambient' && (
              <button
                type="button"
                className="ambient-reset-btn"
                onClick={() => {
                  setSurfaceMode('ambient');
                  setEmbeddedSurface(null);
                  setCards([]);
                  setSpokenText('');
                  setUxState('ambient');
                }}
              >
                Ambient Kanvasa Dön
              </button>
            )}
            <span className={`telemetry-chip battery-chip ${batteryPercent < 20 ? 'is-low' : ''}`}>
              Pil %{batteryPercent}
            </span>
            <span className="telemetry-clock">{clockText}</span>
          </div>
        </header>
      )}

      {/* Transient audit / interrupt pill */}
      {statusNotice && (
        <div className="status-toast" role="status">
          {statusNotice}
        </div>
      )}

      {/* Main dynamic canvas by UX State */}
      <section className="canvas-stage">
        {uxState === 'embedded_split' && embeddedSurface ? (
          <EmbeddedSurfaceFrame
            surface={embeddedSurface}
            surfaceMode={surfaceMode}
            cards={cards}
            railCollapsed={railCollapsed}
            onToggleRail={() => setRailCollapsed((prev) => !prev)}
            onChangeMode={handleSurfaceModeChange}
            onCardAction={handleCardAction}
          />
        ) : uxState === 'ambient' ? (
          <div className="ambient-centerpiece">
            <div className="ambient-clock-hero">{clockText}</div>
            <div className="ambient-date-sub">{dateText}</div>
            <p className="ambient-tagline">
              Masaüstü yok, pencere karmaşası yok. Konuşun veya sessiz komut paletini açın.
            </p>

            <div className="demo-scenarios-grid">
              {DEMO_SCENARIOS.map((scenario) => (
                <button
                  key={scenario.id}
                  type="button"
                  className="scenario-chip"
                  onClick={() => void executeTurn(scenario.prompt, false)}
                >
                  <span className="scenario-badge">{scenario.badge}</span>
                  <span className="scenario-title">{scenario.label}</span>
                  <span className="scenario-prompt">“{scenario.prompt}”</span>
                </button>
              ))}
            </div>
          </div>
        ) : (
          <div className="card-canvas-container">
            {(spokenText || partialTranscript) && (
              <div className="turn-utterance-banner">
                <span className="utterance-mode-tag">
                  {silentResponse ? 'Sessiz Mod (Ses Çıkışı Kapalı)' : 'Sesli Yanıt'}
                </span>
                <p className="utterance-copy">
                  {uxState === 'streaming' ? partialTranscript || 'İşleniyor...' : spokenText || partialTranscript}
                </p>
              </div>
            )}

            {uxState === 'streaming' && cards.length === 0 ? (
              <div className="streaming-skeleton-grid" aria-label="Yanıt hazırlanıyor">
                <div className="skeleton-card" />
                <div className="skeleton-card" />
              </div>
            ) : (
              <div className="cards-grid">
                {cards.map((card) => (
                  <CardRenderer key={card.id} card={card} onAction={handleCardAction} />
                ))}
              </div>
            )}
          </div>
        )}
      </section>

      {/* Tier 2 Explicit Approval Modal */}
      {uxState === 'approval' && pendingApproval && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="tier2-modal-title">
          <div className="approval-modal">
            <div className="approval-modal-badge">Tier 2 • Kritik Güvenlik Onayı</div>
            <h2 id="tier2-modal-title">{pendingApproval.card.title}</h2>
            <p className="approval-modal-desc">
              {pendingApproval.card.body ??
                'Bu eylem yüksek riskli (Tier 2) olarak sınıflandırılmıştır ve açık onayınız olmadan yürütülemez.'}
            </p>

            <div className="approval-target-box">
              <div>
                <span className="target-meta-label">Eylem</span>
                <code>{pendingApproval.action.label}</code>
              </div>
              <div>
                <span className="target-meta-label">Araç</span>
                <code>{pendingApproval.action.tool ?? pendingApproval.action.id}</code>
              </div>
              <div>
                <span className="target-meta-label">Hedef</span>
                <code>{pendingApproval.action.target ?? 'Belirtilmedi'}</code>
              </div>
            </div>

            <label className="approval-confirm-check">
              <input
                type="checkbox"
                checked={approvalChecked}
                onChange={(e) => setApprovalChecked(e.target.checked)}
              />
              <span>
                Bu işlemin etkilerini anlıyorum ve denetim günlüğüne kaydedilerek yürütülmesini onaylıyorum.
              </span>
            </label>

            <div className="approval-modal-actions">
              <button type="button" className="approval-deny-btn" onClick={handleDenyTier2}>
                Vazgeç / Reddet
              </button>
              <button
                type="button"
                className="approval-confirm-btn"
                disabled={!approvalChecked}
                onClick={() => void handleConfirmTier2()}
              >
                İmzala ve Yürüt
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Ctrl+K Silent Keyboard Command Palette */}
      {paletteOpen && (
        <div
          className="modal-backdrop modal-backdrop--palette"
          onClick={() => setPaletteOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label="Sessiz Klavye Komut Paleti"
        >
          <div className="command-palette" onClick={(e) => e.stopPropagation()}>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void executeTurn(paletteQuery, true);
              }}
            >
              <div className="palette-input-row">
                <span className="palette-silent-tag">SESSİZ MOD</span>
                <input
                  ref={paletteInputRef}
                  type="text"
                  className="palette-input"
                  value={paletteQuery}
                  onChange={(e) => setPaletteQuery(e.target.value)}
                  placeholder="Sessiz komut, /search <sorgu> veya ara <sorgu> yazın..."
                />
                <kbd>Enter</kbd>
              </div>
            </form>

            <div className="palette-suggestions">
              {paletteMemoryQuery !== null ? (
                <>
                  <div className="palette-section-title">Semantik Bellek Araması (memoryd)</div>
                  <button
                    type="button"
                    className="palette-item palette-item--search"
                    onClick={() => void executeTurn(paletteQuery, true)}
                  >
                    <div>
                      <div className="palette-item-title">Bellekte Ara: “{paletteMemoryQuery}”</div>
                      <div className="palette-item-sub">
                        memory.search JSON-RPC çağrısı ile ilk 5 eşleşme kart olarak açılır
                      </div>
                    </div>
                    <span className="palette-item-badge">memory.search</span>
                  </button>
                </>
              ) : (
                <>
                  <div className="palette-section-title">Hazır Senaryolar &amp; Bellek Komutları</div>
                  <button
                    type="button"
                    className="palette-item palette-item--search"
                    onClick={() => setPaletteQuery('/search sözleşme')}
                  >
                    <div>
                      <div className="palette-item-title">/search &lt;sorgu&gt; veya ara &lt;sorgu&gt;</div>
                      <div className="palette-item-sub">
                        Yerel bellekte dosya &amp; içerik araması yap (örn: /search sözleşme, ara pipewire)
                      </div>
                    </div>
                    <span className="palette-item-badge">memory.search</span>
                  </button>
                  {filteredScenarios.map((scenario) => (
                    <button
                      key={scenario.id}
                      type="button"
                      className="palette-item"
                      onClick={() => void executeTurn(scenario.prompt, true)}
                    >
                      <div>
                        <div className="palette-item-title">{scenario.label}</div>
                        <div className="palette-item-sub">{scenario.prompt}</div>
                      </div>
                      <span className="palette-item-badge">{scenario.badge}</span>
                    </button>
                  ))}
                </>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Floating Voice Pill (hidden only during immersive fullscreen unless hovering/listening) */}
      {surfaceMode !== 'immersive' && (
        <VoicePill
          uxState={uxState}
          voiceState={voiceState}
          partialTranscript={partialTranscript}
          pttActive={pttActive}
          wakeWordEnabled={wakeWordEnabled}
          onPttStart={handlePttStart}
          onPttStop={handlePttStop}
          onBargeIn={handleBargeIn}
          onOpenPalette={() => setPaletteOpen(true)}
        />
      )}
    </main>
  );
};

export default App;
