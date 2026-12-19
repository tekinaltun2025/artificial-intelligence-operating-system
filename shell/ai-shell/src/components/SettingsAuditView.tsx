import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useI18n, type UiLanguage } from '../i18n';
import type { AiosIpcClient, ConnectionMode } from '../ipc/client';
import type {
  A2AMessage,
  AgentConfig,
  AmbientEvent,
  AmbientTriggerRule,
  BackgroundJob,
  DisplayOutput,
  HardwareInfoResult,
  KernelStats,
  McpServerEntry,
  MemoryStats,
  PhysicalDisk,
  PolicyAuditEventParams,
  SnapshotInfo,
  SystemMetricsResult,
  SystemTelemetry,
  VaultEntry,
} from '../types/protocol';
import { IconCheck, IconDownload, IconLock, IconSearch, IconUndo } from './Icons';

interface SettingsAuditViewProps {
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  telemetry: SystemTelemetry | null;
  auditEvents: PolicyAuditEventParams[];
  initialTab?: 'audit' | 'snapshots' | 'jobs' | 'kernel' | 'hardware';
  powerSave: boolean;
  liquidGlassEnabled: boolean;
  onTogglePowerSave: (v: boolean) => void;
  onToggleLiquidGlass: (v: boolean) => void;
  onConfigSaved: (cfg: AgentConfig) => void;
  onRefreshTelemetry: () => void;
  onOpenPackages: () => void;
  onLaunchApp: (appId: string, label: string) => void;
  onStatusNotice: (msg: string) => void;
  onClose: () => void;
}

