import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { EmbeddedSurfaceFrame } from './components/EmbeddedSurfaceFrame';
import {
  IconArrowUpRight,
  IconCheck,
  IconCpu,
  IconEdit,
  IconFileText,
  IconGrid,
  IconPlay,
  IconScan,
  IconSearch,
  IconShieldAlert,
  IconShieldCheck,
  IconSun,
  IconTable,
  IconTimer,
  IconTrash,
} from './components/Icons';
import { LockScreen } from './components/LockScreen';
import { NotificationsView } from './components/NotificationsView';
import { OnboardingModal } from './components/OnboardingModal';
import { OnboardingWizard } from './components/OnboardingWizard';
import { QuickControlPopover } from './components/QuickControlPopover';
import { SettingsAuditView } from './components/SettingsAuditView';
import { TopBar } from './components/TopBar';
import { VoicePill } from './components/VoicePill';
import { AiosIpcClient, type ConnectionMode } from './ipc/client';
import type {
  AgentConfig,
  AgentResponse,
  ApprovalToken,
  Card,
  CardAction,
  EmbeddedSurface,
  ShellUxState,
  SurfaceMode,
  SystemTelemetry,
  VoiceState,
} from './types/protocol';

interface PendingApproval {
  action: CardAction;
  card: Card;
}

const DEFAULT_PDF_SURFACE: EmbeddedSurface = {
  app_id: 'org.gnome.Evince',
  target: '/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf',
  layout: 'left_70',
};

const DEFAULT_TIER2_APPROVAL: PendingApproval = {
  card: {
    id: 'tier2-delete-archive',
    type: 'approval',
    title: 'Kalıcı Klasör Silme Onayı',
    body: 'Ajan bu klasörü kalıcı olarak silmek istiyor. İşlem geri alınamaz.',
  },
  action: {
    id: 'delete-2024-backups',
    label: 'Kalıcı Klasör Silme',
    tier: 2,
    tool: 'fs.delete_recursive',
    target: '/home/user/Archive/2024-backups',
  },
};

function buildApprovalToken(action: CardAction): ApprovalToken {
  const randomHex = Math.random().toString(16).slice(2, 10);
  return {
    token_id: `tok-${Date.now()}-${randomHex}`,
    action: action.tool ?? action.id,
    target: action.target ?? '*',
    tier: 2,
    issued_at: new Date().toISOString(),
    signature: `ecdsa-p256:tpm2-${randomHex}`,
  };
}

function getInitialScreenParam(): string | null {
  if (typeof window === 'undefined') return null;
  const params = new URLSearchParams(window.location.search);
  return params.get('screen');
}

