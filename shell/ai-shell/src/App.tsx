import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { CardRenderer } from './components/CardRenderer';
import { CopilotDrawer } from './components/CopilotDrawer';
import { FilesView } from './components/FilesView';
import {
  IconCheck,
  IconCpu,
  IconFileText,
  IconGrid,
  IconLock,
  IconPrismLogo,
  IconScan,
  IconSearch,
  IconSettings,
  IconShieldAlert,
  IconShieldCheck,
  IconSliders,
  IconTerminal,
} from './components/Icons';
import { OnboardingModal } from './components/OnboardingModal';
import { QuickControlPopover } from './components/QuickControlPopover';
import { SettingsAuditView } from './components/SettingsAuditView';
import { TopBar } from './components/TopBar';
import { VoicePill } from './components/VoicePill';
import { useI18n, type UiLanguage } from './i18n';
import { AiosIpcClient, type ConnectionMode } from './ipc/client';
import type {
  AgentConfig,
  AgentResponse,
  Card,
  CardAction,
  InstalledApp,
  MemorySearchHit,
  PolicyAuditEventParams,
  ShellUxState,
  SystemTelemetry,
  VoiceState,
} from './types/protocol';

interface PendingApproval {
  utterance: string;
  action: CardAction;
  card: Card;
}

function formatClock(now: Date, locale: string): string {
  return now.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
}

function formatDate(now: Date, locale: string): string {
  const day = now.getDate();
  const month = now.toLocaleDateString(locale, { month: 'long' });
  const weekday = now.toLocaleDateString(locale, { weekday: 'long' });
  const cap = (s: string) => s.charAt(0).toLocaleUpperCase(locale) + s.slice(1);
  return locale === 'en-US' ? `${cap(weekday)}, ${cap(month)} ${day}` : `${day} ${cap(month)} ${cap(weekday)}`;
}