function formatTime(ts: string): string {
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return ts;
  return date.toLocaleTimeString('tr-TR', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '0 B';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

export const SettingsAuditView: React.FC<SettingsAuditViewProps> = ({
  ipc,
  connectionMode,
  telemetry,
  auditEvents,
  initialTab = 'audit',
  powerSave,
  liquidGlassEnabled,
  onTogglePowerSave,
  onToggleLiquidGlass,
  onConfigSaved,
  onRefreshTelemetry,
  onOpenPackages,
  onLaunchApp,
  onStatusNotice,
  onClose,
}) => {
  const { lang, setLang, t } = useI18n();
  const [airGapped, setAirGapped] = useState(true);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);
  const [localLlmUrl, setLocalLlmUrl] = useState('http://127.0.0.1:8080/v1/chat/completions');
  const [localLlmModel, setLocalLlmModel] = useState('qwen2.5:latest');
  const [cloudLlmUrl, setCloudLlmUrl] = useState('');
  const [cloudApiKey, setCloudApiKey] = useState('');
  const [saving, setSaving] = useState(false);
  const [testingLlm, setTestingLlm] = useState(false);
  const [llmTestMsg, setLlmTestMsg] = useState<string | null>(null);
  const [fetchingModels, setFetchingModels] = useState(false);

  const [rightTab, setRightTab] = useState<'audit' | 'snapshots' | 'jobs' | 'kernel' | 'hardware'>(initialTab);
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<'all' | 'tier2' | 'denied'>('all');

  const [metrics, setMetrics] = useState<SystemMetricsResult | null>(null);
  const [unloadingLlm, setUnloadingLlm] = useState(false);
  const [displays, setDisplays] = useState<DisplayOutput[]>([]);
  const [nightLightActive, setNightLightActive] = useState(false);
  const [vaultEntries, setVaultEntries] = useState<VaultEntry[]>([]);
  const [vaultKey, setVaultKey] = useState('OPENAI_API_KEY');
  const [vaultVal, setVaultVal] = useState('');
  const [disks, setDisks] = useState<PhysicalDisk[]>([]);
  const [selectedDisk, setSelectedDisk] = useState('');
  const [diskEncrypt, setDiskEncrypt] = useState(true);
  const [diskTpm2, setDiskTpm2] = useState(false);
  const [diskBusy, setDiskBusy] = useState(false);
  const [diskOutput, setDiskOutput] = useState<string | null>(null);
  const [hwInfo, setHwInfo] = useState<HardwareInfoResult | null>(null);
  const [installingDrivers, setInstallingDrivers] = useState(false);

  const [memoryStats, setMemoryStats] = useState<MemoryStats | null>(null);
  const [snapshots, setSnapshots] = useState<SnapshotInfo[]>([]);
  const [snapTarget, setSnapTarget] = useState('/home/aios/Documents');
  const [snapBusy, setSnapBusy] = useState(false);
  const [jobs, setJobs] = useState<BackgroundJob[]>([]);

  const [kernelStats, setKernelStats] = useState<KernelStats | null>(null);
  const [triggerRules, setTriggerRules] = useState<AmbientTriggerRule[]>([]);
  const [triggerEvents, setTriggerEvents] = useState<AmbientEvent[]>([]);
  const [a2aMessages, setA2AMessages] = useState<A2AMessage[]>([]);
  const [a2aTopic, setA2ATopic] = useState('task');
  const [a2aText, setA2AText] = useState('');
  const [semName, setSemName] = useState('');
  const [semQuery, setSemQuery] = useState('');
  const [mcpServers, setMcpServers] = useState<McpServerEntry[]>([]);
  const [mcpName, setMcpName] = useState('');
  const [mcpEndpoint, setMcpEndpoint] = useState('');

  const loadHardwareData = useCallback(() => {
    void ipc.getSystemMetrics().then((m) => setMetrics(m)).catch(() => undefined);
    void ipc
      .listDisplays()
      .then((d) => {
        setDisplays(d.outputs ?? []);
        setNightLightActive(Boolean(d.night_light_active));
      })
      .catch(() => undefined);
    void ipc.listVault().then((v) => setVaultEntries(v)).catch(() => undefined);
    void ipc
      .listDisks()
      .then((dk) => {
        setDisks(dk);
        setSelectedDisk((prev) => {
          if (prev && dk.some((x) => x.path === prev)) return prev;
          const firstSafe = dk.find((x) => !x.is_running_os_disk);
          return firstSafe?.path ?? '';
        });
      })
      .catch(() => undefined);
    void ipc.getHardwareInfo().then((hw) => setHwInfo(hw)).catch(() => undefined);
  }, [ipc]);

  useEffect(() => {
    if (rightTab !== 'hardware' || connectionMode !== 'live') return;
    void loadHardwareData();
    const id = window.setInterval(() => {
      void ipc.getSystemMetrics().then((m) => setMetrics(m)).catch(() => undefined);
    }, 3000);
    return () => window.clearInterval(id);
  }, [rightTab, connectionMode, ipc, loadHardwareData]);

  const handleDiskInstall = async (dryRun: boolean) => {
    if (!selectedDisk || diskBusy) return;
    setDiskBusy(true);
    setDiskOutput(null);
    try {
      let approvalToken;
      if (!dryRun) {
        approvalToken = await ipc.requestApprovalToken({
          id: 'disk-install',
          label: 'Diske Kalıcı Kurulum',
          tier: 2,
          tool: 'system.disk_install',
          target: selectedDisk,
        });
      }
      const res = await ipc.installToDisk({
        target: selectedDisk,
        encrypt: diskEncrypt,
        tpm2: diskTpm2,
        dry_run: dryRun,
        approval_token: approvalToken,
      });
      setDiskOutput(res.output || res.summary);
      onStatusNotice(res.summary);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Disk kurulum hatası.';
      setDiskOutput(msg);
      onStatusNotice(msg);
    } finally {
      setDiskBusy(false);
    }
  };

  const loadAuxData = useCallback(async () => {
    try {
      const [stats, snaps, jobList, kStats, trig, a2a, mcps] = await Promise.all([
        ipc.getMemoryStats().catch(() => null),
        ipc.listSnapshots().catch(() => []),
        ipc.listJobs().catch(() => []),
        ipc.getKernelStats().catch(() => null),
        ipc.listTriggers().catch(() => ({ rules: [], events: [] })),
        ipc.readA2A(15).catch(() => []),
        ipc.listMcpServers().catch(() => []),
      ]);
      if (stats) setMemoryStats(stats);
      setSnapshots(snaps);
      setJobs(jobList);
      if (kStats) setKernelStats(kStats);
      setTriggerRules(trig.rules);
      setTriggerEvents(trig.events);
      setA2AMessages(a2a);
      setMcpServers(mcps);
    } catch {
      // ignore offline
    }
  }, [ipc]);

  useEffect(() => {
    let active = true;
    void ipc
      .getConfig()
      .then((cfg) => {
        if (!active) return;
        setAirGapped(Boolean(cfg.air_gapped_mode));
        setWakeWordEnabled(Boolean(cfg.wake_word_enabled));
        if (cfg.local_llm_url) setLocalLlmUrl(cfg.local_llm_url);
        if (cfg.local_llm_model) setLocalLlmModel(cfg.local_llm_model);
        setCloudLlmUrl(cfg.cloud_llm_url ?? '');
        setCloudApiKey(cfg.cloud_api_key ?? '');
      })
      .catch(() => undefined);
    void loadAuxData();
    return () => {
      active = false;
    };
  }, [ipc, loadAuxData]);

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const saved = await ipc.setConfig({
        air_gapped_mode: airGapped,
        wake_word_enabled: wakeWordEnabled,
        local_llm_url: localLlmUrl.trim(),
        local_llm_model: localLlmModel.trim() || 'local-q4',
        cloud_llm_url: cloudLlmUrl.trim() || null,
        cloud_api_key: cloudApiKey.trim() || null,
        language: lang,
      });
      onConfigSaved(saved);
      onRefreshTelemetry();
    } catch (err) {
      onStatusNotice(
        err instanceof Error ? `Ayarlar kaydedilemedi: ${err.message}` : 'Ayarlar kaydedilemedi.',
      );
    } finally {
      setSaving(false);
    }
  };

  const handleTestLlm = async () => {
    setTestingLlm(true);
    setLlmTestMsg(null);
    try {
      const res = await ipc.testLlm();
      setLlmTestMsg(res.message);
      onStatusNotice(res.message);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Test başarısız.';
      setLlmTestMsg(msg);
      onStatusNotice(msg);
    } finally {
      setTestingLlm(false);
    }
  };

  const handleFetchVoiceModels = async () => {
    if (fetchingModels) return;
    setFetchingModels(true);
    onStatusNotice('Whisper + Piper Türkçe/İngilizce ses modelleri indiriliyor...');
    try {
      const res = await ipc.fetchVoiceModels();
      onStatusNotice(res.summary);
      onRefreshTelemetry();
      void loadAuxData();
    } catch (err) {
      onStatusNotice(
        err instanceof Error ? `Ses modelleri indirilemedi: ${err.message}` : 'İndirme başarısız.',
      );
    } finally {
      setFetchingModels(false);
    }
  };

  const handleCreateSnapshot = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!snapTarget.trim() || snapBusy) return;
    setSnapBusy(true);
    try {
      const res = await ipc.createSnapshot('manuel', snapTarget.trim());
      onStatusNotice(res.summary ?? (res.ok ? 'Anlık görüntü oluşturuldu.' : 'Başarısız.'));
      void loadAuxData();
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Anlık görüntü oluşturulamadı.');
    } finally {
      setSnapBusy(false);
    }
  };

  const handleRestoreSnapshot = async (id: string) => {
    if (snapBusy) return;
    setSnapBusy(true);
    try {
      const res = await ipc.restoreSnapshot(id);
      onStatusNotice(res.summary ?? (res.ok ? 'Anlık görüntü geri yüklendi.' : 'Geri yükleme başarısız.'));
      void loadAuxData();
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Geri yükleme hatası.');
    } finally {
      setSnapBusy(false);
    }
  };

  const filteredLogs = useMemo(() => {
    const q = query.trim().toLocaleLowerCase('tr-TR');
    return auditEvents.filter((entry) => {
      if (filter === 'tier2' && entry.tier !== 2) return false;
      if (filter === 'denied' && entry.decision !== 'denied') return false;
      if (!q) return true;
      return (
        entry.action.toLocaleLowerCase('tr-TR').includes(q) ||
        entry.target.toLocaleLowerCase('tr-TR').includes(q) ||
        entry.decision.toLocaleLowerCase('tr-TR').includes(q)
      );
    });
  }, [auditEvents, filter, query]);

  return (
    <div className="settings-stage">
      <section className="lg-surface settings-glass-window" aria-label="Ayarlar ve Sistem Yönetimi">
        {/* Left Column: Real OS, LLM, Security & Memory Settings */}
        <div className="settings-col" style={{ overflowY: 'auto', paddingRight: 4 }}>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <h1 className="settings-h1">{t('Ayarlar', 'Settings')}</h1>
            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 32, padding: '0 12px', fontSize: 13 }}
              onClick={onClose}
            >
              {t('Kapat', 'Close')}
            </button>
          </div>

          {/* Live Interface & Assistant Language Card */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
              {t('DİL / LANGUAGE', 'LANGUAGE / DİL')}
            </div>
            <div className="settings-row">
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                  {t('Arayüz & Asistan Dili', 'Interface & Assistant Language')}
                </div>
                <div style={{ fontSize: 11.5, color: '#64748b' }}>
                  {t('Anında uygulanır ve kaydedilir', 'Applied immediately and saved')}
                </div>
              </div>
              <div style={{ display: 'flex', gap: 6 }}>
                {(['tr', 'en'] as UiLanguage[]).map((code) => (
                  <button
                    key={code}
                    type="button"
                    className={`audit-filter-btn ${lang === code ? 'is-active' : ''}`}
                    style={{ height: 28, padding: '0 10px', fontSize: 11.5 }}
                    onClick={() => {
                      setLang(code);
                      if (connectionMode === 'live') {
                        void ipc.setConfig({ language: code }).catch(() => undefined);
                      }
                      onStatusNotice(
                        code === 'en'
                          ? 'Language switched to English.'
                          : 'Arayüz dili Türkçe olarak ayarlandı.',
                      );
                    }}
                  >
                    {code === 'tr' ? 'Türkçe' : 'English'}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <form className="settings-card" onSubmit={(e) => void handleSaveConfig(e)}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
                {t('AJAN & LLM YÖNLENDİRİCİ', 'AGENT & LLM ROUTER')}
              </span>
              <span className={`tier-tag ${connectionMode === 'live' ? 't0' : 't2'}`} style={{ fontSize: 10.5 }}>
                {connectionMode === 'live' ? t('Canlı', 'Live') : t('Çevrimdışı', 'Offline')}
              </span>
            </div>

            <div className="settings-row">
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>{t('Air-Gapped Mod', 'Air-Gapped Mode')}</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>{t('Yalnızca yerel LLM kullan', 'Use local LLM only')}</div>
              </div>
              <button
                type="button"
                className={`toggle-switch ${airGapped ? 'is-on' : ''}`}
                onClick={() => setAirGapped((p) => !p)}
                role="switch"
                aria-checked={airGapped}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>{t('Wake-Word Dinleme', 'Wake-Word Listening')}</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>{t('Pil %20 altına inince durur', 'Auto-pauses below 20% battery')}</div>
              </div>
              <button
                type="button"
                className={`toggle-switch ${wakeWordEnabled ? 'is-on' : ''}`}
                onClick={() => setWakeWordEnabled((p) => !p)}
                role="switch"
                aria-checked={wakeWordEnabled}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>{t('Yerel LLM URL', 'Local LLM URL')}</span>
              <input
                type="url"
                className="settings-input mono"
                value={localLlmUrl}
                onChange={(e) => setLocalLlmUrl(e.target.value)}
                placeholder="http://127.0.0.1:11434/v1/chat/completions"
              />
            </label>

            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ flex: 1, height: 26, padding: '0 8px', fontSize: 11 }}
                onClick={() => setLocalLlmUrl('http://127.0.0.1:11434/v1/chat/completions')}
              >
                Ollama (:11434)
              </button>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ flex: 1, height: 26, padding: '0 8px', fontSize: 11 }}
                onClick={() => setLocalLlmUrl('http://127.0.0.1:8080/v1/chat/completions')}
              >
                llama-server (:8080)
              </button>
            </div>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>{t('Yerel Model Adı', 'Local Model Name')}</span>
              <input
                type="text"
                className="settings-input mono"
                value={localLlmModel}
                onChange={(e) => setLocalLlmModel(e.target.value)}
                placeholder="qwen2.5:latest veya llava"
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>
                {t('Bulut LLM URL (Opsiyonel)', 'Cloud LLM URL (Optional)')}
              </span>
              <input
                type="url"
                className="settings-input mono"
                value={cloudLlmUrl}
                onChange={(e) => setCloudLlmUrl(e.target.value)}
                disabled={airGapped}
                placeholder="https://api.openai.com/v1/chat/completions"
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>
                {t('Bulut API Anahtarı (0600 korumalı)', 'Cloud API Key (0600 protected)')}
              </span>
              <input
                type="password"
                className="settings-input mono"
                value={cloudApiKey}
                onChange={(e) => setCloudApiKey(e.target.value)}
                disabled={airGapped}
                placeholder="İsteğe bağlı Bearer anahtarı"
              />
            </label>

            <div style={{ display: 'flex', gap: 8, marginTop: 2 }}>
              <button
                type="submit"
                className="btn-dark-pill"
                style={{ flex: 1, height: 36, justifyContent: 'center', fontSize: 13 }}
                disabled={saving}
              >
                <IconCheck size={14} />
                <span>{saving ? t('Kaydediliyor...', 'Saving...') : t('Kaydet', 'Save')}</span>
              </button>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 36, padding: '0 12px', fontSize: 12.5, border: '1px solid #cbd5e1' }}
                disabled={testingLlm || connectionMode !== 'live'}
                onClick={() => void handleTestLlm()}
              >
                {testingLlm ? '...' : t('Test Et', 'Test')}
              </button>
            </div>

            {llmTestMsg && (
              <div style={{ fontSize: 12, color: '#334155', background: '#f8fafc', padding: '7px 10px', borderRadius: 10 }}>
                {llmTestMsg}
              </div>
            )}
          </form>

          {/* Real Semantic Memory & Hardware Security Card */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
              {t('ANLAMSAL BELLEK & DONANIM GÜVENLİĞİ', 'SEMANTIC MEMORY & HARDWARE SECURITY')}
            </div>

            <div className="settings-row">
              <span style={{ fontSize: 13, fontWeight: 600 }}>{t('İndeksli Belge / Pano', 'Indexed Docs / Clipboard')}</span>
              <span className="tier-tag t0">
                {memoryStats ? `${memoryStats.document_count} ${t('kayıt', 'items')}` : '—'}
              </span>
            </div>

            <div className="settings-row">
              <span style={{ fontSize: 13, fontWeight: 600 }}>{t('TPM 2.0 / Biyometrik', 'TPM 2.0 / Biometrics')}</span>
              <span style={{ fontSize: 12, color: '#475569', fontWeight: 600 }}>
                {telemetry
                  ? `${telemetry.tpm2_present ? t('TPM2 Var', 'TPM2 OK') : t('TPM2 Yok', 'No TPM2')} · ${
                      telemetry.biometric_available ? t('Parmak İzi Var', 'Fingerprint OK') : t('Parmak İzi Yok', 'No Fingerprint')
                    }`
                  : '—'}
              </span>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <div>
                <div style={{ fontSize: 13, fontWeight: 600 }}>{t('Whisper & Piper Modelleri', 'Whisper & Piper Models')}</div>
                <div style={{ fontSize: 11.5, color: '#64748b' }}>
                  {telemetry?.voice_models_ready
                    ? t('Kurulu (/var/lib/aios/models)', 'Installed (/var/lib/aios/models)')
                    : t('Henüz indirilmedi', 'Not downloaded yet')}
                </div>
              </div>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ height: 30, padding: '0 10px', fontSize: 11.5, display: 'inline-flex', alignItems: 'center', gap: 5 }}
                disabled={fetchingModels || connectionMode !== 'live'}
                onClick={() => void handleFetchVoiceModels()}
              >
                <IconDownload size={12} />
                <span>{fetchingModels ? t('İndiriliyor...', 'Downloading...') : t('İndir', 'Download')}</span>
              </button>
            </div>

            {!telemetry?.llm_ready && (
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 32, fontSize: 12, border: '1px solid #cbd5e1' }}
                onClick={onOpenPackages}
              >
                {t("Paket Merkezi'nden Ollama Kur", 'Install Ollama from Package Hub')}
              </button>
            )}
          </div>

          {/* Görünüm ve Güç */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
              {t('GÖRÜNÜM VE GÜÇ', 'APPEARANCE & POWER')}
            </div>
            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>{t('Liquid Glass efektleri', 'Liquid Glass effects')}</span>
              <button
                type="button"
                className={`toggle-switch ${liquidGlassEnabled ? 'is-on' : ''}`}
                onClick={() => onToggleLiquidGlass(!liquidGlassEnabled)}
                role="switch"
                aria-checked={liquidGlassEnabled}
              >
                <span className="toggle-thumb" />
              </button>
            </div>
            <div className="settings-row-divider" />
            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>{t('Düşük güç modu', 'Low power mode')}</span>
              <button
                type="button"
                className={`toggle-switch ${powerSave ? 'is-on' : ''}`}
                onClick={() => onTogglePowerSave(!powerSave)}
                role="switch"
                aria-checked={powerSave}
              >
                <span className="toggle-thumb" />
              </button>
            </div>
          </div>
        </div>

        {/* Right Column: Live Audit Log | Undoable OS Snapshots | Background Jobs */}
        <div className="settings-col">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className={`audit-filter-btn ${rightTab === 'audit' ? 'is-active' : ''}`}
                onClick={() => setRightTab('audit')}
              >
                {t('Denetim Günlüğü', 'Audit Log')} ({auditEvents.length})
              </button>
              <button
                type="button"
                className={`audit-filter-btn ${rightTab === 'snapshots' ? 'is-active' : ''}`}
                onClick={() => {
                  setRightTab('snapshots');
                  void loadAuxData();
                }}
              >
                {t('Geri Al / Snapshot', 'Undo / Snapshots')} ({snapshots.length})
              </button>
              <button
                type="button"
                className={`audit-filter-btn ${rightTab === 'jobs' ? 'is-active' : ''}`}
                onClick={() => {
                  setRightTab('jobs');
                  void loadAuxData();
                }}
              >
                {t('Görevler', 'Jobs')} ({jobs.length})
              </button>
              <button
                type="button"
                className={`audit-filter-btn ${rightTab === 'kernel' ? 'is-active' : ''}`}
                onClick={() => {
                  setRightTab('kernel');
                  void loadAuxData();
                }}
              >
                {t('AIOS Çekirdek', 'AIOS Kernel')}
              </button>
              <button
                type="button"
                className={`audit-filter-btn ${rightTab === 'hardware' ? 'is-active' : ''}`}
                onClick={() => {
                  setRightTab('hardware');
                  void loadHardwareData();
                }}
              >
                {t('Donanım & Sistem', 'Hardware & System')}
              </button>
            </div>
          </div>

          <div className="audit-white-panel">
            {rightTab === 'audit' && (
              <>
                <div className="audit-toolbar">
                  <div className="audit-search-wrap">
                    <IconSearch size={15} />
                    <input
                      type="text"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder="Canlı günlükte ara..."
                      aria-label="Denetim günlüğünde ara"
                    />
                  </div>
                  <button
                    type="button"
                    className={`audit-filter-btn ${filter === 'all' ? 'is-active' : ''}`}
                    onClick={() => setFilter('all')}
                  >
                    Tümü
                  </button>
                  <button
                    type="button"
                    className={`audit-filter-btn ${filter === 'tier2' ? 'is-active' : ''}`}
                    onClick={() => setFilter('tier2')}
                  >
                    Tier 2
                  </button>
                  <button
                    type="button"
                    className={`audit-filter-btn ${filter === 'denied' ? 'is-active' : ''}`}
                    onClick={() => setFilter('denied')}
                  >
                    Reddedilen
                  </button>
                </div>

                <div style={{ flex: 1, overflowY: 'auto' }}>
                  {filteredLogs.length === 0 ? (
                    <div className="audit-empty-state">
                      Bu oturumda henüz ajan denetim kaydı yok.
                    </div>
                  ) : (
                    <table className="audit-table">
                      <thead>
                        <tr>
                          <th>ZAMAN</th>
                          <th>ARAÇ</th>
                          <th>HEDEF</th>
                          <th>TIER</th>
                          <th>KARAR</th>
                        </tr>
                      </thead>
                      <tbody>
                        {filteredLogs.map((row, idx) => (
                          <tr key={`${row.timestamp}-${row.action}-${idx}`}>
                            <td style={{ color: '#334155', whiteSpace: 'nowrap' }}>{formatTime(row.timestamp)}</td>
                            <td className="mono" style={{ fontWeight: 500 }}>{row.action}</td>
                            <td className="mono" style={{ color: '#334155' }}>{row.target}</td>
                            <td><span className={`tier-tag t${row.tier}`}>T{row.tier}</span></td>
                            <td><span className="audit-sig">{row.decision}</span></td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>

                <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5, color: '#475569', paddingTop: 6 }}>
                  <IconLock size={13} />
                  <span>Politika motoru (aios-policy) tüm Tier 0/1/2 araç çağrılarını gerçek zamanlı kaydeder.</span>
                </div>
              </>
            )}

            {rightTab === 'snapshots' && (
              <>
                <form style={{ display: 'flex', gap: 8 }} onSubmit={(e) => void handleCreateSnapshot(e)}>
                  <input
                    type="text"
                    className="settings-input mono"
                    value={snapTarget}
                    onChange={(e) => setSnapTarget(e.target.value)}
                    placeholder="Yedeklenecek klasör veya dosya yolu..."
                  />
                  <button
                    type="submit"
                    className="btn-dark-pill"
                    style={{ height: 36, padding: '0 16px', fontSize: 12.5, flexShrink: 0 }}
                    disabled={snapBusy || connectionMode !== 'live'}
                  >
                    {snapBusy ? '...' : 'Snapshot Al'}
                  </button>
                </form>

                <div style={{ flex: 1, overflowY: 'auto' }}>
                  {snapshots.length === 0 ? (
                    <div className="audit-empty-state">
                      Henüz anlık görüntü (snapshot) yok. Silme işlemlerinden önce otomatik alınır
                      veya yukarıdan manuel oluşturabilirsiniz.
                    </div>
                  ) : (
                    <table className="audit-table">
                      <thead>
                        <tr>
                          <th>ZAMAN</th>
                          <th>ETİKET</th>
                          <th>HEDEF</th>
                          <th>BOYUT</th>
                          <th>İŞLEM</th>
                        </tr>
                      </thead>
                      <tbody>
                        {snapshots.map((snap) => (
                          <tr key={snap.id}>
                            <td style={{ whiteSpace: 'nowrap' }}>{formatTime(snap.created_at)}</td>
                            <td><span className="pkg-method-chip">{snap.label}</span></td>
                            <td className="mono" style={{ fontSize: 12 }}>{snap.target}</td>
                            <td style={{ whiteSpace: 'nowrap' }}>{formatBytes(snap.size_bytes)}</td>
                            <td>
                              <button
                                type="button"
                                className="audit-filter-btn"
                                style={{ height: 28, padding: '0 10px', fontSize: 11.5, display: 'inline-flex', alignItems: 'center', gap: 5 }}
                                disabled={snapBusy}
                                onClick={() => void handleRestoreSnapshot(snap.id)}
                              >
                                <IconUndo size={12} /> Geri Yükle
                              </button>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </>
            )}

            {rightTab === 'jobs' && (
              <div style={{ flex: 1, overflowY: 'auto' }}>
                {jobs.length === 0 ? (
                  <div className="audit-empty-state">
                    Bu oturumda çalışan veya tamamlanan arka plan görevi yok.
                  </div>
                ) : (
                  <table className="audit-table">
                    <thead>
                      <tr>
                        <th>BAŞLANGIÇ</th>
                        <th>GÖREV</th>
                        <th>DURUM</th>
                        <th>ÖZET</th>
                      </tr>
                    </thead>
                    <tbody>
                      {jobs.map((job) => (
                        <tr key={job.id}>
                          <td style={{ whiteSpace: 'nowrap' }}>{formatTime(job.started_at)}</td>
                          <td style={{ fontWeight: 600 }}>{job.title}</td>
                          <td>
                            <span
                              className={`pkg-status-pill ${
                                job.status === 'completed'
                                  ? 'is-installed'
                                  : job.status === 'running'
                                    ? 'is-simulated'
                                    : 'is-failed'
                              }`}
                            >
                              {job.status === 'running'
                                ? 'ÇALIŞIYOR'
                                : job.status === 'completed'
                                  ? 'TAMAMLANDI'
                                  : 'HATA'}
                            </span>
                          </td>
                          <td style={{ fontSize: 12, color: '#475569' }}>{job.summary ?? '—'}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            )}

            {rightTab === 'kernel' && (
              <div style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
                {/* AIOS Scheduler & Context Stats */}
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 10 }}>
                  <div className="card-item">
                    <div className="kicker-text" style={{ fontSize: 10 }}>ZAMANLAYICI</div>
                    <div style={{ fontSize: 16, fontWeight: 700, marginTop: 4 }}>
                      {kernelStats ? `${kernelStats.scheduler.active_slots}/${kernelStats.scheduler.max_concurrency}` : '—'}
                    </div>
                  </div>
                  <div className="card-item">
                    <div className="kicker-text" style={{ fontSize: 10 }}>TOPLAM TOKEN</div>
                    <div style={{ fontSize: 16, fontWeight: 700, marginTop: 4 }}>
                      {kernelStats ? kernelStats.scheduler.total_tokens : 0}
                    </div>
                  </div>
                  <div className="card-item">
                    <div className="kicker-text" style={{ fontSize: 10 }}>BAĞLAM SAYFASI</div>
                    <div style={{ fontSize: 16, fontWeight: 700, marginTop: 4 }}>
                      {kernelStats ? kernelStats.contexts_count : 0}
                    </div>
                  </div>
                  <div className="card-item">
                    <div className="kicker-text" style={{ fontSize: 10 }}>A2A MESAJI</div>
                    <div style={{ fontSize: 16, fontWeight: 700, marginTop: 4 }}>
                      {kernelStats ? kernelStats.blackboard_count : 0}
                    </div>
                  </div>
                </div>

                {/* Proactive Ambient Triggers */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>PROAKTİF AMBIENT TETİKLEYİCİLER</div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                    {triggerRules.map((rule) => (
                      <div key={rule.id} className="card-item" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
                        <div>
                          <div style={{ fontSize: 13, fontWeight: 600 }}>{rule.name}</div>
                          <div style={{ fontSize: 12, color: '#64748b' }}>{rule.description}</div>
                        </div>
                        <button
                          type="button"
                          className={`toggle-switch ${rule.enabled ? 'is-on' : ''}`}
                          onClick={() => {
                            void ipc.toggleTrigger(rule.id, !rule.enabled).then(() => void loadAuxData());
                          }}
                          role="switch"
                          aria-checked={rule.enabled}
                        >
                          <span className="toggle-thumb" />
                        </button>
                      </div>
                    ))}
                  </div>
                  {triggerEvents.length > 0 && (
                    <div style={{ marginTop: 8, display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {triggerEvents.slice(0, 5).map((ev) => (
                        <div key={ev.id} className="card-item" style={{ background: ev.severity === 'warning' ? '#fffbeb' : '#f8fafc' }}>
                          <div style={{ fontSize: 12.5, fontWeight: 700 }}>{ev.title}</div>
                          <div style={{ fontSize: 12, color: '#475569' }}>{ev.detail}</div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Semantic Virtual Folders (~/Semantic/) */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>ANLAMSAL SANAL KLASÖR (~/Semantic/)</div>
                  <form
                    style={{ display: 'flex', gap: 8 }}
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!semName.trim() || !semQuery.trim()) return;
                      void ipc.createSemanticView(semName.trim(), semQuery.trim()).then((r) => {
                        onStatusNotice(r.summary);
                        setSemName('');
                        setSemQuery('');
                      });
                    }}
                  >
                    <input
                      type="text"
                      className="settings-input"
                      style={{ width: 160 }}
                      value={semName}
                      onChange={(e) => setSemName(e.target.value)}
                      placeholder="Klasör adı (Faturalar)"
                    />
                    <input
                      type="text"
                      className="settings-input"
                      value={semQuery}
                      onChange={(e) => setSemQuery(e.target.value)}
                      placeholder="Anlamsal arama sorgusu..."
                    />
                    <button type="submit" className="btn-dark-pill" style={{ height: 36, padding: '0 14px', fontSize: 12, flexShrink: 0 }}>
                      Oluştur
                    </button>
                  </form>
                </div>

                {/* A2A Shared Blackboard */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>A2A PAYLAŞILAN GÖREV TAHTASI (BLACKBOARD)</div>
                  <form
                    style={{ display: 'flex', gap: 8, marginBottom: 8 }}
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!a2aText.trim()) return;
                      void ipc.postA2A('user-shell', '*', a2aTopic || 'task', { text: a2aText.trim() }).then(() => {
                        setA2AText('');
                        void loadAuxData();
                      });
                    }}
                  >
                    <input
                      type="text"
                      className="settings-input"
                      style={{ width: 120 }}
                      value={a2aTopic}
                      onChange={(e) => setA2ATopic(e.target.value)}
                      placeholder="Konu"
                    />
                    <input
                      type="text"
                      className="settings-input"
                      value={a2aText}
                      onChange={(e) => setA2AText(e.target.value)}
                      placeholder="Ajanlara (claude-code, opencode, codex...) not bırak..."
                    />
                    <button type="submit" className="btn-dark-pill" style={{ height: 36, padding: '0 14px', fontSize: 12, flexShrink: 0 }}>
                      Yayınla
                    </button>
                  </form>
                  {a2aMessages.length === 0 ? (
                    <div style={{ fontSize: 12, color: '#64748b' }}>Henüz A2A mesajı yok.</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {a2aMessages.slice(0, 6).map((m) => (
                        <div key={m.id} className="card-item" style={{ fontSize: 12 }}>
                          <strong>{m.from_agent} → {m.to_agent}</strong> <span className="pkg-method-chip">{m.topic}</span>
                          <div className="mono" style={{ marginTop: 3, color: '#334155' }}>
                            {typeof m.payload === 'string' ? m.payload : JSON.stringify(m.payload)}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* External MCP Server Registry */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>HARİCİ MCP SUNUCULARI ({mcpServers.length})</div>
                  <form
                    style={{ display: 'flex', gap: 8, marginBottom: 8 }}
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!mcpName.trim() || !mcpEndpoint.trim()) return;
                      const id = mcpName.trim().toLowerCase().replace(/[^a-z0-9-]+/g, '-');
                      void ipc
                        .upsertMcpServer({
                          id,
                          name: mcpName.trim(),
                          transport: mcpEndpoint.startsWith('http') ? 'http' : 'stdio',
                          endpoint: mcpEndpoint.trim(),
                          enabled: true,
                        })
                        .then(() => {
                          setMcpName('');
                          setMcpEndpoint('');
                          onStatusNotice(`MCP sunucusu eklendi: ${mcpName.trim()}`);
                          void loadAuxData();
                        });
                    }}
                  >
                    <input
                      type="text"
                      className="settings-input"
                      style={{ width: 150 }}
                      value={mcpName}
                      onChange={(e) => setMcpName(e.target.value)}
                      placeholder="Ad (GitHub MCP)"
                    />
                    <input
                      type="text"
                      className="settings-input mono"
                      value={mcpEndpoint}
                      onChange={(e) => setMcpEndpoint(e.target.value)}
                      placeholder="http://... veya npx -y @modelcontextprotocol/..."
                    />
                    <button type="submit" className="btn-dark-pill" style={{ height: 36, padding: '0 14px', fontSize: 12, flexShrink: 0 }}>
                      Ekle
                    </button>
                  </form>
                  {mcpServers.map((s) => (
                    <div key={s.id} className="card-item" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 6 }}>
                      <div style={{ fontSize: 12 }}>
                        <strong>{s.name}</strong> <span className="pkg-method-chip">{s.transport}</span>
                        <div className="mono" style={{ color: '#475569' }}>{s.endpoint}</div>
                      </div>
                      <button
                        type="button"
                        className="audit-filter-btn"
                        style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                        onClick={() => void ipc.removeMcpServer(s.id).then(() => void loadAuxData())}
                      >
                        Sil
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {rightTab === 'hardware' && (
              <div style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
                {/* 0. Detailed Ubuntu/Wayland System Settings Control Center */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>
                    {t('AYRINTILI SİSTEM AYARLARI (GRAFİKSEL ARAÇLAR)', 'DETAILED SYSTEM SETTINGS (GRAPHICAL TOOLS)')}
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 8 }}>
                    {[
                      {
                        id: 'pavucontrol',
                        title: t('Ses Mikseri (PipeWire)', 'Audio Mixer (PipeWire)'),
                        sub: t('Uygulama sesleri, HDMI/Bluetooth profilleri, giriş/çıkış', 'Per-app streams, HDMI/Bluetooth profiles, input/output'),
                      },
                      {
                        id: 'wdisplays',
                        title: t('Ekran & Grafik Yerleşimi', 'Display & Graphics Layout'),
                        sub: t('Çoklu monitör konumu, çözünürlük, Hz, yön ve ölçek', 'Multi-monitor layout, resolution, Hz, rotation & scale'),
                      },
                      {
                        id: 'nm-connection-editor',
                        title: t('Ağ, VPN & Statik IP', 'Network, VPN & Static IP'),
                        sub: t('Wi-Fi, Ethernet, WireGuard/OpenVPN, DNS, Hotspot', 'Wi-Fi, Ethernet, WireGuard/OpenVPN, DNS & Hotspot'),
                      },
                      {
                        id: 'blueman-manager',
                        title: t('Bluetooth Yöneticisi', 'Bluetooth Manager'),
                        sub: t('Eşleştirme, güvenilir cihazlar, OBEX dosya, ses profili', 'Pairing, trusted devices, OBEX file transfer, audio'),
                      },
                      {
                        id: 'gnome-disks',
                        title: t('Diskler & SMART Sağlık', 'Disks & SMART Health'),
                        sub: t('Bölümleme, LUKS şifreleme, bağlama ve hız testi', 'Partitioning, LUKS encryption, mount & benchmarks'),
                      },
                      {
                        id: 'baobab',
                        title: t('Disk Kullanım Analizi', 'Disk Usage Analyzer'),
                        sub: t('Klasör bazlı depolama ve büyük dosya taraması', 'Folder storage breakdown and large file scanner'),
                      },
                      {
                        id: 'hardinfo2',
                        title: t('Donanım & Sensör Raporu', 'Hardware & Sensor Report'),
                        sub: t('GPU/Vulkan, CPU, PCI/USB aygıtları, ısı ve kıyaslama', 'GPU/Vulkan, CPU, PCI/USB devices, thermals & benchmarks'),
                      },
                      {
                        id: 'system-config-printer',
                        title: t('Yazıcılar (CUPS)', 'Printers (CUPS)'),
                        sub: t('USB ve yerel ağ yazıcılarını otomatik bul ve yönet', 'Discover and manage USB and network printers'),
                      },
                    ].map((tool) => (
                      <button
                        key={tool.id}
                        type="button"
                        className="card-item"
                        style={{
                          textAlign: 'left',
                          cursor: 'pointer',
                          display: 'flex',
                          flexDirection: 'column',
                          gap: 3,
                        }}
                        disabled={connectionMode !== 'live'}
                        onClick={() => onLaunchApp(tool.id, tool.title)}
                      >
                        <div style={{ fontSize: 13, fontWeight: 700, color: '#0f172a' }}>{tool.title}</div>
                        <div style={{ fontSize: 11.5, color: '#64748b' }}>{tool.sub}</div>
                      </button>
                    ))}
                  </div>
                </div>

                {/* 0.5 Hardware Power Profile, Keyboard Layout & GPU Drivers */}
                <div className="card-item" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                  <div className="kicker-text">{t('GÜÇ PROFİLİ, KLAVYE & GPU SÜRÜCÜLERİ', 'POWER PROFILE, KEYBOARD & GPU DRIVERS')}</div>

                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' }}>
                    <span style={{ fontSize: 12.5, fontWeight: 600 }}>{t('Donanım Güç Profili', 'Hardware Power Profile')}</span>
                    <div style={{ display: 'flex', gap: 6 }}>
                      {[
                        { id: 'performance', label: t('Performans', 'Performance') },
                        { id: 'balanced', label: t('Dengeli', 'Balanced') },
                        { id: 'power-saver', label: t('Güç Tasarrufu', 'Power Saver') },
                      ].map((p) => (
                        <button
                          key={p.id}
                          type="button"
                          className={`audit-filter-btn ${hwInfo?.power_profile === p.id ? 'is-active' : ''}`}
                          style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                          disabled={connectionMode !== 'live'}
                          onClick={() => {
                            void ipc.setPowerProfile(p.id).then((r) => {
                              onStatusNotice(r.summary);
                              void loadHardwareData();
                            });
                          }}
                        >
                          {p.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' }}>
                    <span style={{ fontSize: 12.5, fontWeight: 600 }}>{t('Klavye Düzeni', 'Keyboard Layout')}</span>
                    <div style={{ display: 'flex', gap: 6 }}>
                      {[
                        { id: 'tr', label: t('Türkçe (TR)', 'Turkish (TR)') },
                        { id: 'us', label: t('İngilizce (US)', 'English (US)') },
                        { id: 'de', label: t('Almanca (DE)', 'German (DE)') },
                        { id: 'gb', label: 'UK (GB)' },
                      ].map((k) => (
                        <button
                          key={k.id}
                          type="button"
                          className={`audit-filter-btn ${hwInfo?.keyboard_layout === k.id ? 'is-active' : ''}`}
                          style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                          disabled={connectionMode !== 'live'}
                          onClick={() => {
                            void ipc.setKeyboardLayout(k.id).then((r) => {
                              onStatusNotice(r.summary);
                              void loadHardwareData();
                            });
                          }}
                        >
                          {k.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div style={{ borderTop: '1px solid #e2e8f0', paddingTop: 8, display: 'flex', flexDirection: 'column', gap: 6 }}>
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                      <span style={{ fontSize: 12.5, fontWeight: 600 }}>{t('Ekran Kartları (GPU) & Ek Sürücüler', 'GPUs & Additional Drivers')}</span>
                      <button
                        type="button"
                        className="audit-filter-btn"
                        style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                        disabled={installingDrivers || connectionMode !== 'live'}
                        onClick={() => {
                          setInstallingDrivers(true);
                          onStatusNotice(t('ubuntu-drivers ile önerilen donanım/GPU sürücüleri kuruluyor...', 'Installing recommended hardware/GPU drivers via ubuntu-drivers...'));
                          void ipc
                            .installDrivers()
                            .then((r) => {
                              onStatusNotice(r.summary);
                              void loadHardwareData();
                            })
                            .finally(() => setInstallingDrivers(false));
                        }}
                      >
                        {installingDrivers ? t('Kuruluyor...', 'Installing...') : t('Önerilen Sürücüleri Kur', 'Install Recommended Drivers')}
                      </button>
                    </div>
                    {hwInfo && hwInfo.gpus.length > 0 ? (
                      hwInfo.gpus.map((g, i) => (
                        <div key={i} className="mono" style={{ fontSize: 11.5, color: '#334155' }}>
                          • {g}
                        </div>
                      ))
                    ) : (
                      <div style={{ fontSize: 11.5, color: '#64748b' }}>GPU bilgisi okunuyor veya sanal makine adaptörü.</div>
                    )}
                    {hwInfo && hwInfo.recommended_drivers.length > 0 && (
                      <div style={{ fontSize: 11, color: '#0369a1' }}>
                        Bulunan ek sürücüler: {hwInfo.recommended_drivers.join(' · ')}
                      </div>
                    )}
                  </div>
                </div>

                {/* 1. Live System & Local LLM Resource Monitor */}
                <div>
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 8 }}>
                    <span className="kicker-text">{t('CANLI SİSTEM & YEREL LLM MONİTÖRÜ', 'LIVE SYSTEM & LOCAL LLM MONITOR')}</span>
                    <button
                      type="button"
                      className="audit-filter-btn"
                      style={{ height: 28, padding: '0 10px', fontSize: 11.5 }}
                      disabled={unloadingLlm || connectionMode !== 'live'}
                      onClick={() => {
                        setUnloadingLlm(true);
                        void ipc
                          .unloadLocalLlms()
                          .then((r) => {
                            onStatusNotice(r.summary);
                            return ipc.getSystemMetrics().then(setMetrics);
                          })
                          .finally(() => setUnloadingLlm(false));
                      }}
                    >
                      {unloadingLlm
                        ? t('Boşaltılıyor...', 'Unloading...')
                        : t('Belleği Boşalt / Modeli Kapat', 'Free Memory / Unload Models')}
                    </button>
                  </div>

                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 10 }}>
                    <div className="card-item">
                      <div className="kicker-text" style={{ fontSize: 10 }}>CPU YÜK / ISI</div>
                      <div style={{ fontSize: 15, fontWeight: 700, marginTop: 4 }}>
                        {metrics ? `${metrics.cpu_load_1m.toFixed(2)} / ${metrics.cpu_cores}c` : '—'}
                      </div>
                      <div style={{ fontSize: 11, color: '#64748b' }}>
                        {metrics?.cpu_temp_c !== null && metrics?.cpu_temp_c !== undefined
                          ? `${metrics.cpu_temp_c}°C`
                          : 'Isı sensörü yok'}
                      </div>
                    </div>

                    <div className="card-item">
                      <div className="kicker-text" style={{ fontSize: 10 }}>RAM</div>
                      <div style={{ fontSize: 15, fontWeight: 700, marginTop: 4 }}>
                        {metrics && metrics.ram_total_mb > 0
                          ? `${(metrics.ram_used_mb / 1024).toFixed(1)} / ${(metrics.ram_total_mb / 1024).toFixed(1)} GB`
                          : '—'}
                      </div>
                      <div style={{ fontSize: 11, color: '#64748b' }}>
                        {metrics && metrics.ram_total_mb > 0
                          ? `%${Math.round((metrics.ram_used_mb / metrics.ram_total_mb) * 100)} kullanımda`
                          : ''}
                      </div>
                    </div>

                    <div className="card-item">
                      <div className="kicker-text" style={{ fontSize: 10 }}>DİSK (/)</div>
                      <div style={{ fontSize: 15, fontWeight: 700, marginTop: 4 }}>
                        {metrics && metrics.disk_total_gb > 0
                          ? `${metrics.disk_used_gb} / ${metrics.disk_total_gb} GB`
                          : '—'}
                      </div>
                    </div>

                    <div className="card-item">
                      <div className="kicker-text" style={{ fontSize: 10 }}>GPU / VRAM</div>
                      <div style={{ fontSize: 14, fontWeight: 700, marginTop: 4, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                        {metrics?.gpu_name
                          ? `${metrics.vram_used_mb}/${metrics.vram_total_mb} MB`
                          : 'Entegre / Yok'}
                      </div>
                      {metrics?.gpu_name && (
                        <div style={{ fontSize: 11, color: '#64748b', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {metrics.gpu_name}
                        </div>
                      )}
                    </div>
                  </div>

                  {metrics && metrics.loaded_models.length > 0 && (
                    <div style={{ marginTop: 8, display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                      {metrics.loaded_models.map((m) => (
                        <span key={m.name} className="pkg-method-chip">
                          Aktif LLM: {m.name} ({m.size_mb} MB RAM / {m.size_vram_mb} MB VRAM)
                        </span>
                      ))}
                    </div>
                  )}
                </div>

                {/* 2. Multi-Monitor (wlr-randr) & Night Light */}
                <div>
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 8 }}>
                    <span className="kicker-text">ÇOKLU MONİTÖR &amp; HİDPİ (WLR-RANDR)</span>
                    <button
                      type="button"
                      className={`audit-filter-btn ${nightLightActive ? 'is-active' : ''}`}
                      style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                      onClick={() => {
                        void ipc.setNightLight(!nightLightActive, 4000).then((r) => {
                          setNightLightActive(Boolean(r.night_light_active));
                          onStatusNotice(r.summary);
                        });
                      }}
                    >
                      Gece Işığı: {nightLightActive ? 'Açık' : 'Kapalı'}
                    </button>
                  </div>
                  {displays.length === 0 ? (
                    <div style={{ fontSize: 12, color: '#64748b' }}>
                      Aktif Wayland ekran çıkışı algılanmadı (wlr-randr yalnızca canlı Wayland oturumunda çalışır).
                    </div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                      {displays.map((out) => (
                        <div key={out.name} className="card-item" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
                          <div>
                            <div style={{ fontSize: 13, fontWeight: 700 }}>{out.name} {out.description ? `· ${out.description}` : ''}</div>
                            <div style={{ fontSize: 11.5, color: '#64748b' }}>
                              Mod: {out.current_mode || 'otomatik'} · Ölçek: {out.scale.toFixed(2)}x
                            </div>
                          </div>
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            {[1.0, 1.25, 1.5, 2.0].map((sc) => (
                              <button
                                key={sc}
                                type="button"
                                className={`audit-filter-btn ${Math.abs(out.scale - sc) < 0.05 ? 'is-active' : ''}`}
                                style={{ height: 26, padding: '0 8px', fontSize: 11 }}
                                onClick={() => {
                                  void ipc.applyDisplay(out.name, { scale: sc }).then((r) => {
                                    onStatusNotice(r.summary);
                                    void loadHardwareData();
                                  });
                                }}
                              >
                                {sc}x
                              </button>
                            ))}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* 3. AI Secrets Vault (0600) */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 6 }}>
                    AI SIR KASASI (0600 · AJAN ORTAM DEĞİŞKENLERİ)
                  </div>
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 8 }}>
                    {['OPENAI_API_KEY', 'ANTHROPIC_API_KEY', 'GEMINI_API_KEY', 'GITHUB_TOKEN'].map((preset) => (
                      <button
                        key={preset}
                        type="button"
                        className={`audit-filter-btn ${vaultKey === preset ? 'is-active' : ''}`}
                        style={{ height: 24, padding: '0 8px', fontSize: 10.5 }}
                        onClick={() => setVaultKey(preset)}
                      >
                        {preset}
                      </button>
                    ))}
                  </div>
                  <form
                    style={{ display: 'flex', gap: 8, marginBottom: 8 }}
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!vaultKey.trim() || !vaultVal.trim()) return;
                      void ipc.setVaultSecret(vaultKey.trim(), vaultVal.trim()).then((r) => {
                        onStatusNotice(r.summary);
                        setVaultVal('');
                        void loadHardwareData();
                      });
                    }}
                  >
                    <input
                      type="text"
                      className="settings-input mono"
                      style={{ width: 175 }}
                      value={vaultKey}
                      onChange={(e) => setVaultKey(e.target.value.toUpperCase())}
                      placeholder="ANAHTAR_ADI"
                    />
                    <input
                      type="password"
                      className="settings-input mono"
                      value={vaultVal}
                      onChange={(e) => setVaultVal(e.target.value)}
                      placeholder="sk-..."
                    />
                    <button type="submit" className="btn-dark-pill" style={{ height: 36, padding: '0 14px', fontSize: 12, flexShrink: 0 }}>
                      Kasaya Ekle
                    </button>
                  </form>
                  {vaultEntries.length === 0 ? (
                    <div style={{ fontSize: 12, color: '#64748b' }}>
                      Henüz kasada kayıtlı API anahtarı yok. Kaydedilen anahtarlar <code>~/.config/aios/agent-env.sh</code> (0600) üzerinden tüm kurulu kodlama ajanlarına aktarılır ve LLM/memoryd erişimine kapalıdır.
                    </div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                      {vaultEntries.map((entry) => (
                        <div key={entry.key} className="card-item" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                          <div className="mono" style={{ fontSize: 12 }}>
                            <strong>{entry.key}</strong> = <span style={{ color: '#64748b' }}>{entry.masked}</span>
                          </div>
                          <button
                            type="button"
                            className="audit-filter-btn"
                            style={{ height: 26, padding: '0 10px', fontSize: 11 }}
                            onClick={() => void ipc.deleteVaultSecret(entry.key).then(() => void loadHardwareData())}
                          >
                            Sil
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* 4. Bare-Metal Disk Installer GUI (Tier 2 Signed) */}
                <div>
                  <div className="kicker-text" style={{ marginBottom: 8 }}>
                    DİSKE KALICI KURULUM (NVME / SATA · TIER 2 İMZALI)
                  </div>
                  {disks.length === 0 ? (
                    <div style={{ fontSize: 12, color: '#64748b' }}>Fiziksel disk bulunamadı (lsblk).</div>
                  ) : (
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                        {disks.map((d) => (
                          <label
                            key={d.path}
                            className="card-item"
                            style={{
                              display: 'flex',
                              alignItems: 'center',
                              justifyContent: 'space-between',
                              opacity: d.is_running_os_disk ? 0.65 : 1,
                              cursor: d.is_running_os_disk ? 'not-allowed' : 'pointer',
                            }}
                          >
                            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5 }}>
                              <input
                                type="radio"
                                name="install-disk"
                                value={d.path}
                                disabled={d.is_running_os_disk}
                                checked={selectedDisk === d.path}
                                onChange={() => setSelectedDisk(d.path)}
                              />
                              <strong className="mono">{d.path}</strong>
                              <span>{d.model}</span>
                            </span>
                            <span style={{ fontSize: 11.5, color: '#475569' }}>
                              {d.size_gb} GB {d.transport ? `· ${d.transport.toUpperCase()}` : ''}
                              {d.is_running_os_disk ? ' (Çalışan OS Diski)' : ''}
                            </span>
                          </label>
                        ))}
                      </div>

                      <div style={{ display: 'flex', gap: 16, fontSize: 12.5, color: '#334155' }}>
                        <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}>
                          <input type="checkbox" checked={diskEncrypt} onChange={(e) => setDiskEncrypt(e.target.checked)} />
                          <span>LUKS2 Disk Şifreleme</span>
                        </label>
                        <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}>
                          <input
                            type="checkbox"
                            checked={diskTpm2}
                            onChange={(e) => {
                              setDiskTpm2(e.target.checked);
                              if (e.target.checked) setDiskEncrypt(true);
                            }}
                          />
                          <span>TPM2 Otomatik Kilit Açma</span>
                        </label>
                      </div>

                      <div style={{ display: 'flex', gap: 8 }}>
                        <button
                          type="button"
                          className="btn-white-pill"
                          style={{ height: 36, padding: '0 14px', fontSize: 12.5, border: '1px solid #cbd5e1' }}
                          disabled={!selectedDisk || diskBusy || connectionMode !== 'live'}
                          onClick={() => void handleDiskInstall(true)}
                        >
                          Planı Kontrol Et (Dry-Run)
                        </button>
                        <button
                          type="button"
                          className="btn-amber-cta"
                          style={{ height: 36, padding: '0 16px', fontSize: 12.5 }}
                          disabled={!selectedDisk || diskBusy || connectionMode !== 'live'}
                          onClick={() => void handleDiskInstall(false)}
                        >
                          {diskBusy ? 'İşleniyor...' : 'Aether OS’u Diske Kur (Tier 2)'}
                        </button>
                      </div>

                      {diskOutput && (
                        <pre
                          className="mono"
                          style={{
                            fontSize: 11,
                            background: '#f8fafc',
                            border: '1px solid #e2e8f0',
                            borderRadius: 10,
                            padding: 10,
                            maxHeight: 160,
                            overflowY: 'auto',
                            whiteSpace: 'pre-wrap',
                            margin: 0,
                          }}
                        >
                          {diskOutput}
                        </pre>
                      )}
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>
        </div>
      </section>
    </div>
  );
};