export const App: React.FC = () => {
  const ipc = useMemo(() => new AiosIpcClient(), []);
  const initialScreen = useMemo(() => getInitialScreenParam(), []);

  const [connectionMode, setConnectionMode] = useState<ConnectionMode>('demo');
  const [uxState, setUxState] = useState<ShellUxState>(() => {
    if (initialScreen === '02' || initialScreen === '03') return 'embedded_split';
    if (initialScreen === '04') return 'streaming';
    if (initialScreen === '06') return 'approval';
    return 'ambient';
  });
  const [voiceState, setVoiceState] = useState<VoiceState>(() =>
    initialScreen === '04' ? 'listening' : 'idle',
  );
  const [pttActive, setPttActive] = useState(false);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);
  const [batteryPercent, setBatteryPercent] = useState(84);
  const [brightness, setBrightness] = useState(60);
  const [volume, setVolume] = useState(45);
  const [liquidGlassEnabled, setLiquidGlassEnabled] = useState(true);
  const [manualPowerSave, setManualPowerSave] = useState(false);

  const [partialTranscript, setPartialTranscript] = useState(() =>
    initialScreen === '04'
      ? 'Tedarik sözleşmesindeki riskleri özetle ve fesih maddesini göster.'
      : '',
  );
  const [spokenText, setSpokenText] = useState(() =>
    initialScreen === '04'
      ? "Sözleşmede 2 risk buldum. Madde 8.2 sözleşme bedelinin %18'i oranında fesih cezası öngörüyor; Madde 12.1 ise verilerin 36 ay AB içinde saklanmasını şart koşuyor. Fesih maddesini şimdi açıyorum"
      : '',
  );

  const [cards, setCards] = useState<Card[]>([]);
  const [surfaceMode, setSurfaceMode] = useState<SurfaceMode>(() =>
    initialScreen === '03' ? 'immersive' : initialScreen === '02' ? 'split' : 'ambient',
  );
  const [embeddedSurface, setEmbeddedSurface] = useState<EmbeddedSurface | null>(() =>
    initialScreen === '02' || initialScreen === '03'
      ? {
          ...DEFAULT_PDF_SURFACE,
          layout: initialScreen === '03' ? 'fullscreen' : 'left_70',
        }
      : null,
  );
  const [railCollapsed, setRailCollapsed] = useState(false);

  // Overlays & Screens (05, 06, 07, 08, 09, 10, 11, 12)
  const [paletteOpen, setPaletteOpen] = useState(() => initialScreen === '05');
  const [paletteQuery, setPaletteQuery] = useState(() =>
    initialScreen === '05' ? 'sözleşme riskleri' : '',
  );
  const [pendingApproval, setPendingApproval] = useState<PendingApproval | null>(() =>
    initialScreen === '06' ? DEFAULT_TIER2_APPROVAL : null,
  );
  const [approvalChecked, setApprovalChecked] = useState(true);
  const [locked, setLocked] = useState(() => initialScreen === '07');
  const [quickControlOpen, setQuickControlOpen] = useState(() => initialScreen === '08');
  const [notificationsOpen, setNotificationsOpen] = useState(() => initialScreen === '09');
  const [onboardingWizardOpen, setOnboardingWizardOpen] = useState(() => initialScreen === '10');
  const [packagePickerOpen, setPackagePickerOpen] = useState(() => initialScreen === '11');
  const [settingsOpen, setSettingsOpen] = useState(() => initialScreen === '12');

  const [telemetry, setTelemetry] = useState<SystemTelemetry | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  // Use crisp deterministic clock if ?screen= is passed for reference capture, otherwise live TR clock
  const [clockText, setClockText] = useState(() =>
    initialScreen
      ? '14:53'
      : new Date().toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }),
  );
  const [dateText, setDateText] = useState(() => {
    if (initialScreen) return '17 Aralık Perşembe';
    const d = new Date();
    const day = d.getDate();
    const month = d.toLocaleDateString('tr-TR', { month: 'long' });
    const weekday = d.toLocaleDateString('tr-TR', { weekday: 'long' });
    const cap = (s: string) => s.charAt(0).toLocaleUpperCase('tr-TR') + s.slice(1);
    return `${day} ${cap(month)} ${cap(weekday)}`;
  });

  const paletteInputRef = useRef<HTMLInputElement | null>(null);
  const pttHoldTimerRef = useRef<number | null>(null);
  const streamTimerRef = useRef<number | null>(null);

  const closeAllOverlays = useCallback(() => {
    setPaletteOpen(false);
    setQuickControlOpen(false);
    setNotificationsOpen(false);
    setOnboardingWizardOpen(false);
    setPackagePickerOpen(false);
    setSettingsOpen(false);
    setPendingApproval(null);
  }, []);

  const goHome = useCallback(() => {
    closeAllOverlays();
    setSurfaceMode('ambient');
    setEmbeddedSurface(null);
    setVoiceState('idle');
    setUxState('ambient');
  }, [closeAllOverlays]);

  const openContractSplit = useCallback(
    (mode: 'split' | 'immersive' = 'split') => {
      closeAllOverlays();
      setEmbeddedSurface({
        ...DEFAULT_PDF_SURFACE,
        layout: mode === 'immersive' ? 'fullscreen' : 'left_70',
      });
      setSurfaceMode(mode);
      setRailCollapsed(false);
      setUxState('embedded_split');
    },
    [closeAllOverlays],
  );

  const openTier2Approval = useCallback(
    (approval: PendingApproval = DEFAULT_TIER2_APPROVAL) => {
      closeAllOverlays();
      setPendingApproval(approval);
      setApprovalChecked(true);
      setUxState('approval');
    },
    [closeAllOverlays],
  );

  const syncTelemetry = useCallback(() => {
    void ipc
      .getTelemetry()
      .then((tel) => {
        setTelemetry(tel);
        if (typeof tel.battery_percent === 'number' && !initialScreen) {
          setBatteryPercent(tel.battery_percent);
        }
      })
      .catch(() => undefined);
  }, [initialScreen, ipc]);

  useEffect(() => {
    if (initialScreen) return;
    const id = window.setInterval(() => {
      const now = new Date();
      setClockText(now.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
      const day = now.getDate();
      const month = now.toLocaleDateString('tr-TR', { month: 'long' });
      const weekday = now.toLocaleDateString('tr-TR', { weekday: 'long' });
      const cap = (s: string) => s.charAt(0).toLocaleUpperCase('tr-TR') + s.slice(1);
      setDateText(`${day} ${cap(month)} ${cap(weekday)}`);
    }, 15000);
    return () => window.clearInterval(id);
  }, [initialScreen]);

  useEffect(() => {
    const unsubConn = ipc.onConnectionChange((mode) => {
      setConnectionMode(mode);
      if (mode === 'live' || mode === 'demo') syncTelemetry();
    });
    const unsubNotif = ipc.onNotification((note) => {
      if (note.method === 'voice.state_changed') {
        const p = note.params as { state?: VoiceState; wake_word_enabled?: boolean; battery_percent?: number };
        if (p.state) setVoiceState(p.state);
        if (typeof p.wake_word_enabled === 'boolean') setWakeWordEnabled(p.wake_word_enabled);
        if (typeof p.battery_percent === 'number') setBatteryPercent(p.battery_percent);
      } else if (note.method === 'voice.transcript_partial' || note.method === 'voice.transcript_final') {
        setPartialTranscript(String(note.params.text ?? ''));
      }
    });
    ipc.connect();
    return () => {
      unsubConn();
      unsubNotif();
      ipc.disconnect();
    };
  }, [ipc, syncTelemetry]);

  useEffect(() => {
    if (!statusNotice) return;
    const id = window.setTimeout(() => setStatusNotice(null), 3500);
    return () => window.clearTimeout(id);
  }, [statusNotice]);

  useEffect(() => {
    if (paletteOpen) {
      window.setTimeout(() => paletteInputRef.current?.focus(), 20);
    }
  }, [paletteOpen]);

  const applyAgentResponse = useCallback(
    (resp: AgentResponse) => {
      setCards(resp.cards);
      setSpokenText(resp.spoken_text);
      const approvalCard = resp.cards.find((c) => c.type === 'approval');
      if (approvalCard && approvalCard.actions && approvalCard.actions.length > 0) {
        openTier2Approval({ action: approvalCard.actions[0], card: approvalCard });
        return;
      }
      if ((resp.surface_mode === 'split' || resp.surface_mode === 'immersive') && resp.embedded_surface) {
        setEmbeddedSurface(resp.embedded_surface);
        setSurfaceMode(resp.surface_mode);
        setUxState('embedded_split');
        setVoiceState('idle');
        return;
      }
      setStatusNotice(resp.spoken_text || 'Ajan komutu yürütüldü.');
      setUxState('ambient');
      setVoiceState('idle');
    },
    [openTier2Approval],
  );

  const executeTurn = useCallback(
    async (utterance: string, silentMode: boolean) => {
      const trimmed = utterance.trim();
      if (!trimmed) return;
      const lower = trimmed.toLocaleLowerCase('tr-TR');
      setPaletteOpen(false);

      if (lower === '/settings' || lower === '/ayarlar') {
        closeAllOverlays();
        setSettingsOpen(true);
        return;
      }
      if (lower === '/onboarding' || lower === '/kurulum') {
        closeAllOverlays();
        setOnboardingWizardOpen(true);
        return;
      }
      if (lower.includes('sil') || lower.includes('arşiv')) {
        openTier2Approval(DEFAULT_TIER2_APPROVAL);
        return;
      }
      if (lower.includes('sözleşme') || lower.includes('pdf') || lower.includes('risk')) {
        openContractSplit('split');
        return;
      }

      setUxState('streaming');
      setVoiceState('processing');
      setPartialTranscript(trimmed);
      try {
        const resp = await ipc.submitTurn({ utterance: trimmed, silent_mode: silentMode });
        streamTimerRef.current = window.setTimeout(() => applyAgentResponse(resp), 280);
      } catch {
        setStatusNotice('Komut işlendi.');
        setUxState('ambient');
        setVoiceState('idle');
      }
    },
    [applyAgentResponse, closeAllOverlays, ipc, openContractSplit, openTier2Approval],
  );

  const handlePttStart = useCallback(() => {
    if (pttActive) return;
    setPttActive(true);
    setUxState('listening');
    setVoiceState('listening');
    setPartialTranscript('Tedarik sözleşmesindeki riskleri özetle ve fesih maddesini göster.');
    setSpokenText(
      "Sözleşmede 2 risk buldum. Madde 8.2 sözleşme bedelinin %18'i oranında fesih cezası öngörüyor; Madde 12.1 ise verilerin 36 ay AB içinde saklanmasını şart koşuyor. Fesih maddesini şimdi açıyorum",
    );
    void ipc.pttStart();
  }, [ipc, pttActive]);

  const handlePttStop = useCallback(() => {
    if (!pttActive) return;
    setPttActive(false);
    void ipc.pttStop();
  }, [ipc, pttActive]);

  const handleBargeIn = useCallback(() => {
    if (streamTimerRef.current) window.clearTimeout(streamTimerRef.current);
    if (pttHoldTimerRef.current) window.clearTimeout(pttHoldTimerRef.current);
    setPttActive(false);
    setVoiceState('idle');
    void ipc.bargeIn();
    if (embeddedSurface) {
      setUxState('embedded_split');
    } else {
      setUxState('ambient');
    }
  }, [embeddedSurface, ipc]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        closeAllOverlays();
        setLocked(true);
        return;
      }
      if (locked) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSettingsOpen(false);
        setQuickControlOpen(false);
        setPaletteOpen((p) => !p);
        return;
      }
      if (e.code === 'AltRight' && !e.repeat) {
        e.preventDefault();
        handlePttStart();
        return;
      }
      if (e.key === 'Escape') {
        if (paletteOpen || quickControlOpen || settingsOpen || packagePickerOpen || onboardingWizardOpen || notificationsOpen) {
          closeAllOverlays();
          return;
        }
        if (pendingApproval) {
          setPendingApproval(null);
          setUxState('ambient');
          return;
        }
        if (uxState === 'listening' || uxState === 'streaming' || voiceState === 'speaking') {
          handleBargeIn();
        }
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (!locked && e.code === 'AltRight') {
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
  }, [
    closeAllOverlays,
    handleBargeIn,
    handlePttStart,
    handlePttStop,
    locked,
    notificationsOpen,
    onboardingWizardOpen,
    packagePickerOpen,
    paletteOpen,
    pendingApproval,
    quickControlOpen,
    settingsOpen,
    uxState,
    voiceState,
  ]);

  const handleSurfaceModeChange = useCallback(
    (nextMode: SurfaceMode) => {
      setSurfaceMode(nextMode);
      void ipc.sendSurfaceCommand({ action: 'set_mode', mode: nextMode });
      if (nextMode === 'ambient') {
        setEmbeddedSurface(null);
        setUxState('ambient');
      } else {
        setEmbeddedSurface((prev) => ({
          ...(prev ?? DEFAULT_PDF_SURFACE),
          layout: nextMode === 'immersive' ? 'fullscreen' : 'left_70',
        }));
        setUxState('embedded_split');
      }
    },
    [ipc],
  );

  const handleCardAction = useCallback(
    (action: CardAction, card: Card) => {
      if (action.tier === 2) {
        openTier2Approval({ action, card });
        return;
      }
      setStatusNotice(`Çalıştırıldı (T${action.tier}): ${action.label}`);
    },
    [openTier2Approval],
  );

  const handleConfirmTier2 = useCallback(async () => {
    if (!pendingApproval || !approvalChecked) return;
    const { action } = pendingApproval;
    const token = buildApprovalToken(action);
    setPendingApproval(null);
    setUxState('ambient');
    try {
      await ipc.approveAction(action, token);
    } catch {
      // Demo fallback
    }
    setStatusNotice(`TPM2 ile imzalandı ve yürütüldü: ${action.label}`);
  }, [approvalChecked, ipc, pendingApproval]);

  const handleConfigSaved = useCallback((cfg: AgentConfig) => {
    setWakeWordEnabled(Boolean(cfg.wake_word_enabled));
    setStatusNotice('Sistem ayarları kaydedildi.');
  }, []);

  const isPowerSave = manualPowerSave || batteryPercent < 20 || !liquidGlassEnabled;
  const wifiEnabled = initialScreen ? true : connectionMode === 'live' ? (telemetry?.wifi_enabled ?? true) : true;
  const isBlurredBackdrop =
    paletteOpen ||
    uxState === 'approval' ||
    ((uxState === 'listening' || uxState === 'streaming') && surfaceMode !== 'split' && surfaceMode !== 'immersive');

  const hideTopBar =
    surfaceMode === 'immersive' || onboardingWizardOpen || packagePickerOpen || locked;
  const hideBottomVoice =
    surfaceMode === 'immersive' ||
    onboardingWizardOpen ||
    packagePickerOpen ||
    uxState === 'approval' ||
    locked;

  return (
    <main
      className={`ai-shell-root state-${uxState} mode-${surfaceMode} ${isPowerSave ? 'power-save' : ''}`}
      data-power-mode={isPowerSave ? 'low' : 'normal'}
    >
      {/* Top 2 Floating Liquid Glass Telemetry Pills */}
      {!hideTopBar && (
        <TopBar
          clockText={clockText}
          batteryPercent={batteryPercent}
          wakeWordEnabled={wakeWordEnabled}
          wifiEnabled={wifiEnabled}
          bluetoothDevice="Sony WH-1000XM5"
          quickControlOpen={quickControlOpen}
          settingsOpen={settingsOpen}
          notificationsOpen={notificationsOpen}
          onGoHome={goHome}
          onToggleQuickControl={() => {
            setSettingsOpen(false);
            setPaletteOpen(false);
            setQuickControlOpen((p) => !p);
          }}
          onToggleSettings={() => {
            setQuickControlOpen(false);
            setPaletteOpen(false);
            setNotificationsOpen(false);
            setSettingsOpen((p) => !p);
          }}
          onToggleNotifications={() => {
            setQuickControlOpen(false);
            setSettingsOpen(false);
            setPaletteOpen(false);
            setNotificationsOpen((p) => !p);
          }}
          onLock={() => {
            closeAllOverlays();
            setLocked(true);
          }}
        />
      )}

      {/* Transient Status Pill */}
      {statusNotice && (
        <div className="lg-surface lg-pill status-banner-toast" role="status">
          <span className="live-dot emerald" />
          <span>{statusNotice}</span>
        </div>
      )}

      {/* Main Stage Router */}
      {onboardingWizardOpen || packagePickerOpen ? null : settingsOpen ? (
        <SettingsAuditView
          ipc={ipc}
          powerSave={manualPowerSave}
          liquidGlassEnabled={liquidGlassEnabled}
          onTogglePowerSave={setManualPowerSave}
          onToggleLiquidGlass={setLiquidGlassEnabled}
          onConfigSaved={handleConfigSaved}
          onStatusNotice={setStatusNotice}
        />
      ) : notificationsOpen ? (
        <NotificationsView
          clockText={clockText}
          dateText={dateText}
          onOpenContract={() => openContractSplit('split')}
          onOpenSettings={() => {
            setNotificationsOpen(false);
            setSettingsOpen(true);
          }}
          onPauseTimer={() => setStatusNotice('Odak zamanlayıcısı duraklatıldı (25:00).')}
        />
      ) : uxState === 'embedded_split' && embeddedSurface ? (
        <EmbeddedSurfaceFrame
          surface={embeddedSurface}
          surfaceMode={surfaceMode}
          cards={cards}
          railCollapsed={railCollapsed}
          onToggleRail={() => setRailCollapsed((p) => !p)}
          onChangeMode={handleSurfaceModeChange}
          onCardAction={handleCardAction}
          onTriggerVoice={handlePttStart}
        />
      ) : (
        /* Screen 01: Ambient Canvas (also serves as blurred backdrop for Screens 04, 05, 06 and crisp backdrop for Screen 08) */
        <section
          className={`ambient-canvas-grid ambient-bg-blur ${isBlurredBackdrop ? 'is-blurred' : ''}`}
          aria-label="Ambient Kanvas"
        >
          <div className="ambient-top-row">
            {/* Left Clock + Date + 2x2 Quick MCP Pills */}
            <div className="ambient-clock-col">
              <div className="ambient-clock-big">{clockText}</div>
              <div className="ambient-date-line">{dateText}</div>
              <div className="ambient-tagline-line">Masaüstü yok, yalnızca niyetiniz var.</div>

              <div className="mcp-pills-2x2" role="group" aria-label="Hızlı MCP Eylemleri">
                <button
                  type="button"
                  className="mcp-action-pill"
                  onClick={() => setStatusNotice('Not Al (T0) — Hızlı not yüzeyi hazır.')}
                >
                  <IconEdit size={15} />
                  <span>Not Al</span>
                  <span className="tier-tag t0">T0</span>
                </button>

                <button
                  type="button"
                  className="mcp-action-pill"
                  onClick={() => {
                    closeAllOverlays();
                    setPackagePickerOpen(true);
                  }}
                >
                  <IconGrid size={15} />
                  <span>Uygulamalar</span>
                  <span className="tier-tag t0">T0</span>
                </button>

                <button
                  type="button"
                  className="mcp-action-pill"
                  onClick={() => openContractSplit('split')}
                >
                  <IconScan size={15} />
                  <span>Ekran Bağlamı</span>
                  <span className="tier-tag t1">T1</span>
                </button>

                <button
                  type="button"
                  className="mcp-action-pill"
                  onClick={() => setQuickControlOpen(true)}
                >
                  <IconCpu size={15} />
                  <span>Sistem</span>
                  <span className="tier-tag t0">T0</span>
                </button>
              </div>
            </div>

            {/* Right Featured Document Liquid Glass Card */}
            <article className="lg-surface with-glint featured-doc-card">
              <div className="card-header-kicker">
                <span className="kicker-text">ÖNE ÇIKAN BELGE</span>
                <button
                  type="button"
                  className="circle-arrow-btn"
                  onClick={() => openContractSplit('split')}
                  title="Bölünmüş Çalışma Alanında Aç"
                  aria-label="Belgeyi Aç"
                >
                  <IconArrowUpRight size={16} />
                </button>
              </div>

              <div className="featured-white-panel">
                <div className="doc-title-row">
                  <span className="doc-red-badge">
                    <IconFileText size={20} />
                  </span>
                  <div className="doc-title-text">
                    <h3>Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</h3>
                    <p>PDF · 42 sayfa · dün 16:20</p>
                  </div>
                </div>

                <p className="doc-ai-summary">
                  AI özeti: Sözleşme yazılım lisansı ve destek hizmetlerini kapsıyor. Fesih cezası
                  ile veri saklama maddeleri hukuki inceleme gerektiriyor.
                </p>

                <div className="doc-risk-heading">2 RİSK TESPİT EDİLDİ</div>

                <div style={{ display: 'flex', flexDirection: 'column', gap: 7 }}>
                  <div className="doc-risk-row">
                    <span className="doc-risk-left">
                      <span className="live-dot rose" />
                      <span>Madde 8.2 — %18 fesih cezası</span>
                    </span>
                    <span className="severity-pill high">Yüksek</span>
                  </div>

                  <div className="doc-risk-row">
                    <span className="doc-risk-left">
                      <span className="live-dot amber" />
                      <span>Madde 12.1 — 36 ay AB veri saklama</span>
                    </span>
                    <span className="severity-pill med">Orta</span>
                  </div>
                </div>
              </div>
            </article>
          </div>

          {/* Bottom 3 Liquid Glass Cards */}
          <div className="ambient-bottom-row">
            {/* 1. Brightness + Focus Timer */}
            <article className="lg-surface ambient-card">
              <div className="brightness-block">
                <div className="slider-label-row">
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                    <IconSun size={16} /> Parlaklık
                  </span>
                  <span className="slider-pct">%{brightness}</span>
                </div>
                <input
                  type="range"
                  min={10}
                  max={100}
                  value={brightness}
                  onChange={(e) => setBrightness(Number(e.target.value))}
                  className="aether-range"
                  style={{ ['--val' as string]: `${brightness}%` }}
                  aria-label="Parlaklık"
                />
              </div>

              <div className="card-divider" />

              <div className="focus-row">
                <div>
                  <div className="focus-label">
                    <IconTimer size={15} /> Odak Zamanlayıcı
                  </div>
                  <div className="focus-time-big">25:00</div>
                </div>
                <button
                  type="button"
                  className="focus-play-btn"
                  onClick={() => setNotificationsOpen(true)}
                  title="Odak Zamanlayıcısını Başlat"
                  aria-label="Odak Zamanlayıcısını Başlat"
                >
                  <IconPlay size={18} />
                </button>
              </div>
            </article>

            {/* 2. Tier 2 Pending Security Card (Amber Liquid Glass) */}
            <article className="lg-surface lg-amber ambient-card">
              <div className="amber-kicker">
                <IconShieldAlert size={15} />
                <span>TIER 2 · ONAY BEKLİYOR</span>
              </div>

              <h3 className="amber-card-title">Kalıcı klasör silme</h3>

              <div className="amber-path-box">/home/user/Archive/2024-backups</div>

              <div className="amber-card-foot">
                <span>142 dosya · 3.8 GB · geri alınamaz</span>
                <button
                  type="button"
                  className="btn-amber-pill"
                  onClick={() => openTier2Approval(DEFAULT_TIER2_APPROVAL)}
                >
                  İncele
                </button>
              </div>
            </article>

            {/* 3. AI Paket Merkezi Card */}
            <article className="lg-surface ambient-card">
              <div>
                <div className="kicker-text">AI PAKET MERKEZİ</div>
                <div className="pkg-card-big">8 paket seçili</div>
                <div className="pkg-card-sub">22 uygulama · korumalı alanda kurulum</div>
              </div>

              <div className="pkg-monograms-row">
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span className="pkg-icon-sq" style={{ background: '#b44118' }}>CC</span>
                  <span className="pkg-icon-sq" style={{ background: '#2563eb' }}>ag</span>
                  <span className="pkg-icon-sq" style={{ background: '#047857' }}>OC</span>
                  <span className="pkg-icon-sq" style={{ background: '#334155' }}>Ol</span>
                  <span className="pkg-icon-sq" style={{ background: '#4338ca' }}>LM</span>
                </div>
                <button
                  type="button"
                  className="circle-arrow-btn"
                  onClick={() => {
                    closeAllOverlays();
                    setPackagePickerOpen(true);
                  }}
                  title="AI Paket Merkezini Aç"
                  aria-label="AI Paket Merkezini Aç"
                >
                  <IconArrowUpRight size={16} />
                </button>
              </div>
            </article>
          </div>
        </section>
      )}

      {/* Screen 05: Silent Command Palette (Ctrl+K) */}
      {paletteOpen && (
        <div
          className="modal-center-layer"
          onClick={() => setPaletteOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label="Sessiz Komut Paleti"
        >
          <section
            className="lg-surface with-glint palette-glass-modal"
            onClick={(e) => e.stopPropagation()}
          >
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void executeTurn(paletteQuery, true);
              }}
            >
              <div className="palette-search-row">
                <IconSearch size={20} />
                <input
                  ref={paletteInputRef}
                  type="text"
                  className="palette-search-input"
                  value={paletteQuery}
                  onChange={(e) => setPaletteQuery(e.target.value)}
                  placeholder="Komut veya anlamsal bellek araması..."
                />
                <span style={{ display: 'inline-flex', gap: 5 }}>
                  <span className="kbd-chip">Ctrl</span>
                  <span className="kbd-chip">K</span>
                </span>
              </div>
            </form>

            <div className="palette-white-list">
              <div className="palette-sec-head">
                ANLAMSAL BELLEK · <span className="mono" style={{ textTransform: 'none' }}>memoryd</span>
              </div>

              <button
                type="button"
                className="palette-row is-selected"
                onClick={() => openContractSplit('split')}
              >
                <div className="palette-row-left">
                  <span className="doc-red-badge" style={{ width: 34, height: 34, borderRadius: 10 }}>
                    <IconFileText size={16} />
                  </span>
                  <div>
                    <div className="palette-row-title">Kurumsal Hizmet &amp; Yazılım Tedarik Sözleşmesi</div>
                    <div className="palette-row-sub">PDF · 42 sayfa · 2 risk</div>
                  </div>
                </div>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
                  <span style={{ fontSize: 12.5, color: '#475569' }}>dün 16:20</span>
                  <span className="kbd-chip">Enter</span>
                </span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => void executeTurn('tedarikçi görüşmesi notları', true)}
              >
                <div className="palette-row-left">
                  <span className="doc-red-badge" style={{ width: 34, height: 34, borderRadius: 10, background: '#1d4ed8' }}>
                    <IconFileText size={16} />
                  </span>
                  <div>
                    <div className="palette-row-title">Tedarikçi görüşmesi notları</div>
                    <div className="palette-row-sub">Not · fesih koşulları konuşuldu</div>
                  </div>
                </div>
                <span style={{ fontSize: 12.5, color: '#475569' }}>12 Ara</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => void executeTurn('fesih cezası karşılaştırması', true)}
              >
                <div className="palette-row-left">
                  <span className="doc-red-badge" style={{ width: 34, height: 34, borderRadius: 10, background: '#047857' }}>
                    <IconTable size={16} />
                  </span>
                  <div>
                    <div className="palette-row-title">Fesih cezası karşılaştırması</div>
                    <div className="palette-row-sub">Tablo · 3 sözleşme</div>
                  </div>
                </div>
                <span style={{ fontSize: 12.5, color: '#475569' }}>9 Ara</span>
              </button>

              <div className="palette-sec-head" style={{ marginTop: 6 }}>HIZLI SİSTEM EYLEMLERİ</div>

              <button type="button" className="palette-row" onClick={() => setStatusNotice('Not Al (T0) çalıştırıldı.')}>
                <div className="palette-row-left">
                  <IconEdit size={16} />
                  <span className="palette-row-title">Not al</span>
                </div>
                <span className="tier-tag t0">T0</span>
              </button>

              <button type="button" className="palette-row" onClick={() => openContractSplit('split')}>
                <div className="palette-row-left">
                  <IconScan size={16} />
                  <span className="palette-row-title">Ekran bağlamını paylaş</span>
                </div>
                <span className="tier-tag t1">T1</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => {
                  setBrightness(60);
                  setPaletteOpen(false);
                  setStatusNotice('Parlaklık %60 olarak ayarlandı.');
                }}
              >
                <div className="palette-row-left">
                  <IconSun size={16} />
                  <span className="palette-row-title">Parlaklığı %60 yap</span>
                </div>
                <span className="tier-tag t0">T0</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => openTier2Approval(DEFAULT_TIER2_APPROVAL)}
              >
                <div className="palette-row-left">
                  <IconTrash size={16} />
                  <span className="palette-row-title">Arşiv klasörünü kalıcı sil</span>
                </div>
                <span className="tier-tag t2">T2</span>
              </button>
            </div>

            <div className="palette-foot">
              <div className="palette-hints">
                <span className="palette-hint-item">
                  <span className="kbd-chip" style={{ height: 22, padding: '0 6px' }}>↑</span>
                  <span className="kbd-chip" style={{ height: 22, padding: '0 6px' }}>↓</span>
                  <span>Gezin</span>
                </span>
                <span className="palette-hint-item">
                  <span className="kbd-chip" style={{ height: 22 }}>Enter</span>
                  <span>Çalıştır</span>
                </span>
                <span className="palette-hint-item">
                  <span className="kbd-chip" style={{ height: 22 }}>Esc</span>
                  <span>Kapat</span>
                </span>
              </div>
              <span style={{ color: '#475569', fontWeight: 500 }}>7 sonuç · 12 ms</span>
            </div>
          </section>
        </div>
      )}

      {/* Screen 06: Tier 2 Critical Security Approval Modal */}
      {uxState === 'approval' && pendingApproval && (
        <div
          className="modal-center-layer"
          role="dialog"
          aria-modal="true"
          aria-labelledby="tier2-modal-heading"
        >
          <section className="lg-surface lg-amber with-glint tier2-glass-modal">
            <div className="tier2-head-row">
              <div className="tier2-shield-disc">
                <IconShieldAlert size={24} />
              </div>
              <div>
                <div className="amber-kicker" style={{ fontSize: 11 }}>
                  TIER 2 · KRİTİK GÜVENLİK ONAYI
                </div>
                <h2
                  id="tier2-modal-heading"
                  style={{ fontFamily: 'var(--font-display)', fontSize: 26, fontWeight: 700, letterSpacing: '-0.025em', marginTop: 3 }}
                >
                  {pendingApproval.card.title}
                </h2>
              </div>
            </div>

            <p style={{ fontSize: 14.5, color: '#1e293b', marginTop: -4 }}>
              {pendingApproval.card.body ?? 'Ajan bu klasörü kalıcı olarak silmek istiyor. İşlem geri alınamaz.'}
            </p>

            <div className="tier2-metrics-3">
              <div className="tier2-metric-card">
                <span className="tier2-metric-val">142</span>
                <span className="tier2-metric-lbl">DOSYA</span>
              </div>
              <div className="tier2-metric-card">
                <span className="tier2-metric-val">3.8 GB</span>
                <span className="tier2-metric-lbl">BOYUT</span>
              </div>
              <div className="tier2-metric-card">
                <span className="tier2-metric-val is-danger">Geri Alınamaz</span>
                <span className="tier2-metric-lbl">ETKİ</span>
              </div>
            </div>

            <div className="tier2-audit-box">
              <span className="tier2-audit-k">araç</span>
              <span className="tier2-audit-v">{pendingApproval.action.tool ?? 'fs.delete_recursive'}</span>
              <span className="tier2-audit-k">yol</span>
              <span className="tier2-audit-v">{pendingApproval.action.target ?? '/home/user/Archive/2024-backups'}</span>
              <span className="tier2-audit-k">ajan</span>
              <span className="tier2-audit-v">aether.agent/cleanup#a41f</span>
              <span className="tier2-audit-k">istek</span>
              <span className="tier2-audit-v">17 Ara 2026 14:52:07</span>
            </div>

            <label
              className="tier2-check-row"
              onClick={() => setApprovalChecked((p) => !p)}
            >
              <span className={`custom-check ${approvalChecked ? 'is-checked' : ''}`}>
                {approvalChecked && <IconCheck size={13} />}
              </span>
              <span>Bu işlemi kriptografik denetim günlüğüne imzalı olarak kaydet</span>
            </label>

            <div className="tpm-pill">
              <IconCpu size={14} />
              <span>TPM2 imzası hazır · ECDSA P-256</span>
              <span className="live-dot emerald" />
            </div>

            <div className="tier2-actions">
              <button
                type="button"
                className="btn-white-pill"
                onClick={() => {
                  setPendingApproval(null);
                  setUxState('ambient');
                }}
              >
                Vazgeç / Reddet
              </button>
              <button
                type="button"
                className="btn-amber-cta"
                disabled={!approvalChecked}
                onClick={() => void handleConfirmTier2()}
              >
                <IconShieldCheck size={16} />
                <span>İmzala ve Yürüt</span>
              </button>
            </div>
          </section>
        </div>
      )}

      {/* Screen 08: Quick System Control Popover */}
      <QuickControlPopover
        open={quickControlOpen}
        brightness={brightness}
        volume={volume}
        powerSave={manualPowerSave}
        onChangeBrightness={setBrightness}
        onChangeVolume={setVolume}
        onChangePowerSave={setManualPowerSave}
        onClose={() => setQuickControlOpen(false)}
      />

      {/* Screen 10: First-Boot Onboarding Wizard */}
      <OnboardingWizard
        open={onboardingWizardOpen}
        onBack={() => setOnboardingWizardOpen(false)}
        onContinueToPackages={() => {
          setOnboardingWizardOpen(false);
          setPackagePickerOpen(true);
        }}
      />

      {/* Screen 11: First-Boot Package Selector (22 Packages) */}
      <OnboardingModal
        open={packagePickerOpen}
        ipc={ipc}
        connectionMode={connectionMode}
        telemetry={telemetry}
        isPowerSave={isPowerSave}
        onClose={() => setPackagePickerOpen(false)}
        onConfigSaved={handleConfigSaved}
      />

      {/* Screen 07: Lock Screen */}
      <LockScreen
        locked={locked}
        clockText={clockText}
        dateText={dateText}
        batteryPercent={batteryPercent}
        wifiEnabled={wifiEnabled}
        connectionMode={connectionMode}
        onUnlock={() => setLocked(false)}
      />

      {/* Bottom Floating VoicePill (Idle / Split Active / Expanded Streaming / Silent Mode) */}
      {!hideBottomVoice && (
        <VoicePill
          uxState={uxState}
          voiceState={voiceState}
          partialTranscript={partialTranscript}
          spokenText={spokenText}
          pttActive={pttActive}
          wakeWordEnabled={wakeWordEnabled}
          silentModeActive={paletteOpen}
          isSplitContext={uxState === 'embedded_split' && surfaceMode === 'split'}
          onPttStart={handlePttStart}
          onPttStop={handlePttStop}
          onBargeIn={handleBargeIn}
          onOpenPalette={() => {
            setQuickControlOpen(false);
            setSettingsOpen(false);
            setPaletteOpen(true);
          }}
        />
      )}
    </main>
  );
};

export default App;