export const App: React.FC = () => {
  const ipc = useMemo(() => new AiosIpcClient(), []);
  const { setLang, t, locale } = useI18n();

  const [connectionMode, setConnectionMode] = useState<ConnectionMode>('connecting');
  const [uxState, setUxState] = useState<ShellUxState>('ambient');
  const [voiceState, setVoiceState] = useState<VoiceState>('idle');
  const [pttActive, setPttActive] = useState(false);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);

  const [telemetry, setTelemetry] = useState<SystemTelemetry | null>(null);
  const [brightness, setBrightness] = useState(70);
  const [volume, setVolume] = useState(50);
  const [liquidGlassEnabled, setLiquidGlassEnabled] = useState(true);
  const [manualPowerSave, setManualPowerSave] = useState(false);

  const [partialTranscript, setPartialTranscript] = useState('');
  const [spokenText, setSpokenText] = useState('');
  const [cards, setCards] = useState<Card[]>([]);
  const [auditEvents, setAuditEvents] = useState<PolicyAuditEventParams[]>([]);

  // Overlays (all closed by default on clean OS boot)
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState('');
  const [memoryHits, setMemoryHits] = useState<MemorySearchHit[]>([]);
  const [searchingMemory, setSearchingMemory] = useState(false);

  const [pendingApproval, setPendingApproval] = useState<PendingApproval | null>(null);
  const [approvalChecked, setApprovalChecked] = useState(true);
  const [approving, setApproving] = useState(false);
  const [quickControlOpen, setQuickControlOpen] = useState(false);
  const [packagePickerOpen, setPackagePickerOpen] = useState(false);
  const [filesOpen, setFilesOpen] = useState(false);
  const [copilotOpen, setCopilotOpen] = useState(false);
  const [installedApps, setInstalledApps] = useState<InstalledApp[]>([]);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<'audit' | 'snapshots' | 'jobs' | 'kernel' | 'hardware'>('audit');
  const [recordingActive, setRecordingActive] = useState(false);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  const [clockText, setClockText] = useState(() => formatClock(new Date(), locale));
  const [dateText, setDateText] = useState(() => formatDate(new Date(), locale));

  const paletteInputRef = useRef<HTMLInputElement | null>(null);
  const lastUtteranceRef = useRef<string>('');

  const closeAllOverlays = useCallback(() => {
    setPaletteOpen(false);
    setQuickControlOpen(false);
    setPackagePickerOpen(false);
    setFilesOpen(false);
    setSettingsOpen(false);
    setPendingApproval(null);
  }, []);

  const goHome = useCallback(() => {
    closeAllOverlays();
    setVoiceState('idle');
    setUxState('ambient');
  }, [closeAllOverlays]);

  const openTier2Approval = useCallback(
    (approval: PendingApproval) => {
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
      })
      .catch(() => {
        setTelemetry(null);
      });
  }, [ipc]);

  // Real native OS lock screen via swaylock (Linux PAM)
  const handleLockScreen = useCallback(async () => {
    closeAllOverlays();
    try {
      const res = await ipc.sendSurfaceCommand({ action: 'lock_screen' });
      if (!res.ok) {
        setStatusNotice('Ekran kilitlenemedi (aios-bridge / swaylock erişilemedi).');
      }
    } catch (err) {
      setStatusNotice(
        `Ekran kilitlenemedi: ${err instanceof Error ? err.message : 'swaylock hatası'}`,
      );
    }
  }, [closeAllOverlays, ipc]);

  // Live clock & date (real system clock, adapts immediately to selected UI language)
  useEffect(() => {
    const syncClock = () => {
      const now = new Date();
      setClockText(formatClock(now, locale));
      setDateText(formatDate(now, locale));
    };
    syncClock();
    const id = window.setInterval(syncClock, 5000);
    return () => window.clearInterval(id);
  }, [locale]);

  // Periodic real telemetry polling when connected
  useEffect(() => {
    if (connectionMode !== 'live') return;
    syncTelemetry();
    const id = window.setInterval(() => {
      syncTelemetry();
    }, 15000);
    return () => window.clearInterval(id);
  }, [connectionMode, syncTelemetry]);

  // IPC WebSocket lifecycle & live notifications
  useEffect(() => {
    const unsubConn = ipc.onConnectionChange((mode) => {
      setConnectionMode(mode);
      if (mode === 'live') {
        syncTelemetry();
        void ipc
          .getConfig()
          .then((cfg) => {
            setWakeWordEnabled(Boolean(cfg.wake_word_enabled));
            if (cfg.language === 'en' || cfg.language === 'tr') {
              setLang(cfg.language);
            }
          })
          .catch(() => undefined);
        void ipc
          .listInstalledApps()
          .then((apps) => setInstalledApps(apps))
          .catch(() => undefined);
        void ipc
          .getRecordingStatus()
          .then((rec) => setRecordingActive(Boolean(rec.active)))
          .catch(() => undefined);
      } else {
        setTelemetry(null);
      }
    });

    const unsubNotif = ipc.onNotification((note) => {
      if (note.method === 'voice.state_changed') {
        const p = note.params as {
          state?: VoiceState;
          wake_word_enabled?: boolean;
          battery_percent?: number;
        };
        if (p.state) {
          setVoiceState(p.state);
          if (p.state === 'listening') setUxState('listening');
          else if (p.state === 'processing' || p.state === 'speaking') setUxState('streaming');
          else setUxState((prev) => (prev === 'approval' ? prev : 'ambient'));
        }
        if (typeof p.wake_word_enabled === 'boolean') setWakeWordEnabled(p.wake_word_enabled);
        if (typeof p.battery_percent === 'number') {
          setTelemetry((prev) => (prev ? { ...prev, battery_percent: p.battery_percent! } : prev));
        }
      } else if (
        note.method === 'voice.transcript_partial' ||
        note.method === 'voice.transcript_final'
      ) {
        setPartialTranscript(String(note.params.text ?? ''));
      } else if (note.method === 'policy.audit_event') {
        const ev = note.params as unknown as PolicyAuditEventParams;
        if (ev && typeof ev.action === 'string') {
          setAuditEvents((prev) => [ev, ...prev].slice(0, 200));
        }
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
    const id = window.setTimeout(() => setStatusNotice(null), 4000);
    return () => window.clearTimeout(id);
  }, [statusNotice]);

  useEffect(() => {
    if (paletteOpen) {
      window.setTimeout(() => paletteInputRef.current?.focus(), 20);
    }
  }, [paletteOpen]);

  const launchNativeApp = useCallback(
    async (appId: string, label: string, target?: string) => {
      setPaletteOpen(false);
      try {
        const res = await ipc.sendSurfaceCommand({
          action: 'launch_embedded',
          app_id: appId,
          target,
          layout: 'left_70',
        });
        if (res.ok) {
          setStatusNotice(`${label} başlatıldı.`);
        } else {
          setStatusNotice(`${label} başlatılamadı (aios-bridge çevrimdışı).`);
        }
      } catch (err) {
        setStatusNotice(
          `${label} başlatılamadı: ${err instanceof Error ? err.message : 'bilinmeyen hata'}`,
        );
      }
    },
    [ipc],
  );

  const applyAgentResponse = useCallback(
    (resp: AgentResponse, sourceUtterance: string) => {
      setCards(resp.cards);
      setSpokenText(resp.spoken_text);
      const approvalCard = resp.cards.find((c) => c.type === 'approval');
      if (approvalCard && approvalCard.actions && approvalCard.actions.length > 0) {
        openTier2Approval({
          utterance: sourceUtterance,
          action: approvalCard.actions[0],
          card: approvalCard,
        });
        return;
      }
      if (resp.embedded_surface?.app_id) {
        void ipc.sendSurfaceCommand({
          action: 'launch_embedded',
          app_id: resp.embedded_surface.app_id,
          target: resp.embedded_surface.target,
          layout: resp.embedded_surface.layout,
        });
      }
      if (resp.spoken_text) {
        setStatusNotice(resp.spoken_text);
      }
      setUxState('ambient');
      setVoiceState('idle');
    },
    [ipc, openTier2Approval],
  );

  const handleAnalyzeScreen = useCallback(
    async (prompt = '') => {
      setPaletteOpen(false);
      setStatusNotice('Ekran bağlamı yakalanıyor (grim + Vision LLM)...');
      try {
        const res = await ipc.analyzeScreen(prompt);
        setCards([
          {
            id: `vision-${Date.now()}`,
            type: 'summary',
            title: res.used_vision_llm ? 'Görsel Ekran Analizi (Vision LLM)' : 'Ekran Görüntüsü Yakalandı',
            subtitle: res.image_path || 'grim',
            status: res.ok ? 'ready' : 'error',
            body: res.summary,
          },
        ]);
        setStatusNotice(res.ok ? 'Ekran bağlamı analiz edildi.' : res.summary);
      } catch (err) {
        setStatusNotice(
          `Ekran analizi başarısız: ${err instanceof Error ? err.message : 'hata'}`,
        );
      }
    },
    [ipc],
  );

  const executeTurn = useCallback(
    async (utterance: string, silentMode: boolean) => {
      const trimmed = utterance.trim();
      if (!trimmed) return;
      const lower = trimmed.toLocaleLowerCase('tr-TR');

      if (lower === '/settings' || lower === '/ayarlar') {
        closeAllOverlays();
        setSettingsTab('audit');
        setSettingsOpen(true);
        setPaletteQuery('');
        return;
      }
      if (lower === '/monitor' || lower === '/monitör' || lower === '/donanim' || lower === '/donanım') {
        closeAllOverlays();
        setSettingsTab('hardware');
        setSettingsOpen(true);
        setPaletteQuery('');
        return;
      }
      if (lower === '/ses' || lower === '/audio' || lower === 'pavucontrol') {
        setPaletteQuery('');
        await launchNativeApp('pavucontrol', 'Ses Mikseri (PipeWire)');
        return;
      }
      if (lower === '/ekranlar' || lower === '/displays' || lower === 'wdisplays') {
        setPaletteQuery('');
        await launchNativeApp('wdisplays', 'Ekran & Grafik Yerleşimi');
        return;
      }
      if (lower === '/ag' || lower === '/ağ' || lower === '/vpn') {
        setPaletteQuery('');
        await launchNativeApp('nm-connection-editor', 'Ağ, VPN & Statik IP');
        return;
      }
      if (lower === '/bluetooth' || lower === '/bt') {
        setPaletteQuery('');
        await launchNativeApp('blueman-manager', 'Bluetooth Yöneticisi');
        return;
      }
      if (lower === '/diskler' || lower === '/disks') {
        setPaletteQuery('');
        await launchNativeApp('gnome-disks', 'Diskler & SMART');
        return;
      }
      if (lower === '/yazici' || lower === '/yazıcı' || lower === '/printer') {
        setPaletteQuery('');
        await launchNativeApp('system-config-printer', 'Yazıcılar');
        return;
      }
      if (lower === '/kayit' || lower === '/kayıt' || lower === '/record') {
        setPaletteOpen(false);
        setPaletteQuery('');
        try {
          if (recordingActive) {
            setStatusNotice('Kayıt durduruluyor, Whisper + AI özeti hazırlanıyor...');
            const res = await ipc.stopRecording();
            setRecordingActive(false);
            setStatusNotice(res.summary);
          } else {
            const res = await ipc.startRecording('Toplantı', false);
            setRecordingActive(Boolean(res.active));
            setStatusNotice(res.summary);
          }
        } catch (err) {
          setStatusNotice(err instanceof Error ? err.message : 'Kayıt işlemi başarısız.');
        }
        return;
      }
      if (lower === '/packages' || lower === '/paketler') {
        closeAllOverlays();
        setPackagePickerOpen(true);
        setPaletteQuery('');
        return;
      }
      if (lower === '/terminal' || lower === 'terminal' || lower === 'foot') {
        setPaletteQuery('');
        await launchNativeApp('foot', 'Terminal (foot)');
        return;
      }
      if (lower === '/lock' || lower === '/kilitle') {
        setPaletteQuery('');
        await handleLockScreen();
        return;
      }
      if (lower === '/ekran' || lower === '/screen' || lower.startsWith('/ekran ')) {
        const prompt = trimmed.replace(/^\/(ekran|screen)\s*/i, '').trim();
        setPaletteQuery('');
        await handleAnalyzeScreen(prompt);
        return;
      }
      if (lower.startsWith('/recall ') || lower.startsWith('/hatirla ') || lower.startsWith('/hatırla ')) {
        const q = trimmed.replace(/^\/(recall|hatirla|hatırla)\s+/i, '').trim();
        if (!q) return;
        setSearchingMemory(true);
        try {
          const hits = await ipc.recallMemory(q, 8);
          setMemoryHits(hits);
          if (hits.length === 0) setStatusNotice(`"${q}" için oturum anısı bulunamadı.`);
        } finally {
          setSearchingMemory(false);
        }
        return;
      }
      if (lower.startsWith('/semantic ')) {
        const rest = trimmed.replace(/^\/semantic\s+/i, '').trim();
        const [viewName, ...qParts] = rest.split(/\s+/);
        const semQ = qParts.join(' ').trim();
        if (viewName && semQ) {
          setPaletteOpen(false);
          setPaletteQuery('');
          const res = await ipc.createSemanticView(viewName, semQ);
          setStatusNotice(res.summary);
        }
        return;
      }
      if (lower.startsWith('/search ') || lower.startsWith('/ara ')) {
        const searchTerm = trimmed.replace(/^\/(search|ara)\s+/i, '').trim();
        if (!searchTerm) return;
        setSearchingMemory(true);
        try {
          const hits = await ipc.searchMemory(searchTerm, 8);
          setMemoryHits(hits);
          if (hits.length === 0) {
            setStatusNotice(`"${searchTerm}" için bellek kaydı bulunamadı.`);
          }
        } catch (err) {
          setStatusNotice(
            `Bellek araması başarısız: ${err instanceof Error ? err.message : 'hata'}`,
          );
        } finally {
          setSearchingMemory(false);
        }
        return;
      }

      lastUtteranceRef.current = trimmed;
      setPaletteOpen(false);
      setPaletteQuery('');
      setUxState('streaming');
      setVoiceState('processing');
      setPartialTranscript(trimmed);
      try {
        const resp = await ipc.submitTurn({ utterance: trimmed, silent_mode: silentMode });
        applyAgentResponse(resp, trimmed);
      } catch (err) {
        setStatusNotice(
          `Komut yürütülemedi: ${err instanceof Error ? err.message : 'servis hatası'}`,
        );
        setUxState('ambient');
        setVoiceState('idle');
      }
    },
    [applyAgentResponse, closeAllOverlays, handleAnalyzeScreen, handleLockScreen, ipc, launchNativeApp, recordingActive],
  );

  const handlePttStart = useCallback(() => {
    if (pttActive) return;
    setPttActive(true);
    setUxState('listening');
    setVoiceState('listening');
    setPartialTranscript('');
    setSpokenText('');
    void ipc.pttStart().catch(() => undefined);
  }, [ipc, pttActive]);

  const handlePttStop = useCallback(() => {
    if (!pttActive) return;
    setPttActive(false);
    void ipc.pttStop().catch(() => undefined);
  }, [ipc, pttActive]);

  const handleBargeIn = useCallback(() => {
    setPttActive(false);
    setVoiceState('idle');
    setUxState('ambient');
    void ipc.bargeIn().catch(() => undefined);
  }, [ipc]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        void handleLockScreen();
        return;
      }
      if (e.altKey && e.code === 'Space') {
        e.preventDefault();
        setQuickControlOpen(false);
        setCopilotOpen((p) => !p);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSettingsOpen(false);
        setQuickControlOpen(false);
        setPackagePickerOpen(false);
        setFilesOpen(false);
        setPaletteOpen((p) => !p);
        return;
      }
      if (e.code === 'AltRight' && !e.repeat) {
        e.preventDefault();
        handlePttStart();
        return;
      }
      if (e.key === 'Escape') {
        if (paletteOpen || quickControlOpen || settingsOpen || packagePickerOpen || filesOpen || copilotOpen) {
          closeAllOverlays();
          setCopilotOpen(false);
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
  }, [
    closeAllOverlays,
    copilotOpen,
    filesOpen,
    handleBargeIn,
    handleLockScreen,
    handlePttStart,
    handlePttStop,
    packagePickerOpen,
    paletteOpen,
    pendingApproval,
    quickControlOpen,
    settingsOpen,
    uxState,
    voiceState,
  ]);

  const handleCardAction = useCallback(
    (action: CardAction, card: Card) => {
      if (action.tier === 2) {
        openTier2Approval({
          utterance: lastUtteranceRef.current || `${action.label} ${action.target ?? ''}`.trim(),
          action,
          card,
        });
        return;
      }
      if (action.tool === 'surface.command' && action.target) {
        void launchNativeApp(action.target, action.label);
        return;
      }
      void executeTurn(action.label, true);
    },
    [executeTurn, launchNativeApp, openTier2Approval],
  );

  // Real 2-step backend HMAC-SHA256 Tier 2 approval:
  // 1) Request real PolicyEngine-signed ApprovalToken via `agent.approve`
  // 2) Re-submit original utterance with `approval_token` via `agent.turn`
  const handleConfirmTier2 = useCallback(async () => {
    if (!pendingApproval || !approvalChecked || approving) return;
    const { utterance, action } = pendingApproval;
    setApproving(true);
    try {
      const signedToken = await ipc.requestApprovalToken(action);
      setPendingApproval(null);
      setUxState('streaming');
      const resp = await ipc.submitTurn({
        utterance: utterance || `${action.label} ${action.target ?? ''}`.trim(),
        silent_mode: false,
        approval_token: signedToken,
      });
      applyAgentResponse(resp, utterance);
    } catch (err) {
      setPendingApproval(null);
      setUxState('ambient');
      setStatusNotice(
        `Tier 2 onay reddedildi: ${err instanceof Error ? err.message : 'politika hatası'}`,
      );
    } finally {
      setApproving(false);
    }
  }, [applyAgentResponse, approvalChecked, approving, ipc, pendingApproval]);

  const handleChangeLanguage = useCallback(
    (next: UiLanguage) => {
      setLang(next);
      if (connectionMode === 'live') {
        void ipc.setConfig({ language: next }).catch(() => undefined);
      }
      setStatusNotice(next === 'en' ? 'Language switched to English.' : 'Arayüz dili Türkçe olarak ayarlandı.');
    },
    [connectionMode, ipc, setLang],
  );

  const handleConfigSaved = useCallback(
    (cfg: AgentConfig) => {
      setWakeWordEnabled(Boolean(cfg.wake_word_enabled));
      if (cfg.language === 'en' || cfg.language === 'tr') {
        setLang(cfg.language);
      }
      setStatusNotice(t('Sistem ayarları kaydedildi ve canlı uygulandı.', 'System settings saved and applied live.'));
    },
    [setLang, t],
  );

  const handleToggleWifi = useCallback(() => {
    const currentlyOn = telemetry?.wifi_enabled ?? true;
    void ipc
      .submitTurn({ utterance: currentlyOn ? 'wifi kapat' : 'wifi aç', silent_mode: true })
      .then((resp) => {
        setStatusNotice(resp.spoken_text || (currentlyOn ? 'Wi-Fi kapatıldı.' : 'Wi-Fi açıldı.'));
        syncTelemetry();
      })
      .catch(() => setStatusNotice('Wi-Fi durumu değiştirilemedi.'));
  }, [ipc, syncTelemetry, telemetry?.wifi_enabled]);

  const handleCommitBrightness = useCallback(
    (val: number) => {
      if (connectionMode !== 'live') return;
      void ipc
        .submitTurn({ utterance: `ekran parlaklığını %${val} yap`, silent_mode: true })
        .catch(() => undefined);
    },
    [connectionMode, ipc],
  );

  const handleCommitVolume = useCallback(
    (val: number) => {
      if (connectionMode !== 'live') return;
      void ipc
        .submitTurn({ utterance: `sesi %${val} yap`, silent_mode: true })
        .catch(() => undefined);
    },
    [connectionMode, ipc],
  );

  const batteryPercent = telemetry?.battery_percent ?? null;
  const wifiEnabled = telemetry?.wifi_enabled ?? null;
  const bluetoothConnected = telemetry?.bluetooth_connected ?? null;
  const isPowerSave =
    manualPowerSave || (batteryPercent !== null && batteryPercent < 20) || !liquidGlassEnabled;

  const isBlurredBackdrop =
    paletteOpen ||
    uxState === 'approval' ||
    uxState === 'listening' ||
    uxState === 'streaming';

  const hideTopBar = packagePickerOpen || filesOpen;
  const hideBottomVoice = packagePickerOpen || filesOpen || uxState === 'approval';
  const dockGuiApps = installedApps.filter(
    (app) => app.kind === 'gui' && app.id !== 'foot' && app.id !== 'ghostty',
  );
  const preferredTerminal = installedApps.some((a) => a.id === 'ghostty') ? 'ghostty' : 'foot';

  return (
    <main
      className={`ai-shell-root state-${uxState} mode-ambient ${isPowerSave ? 'power-save' : ''}`}
      data-power-mode={isPowerSave ? 'low' : 'normal'}
    >
      {/* Top Floating Liquid Glass Telemetry Bar */}
      {!hideTopBar && (
        <TopBar
          clockText={clockText}
          batteryPercent={batteryPercent}
          wakeWordEnabled={wakeWordEnabled}
          wifiEnabled={wifiEnabled}
          bluetoothConnected={bluetoothConnected}
          activeJobs={telemetry?.active_jobs ?? 0}
          recordingActive={recordingActive}
          connectionMode={connectionMode}
          quickControlOpen={quickControlOpen}
          settingsOpen={settingsOpen}
          onGoHome={goHome}
          onToggleQuickControl={() => {
            setSettingsOpen(false);
            setPaletteOpen(false);
            setQuickControlOpen((p) => !p);
          }}
          onToggleSettings={() => {
            setQuickControlOpen(false);
            setPaletteOpen(false);
            setSettingsTab('audit');
            setSettingsOpen((p) => !p);
          }}
          onOpenJobs={() => {
            setQuickControlOpen(false);
            setPaletteOpen(false);
            setSettingsTab('jobs');
            setSettingsOpen(true);
          }}
          onChangeLanguage={handleChangeLanguage}
          onLock={() => void handleLockScreen()}
        />
      )}

      {/* Transient Real Status Toast */}
      {statusNotice && (
        <div className="lg-surface lg-pill status-banner-toast" role="status">
          <span className="live-dot emerald" />
          <span>{statusNotice}</span>
        </div>
      )}

      {/* Main Stage */}
      {packagePickerOpen ? null : settingsOpen ? (
        <SettingsAuditView
          key={settingsTab}
          ipc={ipc}
          connectionMode={connectionMode}
          telemetry={telemetry}
          auditEvents={auditEvents}
          initialTab={settingsTab}
          powerSave={manualPowerSave}
          liquidGlassEnabled={liquidGlassEnabled}
          onTogglePowerSave={setManualPowerSave}
          onToggleLiquidGlass={setLiquidGlassEnabled}
          onConfigSaved={handleConfigSaved}
          onRefreshTelemetry={syncTelemetry}
          onOpenPackages={() => {
            setSettingsOpen(false);
            setPackagePickerOpen(true);
          }}
          onLaunchApp={(appId, label) => {
            setSettingsOpen(false);
            void launchNativeApp(appId, label);
          }}
          onStatusNotice={setStatusNotice}
          onClose={() => setSettingsOpen(false)}
        />
      ) : (
        /* Clean, Minimalist Real-OS Ambient Surface (Zero Mock Data) */
        <section
          className={`ambient-clean-stage ambient-bg-blur ${isBlurredBackdrop ? 'is-blurred' : ''}`}
          aria-label="Aether OS Masaüstü Yüzeyi"
        >
          <div className="ambient-clean-hero">
            <div className="ambient-clock-big">{clockText}</div>
            <div className="ambient-date-line">{dateText}</div>
            <div className="ambient-tagline-line">
              {t('Masaüstü yok, yalnızca niyetiniz var.', 'No desktop, just your intent.')}
            </div>

            <div className="ambient-quick-row" role="group" aria-label={t('Hızlı Sistem Eylemleri', 'Quick System Actions')}>
              <button
                type="button"
                className="mcp-action-pill is-accent"
                onClick={() => {
                  setQuickControlOpen(false);
                  setCopilotOpen((p) => !p);
                }}
              >
                <IconPrismLogo size={15} />
                <span>AI Copilot</span>
              </button>

              <button
                type="button"
                className="mcp-action-pill"
                onClick={() => {
                  closeAllOverlays();
                  setFilesOpen(true);
                }}
              >
                <IconFileText size={15} />
                <span>{t('Dosyalar', 'Files')}</span>
              </button>

              <button
                type="button"
                className="mcp-action-pill"
                onClick={() =>
                  void launchNativeApp(
                    preferredTerminal,
                    preferredTerminal === 'ghostty' ? 'Ghostty Terminal' : 'Terminal (foot)',
                  )
                }
              >
                <IconTerminal size={15} />
                <span>Terminal</span>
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
                <span>{t('Paket Merkezi', 'Package Hub')}</span>
              </button>

              <button
                type="button"
                className="mcp-action-pill"
                onClick={() => {
                  setSettingsOpen(false);
                  setCopilotOpen(false);
                  setQuickControlOpen((p) => !p);
                }}
              >
                <IconSliders size={15} />
                <span>{t('Hızlı Denetim', 'Quick Control')}</span>
              </button>

              <button
                type="button"
                className="mcp-action-pill"
                onClick={() => {
                  closeAllOverlays();
                  setSettingsOpen(true);
                }}
              >
                <IconSettings size={15} />
                <span>{t('Ayarlar', 'Settings')}</span>
              </button>
            </div>

            {/* Real Installed Desktop Apps Dock (auto-populated ONLY with installed apps) */}
            {dockGuiApps.length > 0 && (
              <div className="lg-surface lg-pill installed-apps-dock" aria-label="Kurulu Uygulamalar">
                {dockGuiApps.map((app) => (
                  <button
                    key={app.id}
                    type="button"
                    className="dock-app-chip"
                    onClick={() => void launchNativeApp(app.launch_id, app.name)}
                  >
                    <span>{app.name}</span>
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Live Agent Response Cards (only shown when os-agentd actually returns cards) */}
          {cards.length > 0 && (
            <div className="agent-cards-dock">
              <div className="agent-cards-dock-head">
                <span className="kicker-text">AJAN YANITI</span>
                <button
                  type="button"
                  className="btn-white-pill"
                  style={{ height: 28, padding: '0 12px', fontSize: 12 }}
                  onClick={() => setCards([])}
                >
                  Temizle
                </button>
              </div>
              <div className="agent-cards-list">
                {cards.map((card) => (
                  <CardRenderer
                    key={card.id}
                    card={card}
                    onAction={handleCardAction}
                    onCommitBrightness={handleCommitBrightness}
                    onCommitVolume={handleCommitVolume}
                  />
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {/* Command Palette (Ctrl+K) — Real Commands & Real memoryd Search */}
      {paletteOpen && (
        <div
          className="modal-center-layer"
          onClick={() => setPaletteOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label="Komut Paleti"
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
                  placeholder={t(
                    'Ajan komutu yazın veya /search <sorgu> ile bellek arayın...',
                    'Type an OS command or /search <query> to search memory...',
                  )}
                />
                <span style={{ display: 'inline-flex', gap: 5 }}>
                  <span className="kbd-chip">Ctrl</span>
                  <span className="kbd-chip">K</span>
                </span>
              </div>
            </form>

            <div className="palette-white-list">
              {(searchingMemory || memoryHits.length > 0) && (
                <>
                  <div className="palette-sec-head">
                    {t('ANLAMSAL BELLEK', 'SEMANTIC MEMORY')} · <span className="mono" style={{ textTransform: 'none' }}>memoryd</span>
                  </div>
                  {searchingMemory ? (
                    <div style={{ padding: '10px 12px', fontSize: 13, color: '#64748b' }}>
                      {t('Bellekte aranıyor...', 'Searching memory...')}
                    </div>
                  ) : (
                    memoryHits.map((hit) => (
                      <button
                        key={hit.id}
                        type="button"
                        className="palette-row"
                        onClick={() => {
                          setPaletteOpen(false);
                          void executeTurn(`${hit.path} ${t('dosyasını özetle', 'summarize file')}`, true);
                        }}
                      >
                        <div className="palette-row-left">
                          <span
                            className="doc-red-badge"
                            style={{ width: 32, height: 32, borderRadius: 9, background: '#1d4ed8' }}
                          >
                            <IconFileText size={15} />
                          </span>
                          <div style={{ minWidth: 0 }}>
                            <div className="palette-row-title">{hit.title}</div>
                            <div className="palette-row-sub">{hit.snippet}</div>
                          </div>
                        </div>
                      </button>
                    ))
                  )}
                </>
              )}

              <div className="palette-sec-head">{t('SİSTEM KOMUTLARI', 'SYSTEM COMMANDS')}</div>

              <button
                type="button"
                className="palette-row"
                onClick={() => void launchNativeApp(preferredTerminal, 'Terminal')}
              >
                <div className="palette-row-left">
                  <IconTerminal size={16} />
                  <span className="palette-row-title">{t('Terminal Aç', 'Open Terminal')}</span>
                </div>
                <span className="kbd-chip">/terminal</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => void handleAnalyzeScreen()}
              >
                <div className="palette-row-left">
                  <IconScan size={16} />
                  <span className="palette-row-title">{t('Ekranı Görsel İncele (grim + Vision LLM)', 'Analyze Screen (grim + Vision LLM)')}</span>
                </div>
                <span className="kbd-chip">{t('/ekran', '/screen')}</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => {
                  closeAllOverlays();
                  setPackagePickerOpen(true);
                }}
              >
                <div className="palette-row-left">
                  <IconGrid size={16} />
                  <span className="palette-row-title">{t('AI Paket Merkezi', 'AI Package Hub')}</span>
                </div>
                <span className="kbd-chip">{t('/paketler', '/packages')}</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => {
                  setPaletteOpen(false);
                  setQuickControlOpen(true);
                }}
              >
                <div className="palette-row-left">
                  <IconSliders size={16} />
                  <span className="palette-row-title">{t('Hızlı Sistem Denetimi', 'Quick System Control')}</span>
                </div>
                <span className="tier-tag t0">T0</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => {
                  closeAllOverlays();
                  setSettingsOpen(true);
                }}
              >
                <div className="palette-row-left">
                  <IconSettings size={16} />
                  <span className="palette-row-title">{t('Ayarlar ve Denetim Günlüğü', 'Settings & Audit Log')}</span>
                </div>
                <span className="kbd-chip">{t('/ayarlar', '/settings')}</span>
              </button>

              <button
                type="button"
                className="palette-row"
                onClick={() => void handleLockScreen()}
              >
                <div className="palette-row-left">
                  <IconLock size={16} />
                  <span className="palette-row-title">{t('Ekranı Kilitle (swaylock)', 'Lock Screen (swaylock)')}</span>
                </div>
                <span className="kbd-chip">Ctrl+L</span>
              </button>
            </div>

            <div className="palette-foot">
              <div className="palette-hints">
                <span className="palette-hint-item">
                  <span className="kbd-chip" style={{ height: 22 }}>Enter</span>
                  <span>{t('Gönder', 'Submit')}</span>
                </span>
                <span className="palette-hint-item">
                  <span className="kbd-chip" style={{ height: 22 }}>Esc</span>
                  <span>{t('Kapat', 'Close')}</span>
                </span>
              </div>
              <span style={{ color: '#475569', fontWeight: 500 }}>
                {connectionMode === 'live' ? t('os-agentd bağlı', 'os-agentd connected') : t('aios-bridge bekleniyor', 'waiting for aios-bridge')}
              </span>
            </div>
          </section>
        </div>
      )}

      {/* Real Tier 2 Security Approval Modal (backend HMAC-SHA256 signed via agent.approve) */}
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
                  style={{
                    fontFamily: 'var(--font-display)',
                    fontSize: 24,
                    fontWeight: 700,
                    letterSpacing: '-0.025em',
                    marginTop: 3,
                  }}
                >
                  {pendingApproval.card.title}
                </h2>
              </div>
            </div>

            {pendingApproval.card.body && (
              <p style={{ fontSize: 14, color: '#1e293b', marginTop: -4 }}>
                {pendingApproval.card.body}
              </p>
            )}

            <div className="tier2-audit-box">
              <span className="tier2-audit-k">araç</span>
              <span className="tier2-audit-v">{pendingApproval.action.tool ?? pendingApproval.action.id}</span>
              <span className="tier2-audit-k">hedef</span>
              <span className="tier2-audit-v">{pendingApproval.action.target ?? '—'}</span>
              <span className="tier2-audit-k">zaman</span>
              <span className="tier2-audit-v">{new Date().toLocaleString('tr-TR')}</span>
            </div>

            <label
              className="tier2-check-row"
              onClick={() => setApprovalChecked((p) => !p)}
            >
              <span className={`custom-check ${approvalChecked ? 'is-checked' : ''}`}>
                {approvalChecked && <IconCheck size={13} />}
              </span>
              <span>Bu işlemi PolicyEngine HMAC-SHA256 imzasıyla onayla ve denetim günlüğüne yaz</span>
            </label>

            <div className="tpm-pill">
              <IconCpu size={14} />
              <span>
                {telemetry?.tpm2_present
                  ? 'Donanım TPM 2.0 + PolicyEngine HMAC-SHA256'
                  : 'os-agentd PolicyEngine · HMAC-SHA256'}
              </span>
              <span className="live-dot emerald" />
            </div>

            <div className="tier2-actions">
              <button
                type="button"
                className="btn-white-pill"
                disabled={approving}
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
                disabled={!approvalChecked || approving}
                onClick={() => void handleConfirmTier2()}
              >
                <IconShieldCheck size={16} />
                <span>{approving ? 'İmzalanıyor...' : 'İmzala ve Yürüt'}</span>
              </button>
            </div>
          </section>
        </div>
      )}

      {/* Quick System Control Popover */}
      <QuickControlPopover
        open={quickControlOpen}
        ipc={ipc}
        telemetry={telemetry}
        connectionMode={connectionMode}
        brightness={brightness}
        volume={volume}
        powerSave={manualPowerSave}
        recordingActive={recordingActive}
        onRecordingChange={setRecordingActive}
        onToggleWifi={handleToggleWifi}
        onChangeBrightness={setBrightness}
        onCommitBrightness={handleCommitBrightness}
        onChangeVolume={setVolume}
        onCommitVolume={handleCommitVolume}
        onChangePowerSave={setManualPowerSave}
        onLaunchApp={(appId, label) => {
          setQuickControlOpen(false);
          void launchNativeApp(appId, label);
        }}
        onRefreshTelemetry={syncTelemetry}
        onStatusNotice={setStatusNotice}
        onReconnect={() => ipc.connect()}
        onClose={() => setQuickControlOpen(false)}
      />

      {/* Real 37-Package AI & Modern Apps Hub */}
      <OnboardingModal
        open={packagePickerOpen}
        ipc={ipc}
        connectionMode={connectionMode}
        telemetry={telemetry}
        isPowerSave={isPowerSave}
        onClose={() => {
          setPackagePickerOpen(false);
          if (connectionMode === 'live') {
            void ipc.listInstalledApps().then((apps) => setInstalledApps(apps)).catch(() => undefined);
          }
        }}
        onConfigSaved={handleConfigSaved}
      />

      {/* Modern Light Liquid Glass File & Semantic Explorer */}
      <FilesView
        open={filesOpen}
        ipc={ipc}
        connectionMode={connectionMode}
        onLaunchApp={(appId, label, target) => void launchNativeApp(appId, label, target)}
        onStatusNotice={setStatusNotice}
        onClose={() => setFilesOpen(false)}
      />

      {/* Live Right-Side AI Copilot Drawer (Alt+Space) */}
      <CopilotDrawer
        open={copilotOpen}
        ipc={ipc}
        connectionMode={connectionMode}
        onCardAction={handleCardAction}
        onAnalyzeScreen={() => void handleAnalyzeScreen()}
        onCommitBrightness={handleCommitBrightness}
        onCommitVolume={handleCommitVolume}
        onClose={() => setCopilotOpen(false)}
      />

      {/* Bottom Floating VoicePill */}
      {!hideBottomVoice && (
        <VoicePill
          uxState={uxState}
          voiceState={voiceState}
          partialTranscript={partialTranscript}
          spokenText={spokenText}
          pttActive={pttActive}
          wakeWordEnabled={wakeWordEnabled}
          silentModeActive={paletteOpen}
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
