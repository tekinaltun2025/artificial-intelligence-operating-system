import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  DEFAULT_MCP_TOOLS,
  DEFAULT_PACKAGE_CATALOG,
  type AiosIpcClient,
  type ConnectionMode,
} from '../ipc/client';
import type {
  AgentConfig,
  CatalogInstallItemResult,
  CatalogInstallResult,
  CatalogPackage,
  McpToolDef,
  SystemTelemetry,
  VoiceModelStatus,
} from '../types/protocol';

interface OnboardingModalProps {
  open: boolean;
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  telemetry: SystemTelemetry | null;
  isPowerSave: boolean;
  onClose: () => void;
  onConfigSaved: (cfg: AgentConfig) => void;
}

type ModalTab = 'settings' | 'packages';

const DEFAULT_LOCAL_LLM_URL = 'http://127.0.0.1:8080/v1/chat/completions';

const CATALOG_CATEGORY_ORDER: string[] = [
  'AI Kodlama Ajanları',
  'Yerel LLM & Fine-Tuning',
  'Geliştirme & Otomasyon',
  'Sistem & Uzak Erişim',
];

interface SaveFeedback {
  kind: 'success' | 'error';
  message: string;
}

function getDefaultSelectedIds(packages: CatalogPackage[]): Set<string> {
  return new Set(packages.filter((pkg) => pkg.default_selected).map((pkg) => pkg.id));
}

function getInstallStatusMeta(status: string): { label: string; toneClass: string } {
  switch (status) {
    case 'installed':
      return { label: 'KURULDU', toneClass: 'is-installed' };
    case 'simulated':
      return { label: 'DRY-RUN', toneClass: 'is-simulated' };
    case 'skipped':
      return { label: 'ATLANDI', toneClass: 'is-skipped' };
    case 'failed':
      return { label: 'HATA', toneClass: 'is-failed' };
    default:
      return { label: status.toUpperCase(), toneClass: 'is-simulated' };
  }
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  open,
  ipc,
  connectionMode,
  telemetry,
  isPowerSave,
  onClose,
  onConfigSaved,
}) => {
  const [activeTab, setActiveTab] = useState<ModalTab>('settings');

  // Settings tab state
  const [airGappedMode, setAirGappedMode] = useState(true);
  const [localLlmUrl, setLocalLlmUrl] = useState(DEFAULT_LOCAL_LLM_URL);
  const [cloudLlmUrl, setCloudLlmUrl] = useState('');
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);

  const [liveTelemetry, setLiveTelemetry] = useState<SystemTelemetry | null>(telemetry);
  const [voiceModels, setVoiceModels] = useState<VoiceModelStatus | null>(null);
  const [memoryReady, setMemoryReady] = useState<boolean>(true);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<SaveFeedback | null>(null);

  // First-boot package picker state
  const [catalog, setCatalog] = useState<CatalogPackage[]>(() =>
    DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg })),
  );
  const [selectedPackageIds, setSelectedPackageIds] = useState<Set<string>>(() =>
    getDefaultSelectedIds(DEFAULT_PACKAGE_CATALOG),
  );
  const selectionTouchedRef = useRef(false);
  const [dryRun, setDryRun] = useState(false);
  const [installingCatalog, setInstallingCatalog] = useState(false);
  const [installResult, setInstallResult] = useState<CatalogInstallResult | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);

  const refreshDiagnostics = useCallback(async () => {
    setLoading(true);
    const [cfgRes, telRes, modelsRes, memRes, catalogRes] = await Promise.allSettled([
      ipc.getConfig(),
      ipc.getTelemetry(),
      ipc.getVoiceModels(),
      ipc.searchMemory('aios', 1),
      ipc.getCatalog(),
    ]);

    if (cfgRes.status === 'fulfilled' && cfgRes.value) {
      setAirGappedMode(Boolean(cfgRes.value.air_gapped_mode));
      setLocalLlmUrl(cfgRes.value.local_llm_url || DEFAULT_LOCAL_LLM_URL);
      setCloudLlmUrl(cfgRes.value.cloud_llm_url ?? '');
      setWakeWordEnabled(Boolean(cfgRes.value.wake_word_enabled));
    }

    if (telRes.status === 'fulfilled' && telRes.value) {
      setLiveTelemetry(telRes.value);
    }

    if (modelsRes.status === 'fulfilled' && modelsRes.value) {
      setVoiceModels(modelsRes.value);
      if (typeof modelsRes.value.memory_ready === 'boolean') {
        setMemoryReady(modelsRes.value.memory_ready);
      } else {
        setMemoryReady(memRes.status === 'fulfilled');
      }
    } else {
      setMemoryReady(memRes.status === 'fulfilled');
    }

    if (
      catalogRes.status === 'fulfilled' &&
      Array.isArray(catalogRes.value) &&
      catalogRes.value.length > 0
    ) {
      setCatalog(catalogRes.value);
      if (!selectionTouchedRef.current) {
        setSelectedPackageIds(getDefaultSelectedIds(catalogRes.value));
      }
    }

    setLoading(false);
  }, [ipc]);

  useEffect(() => {
    if (!open) return;
    setFeedback(null);
    setInstallError(null);
    void refreshDiagnostics();
  }, [open, refreshDiagnostics]);

  useEffect(() => {
    if (telemetry) {
      setLiveTelemetry(telemetry);
    }
  }, [telemetry]);

  const groupedCatalog = useMemo(() => {
    const byCategory = new Map<string, CatalogPackage[]>();
    for (const cat of CATALOG_CATEGORY_ORDER) {
      byCategory.set(cat, []);
    }
    for (const pkg of catalog) {
      const existing = byCategory.get(pkg.category);
      if (existing) {
        existing.push(pkg);
      } else {
        byCategory.set(pkg.category, [pkg]);
      }
    }
    return Array.from(byCategory.entries()).filter(([, items]) => items.length > 0);
  }, [catalog]);

  const installResultById = useMemo(() => {
    const map = new Map<string, CatalogInstallItemResult>();
    if (!installResult) return map;

    if (Array.isArray(installResult.results)) {
      for (const item of installResult.results) {
        map.set(item.id, item);
      }
    }
    for (const id of installResult.installed ?? []) {
      if (!map.has(id)) {
        map.set(id, {
          id,
          status: installResult.dry_run ? 'simulated' : 'installed',
          message: installResult.dry_run ? 'Dry-run doğrulandı' : 'Kurulum tamamlandı',
        });
      }
    }
    for (const id of installResult.failed ?? []) {
      if (!map.has(id)) {
        map.set(id, {
          id,
          status: 'failed',
          message: 'Kurulum başarısız oldu',
        });
      }
    }
    return map;
  }, [installResult]);

  if (!open) {
    return null;
  }

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedLocal = localLlmUrl.trim() || DEFAULT_LOCAL_LLM_URL;
    const trimmedCloud = cloudLlmUrl.trim();

    if (!airGappedMode && trimmedCloud.length > 0) {
      try {
        new URL(trimmedCloud);
      } catch {
        setFeedback({
          kind: 'error',
          message: 'Geçerli bir Tier 2 bulut URL adresi girin (örn. https://...).',
        });
        return;
      }
    }

    try {
      new URL(trimmedLocal);
    } catch {
      setFeedback({
        kind: 'error',
        message: 'Geçerli bir Tier 1 yerel llama.cpp URL adresi girin.',
      });
      return;
    }

    setSaving(true);
    setFeedback(null);

    const payload: AgentConfig = {
      air_gapped_mode: airGappedMode,
      local_llm_url: trimmedLocal,
      cloud_llm_url: airGappedMode ? '' : trimmedCloud,
      wake_word_enabled: wakeWordEnabled,
    };

    try {
      const saved = await ipc.setConfig(payload);
      onConfigSaved(saved);
      setFeedback({
        kind: 'success',
        message: saved.air_gapped_mode
          ? 'Yapılandırma kaydedildi • Air-Gapped (Yalnızca Yerel) mod etkin.'
          : 'Yapılandırma kaydedildi • Hybrid (Yerel + Bulut) yönlendirme etkin.',
      });
    } catch (err) {
      setFeedback({
        kind: 'error',
        message: err instanceof Error ? err.message : 'Ayarlar kaydedilemedi.',
      });
    } finally {
      setSaving(false);
    }
  };

  const togglePackage = (id: string) => {
    selectionTouchedRef.current = true;
    setSelectedPackageIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const selectAllPackages = () => {
    selectionTouchedRef.current = true;
    setSelectedPackageIds(new Set(catalog.map((pkg) => pkg.id)));
  };

  const selectRecommendedPackages = () => {
    selectionTouchedRef.current = true;
    setSelectedPackageIds(getDefaultSelectedIds(catalog));
  };

  const clearSelectedPackages = () => {
    selectionTouchedRef.current = true;
    setSelectedPackageIds(new Set());
  };

  const handleInstallSelected = async () => {
    const orderedIds = catalog
      .filter((pkg) => selectedPackageIds.has(pkg.id))
      .map((pkg) => pkg.id);

    if (orderedIds.length === 0) {
      setInstallError('Kurulum başlatmak için en az bir paket seçin.');
      return;
    }

    setInstallingCatalog(true);
    setInstallError(null);
    setInstallResult(null);

    try {
      const res = await ipc.installCatalog(orderedIds, dryRun);
      setInstallResult(res);
      if (!res.ok && res.failed.length > 0 && res.installed.length === 0) {
        setInstallError(res.summary ?? 'Seçili paketlerin kurulumu tamamlanamadı.');
      }
    } catch (err) {
      setInstallError(err instanceof Error ? err.message : 'Paket kurulumu başarısız oldu.');
    } finally {
      setInstallingCatalog(false);
    }
  };

  const llmReady = liveTelemetry?.llm_ready ?? false;
  const whisperReady = voiceModels?.whisper_ready ?? liveTelemetry?.voice_models_ready ?? false;
  const piperReady = voiceModels?.piper_ready ?? liveTelemetry?.voice_models_ready ?? false;
  const hasLiveMcpTools =
    Array.isArray(liveTelemetry?.mcp_tools) && liveTelemetry.mcp_tools.length > 0;
  const mcpTools: McpToolDef[] = hasLiveMcpTools
    ? liveTelemetry!.mcp_tools!
    : DEFAULT_MCP_TOOLS;

  const readinessItems = [
    {
      id: 'llama',
      label: 'llama-server',
      detail: 'Tier 1 Yerel LLM',
      ready: llmReady,
    },
    {
      id: 'whisper',
      label: 'Whisper STT',
      detail: voiceModels?.whisper_model ?? 'Ses -> Metin',
      ready: whisperReady,
    },
    {
      id: 'piper',
      label: 'Piper TTS',
      detail: voiceModels?.piper_voice ?? 'Metin -> Ses',
      ready: piperReady,
    },
    {
      id: 'memory',
      label: 'SQLite FTS5 + RRF',
      detail: 'Semantik Bellek',
      ready: memoryReady,
    },
  ];

  const selectedCount = selectedPackageIds.size;

  return (
    <div
      className="modal-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-modal-title"
    >
      <div className="onboarding-modal" onClick={(e) => e.stopPropagation()}>
        <div className="onboarding-header">
          <div>
            <div className="onboarding-eyebrow">
              <span>Aether AI OS • Kurulum &amp; Sistem Ayarları</span>
              <span className="onboarding-conn-tag">
                {connectionMode === 'live' ? 'LIVE RPC' : 'DEMO MODU'}
              </span>
            </div>
            <h2 id="onboarding-modal-title">
              {activeTab === 'settings'
                ? 'AI Yönlendirme & Gizlilik Profili'
                : 'İlk Kurulum Paket Seçici'}
            </h2>
            <p className="onboarding-subtitle">
              {activeTab === 'settings'
                ? 'Yerel llama.cpp çıkarımını, opsiyonel Tier 2 bulut ucunu ve ses uyandırma davranışını yapılandırın.'
                : 'İlk açılışta kurulacak AI kodlama ajanlarını, yerel LLM motorlarını ve sistem araçlarını seçin.'}
            </p>
          </div>
          <button
            type="button"
            className="onboarding-close-btn"
            onClick={onClose}
            aria-label="Ayarları kapat"
          >
            ✕
          </button>
        </div>

        {/* Liquid Glass Tab Switcher */}
        <div className="onboarding-tabs" role="tablist" aria-label="Kurulum Bölümleri">
          <button
            type="button"
            role="tab"
            id="onboarding-tab-settings"
            aria-selected={activeTab === 'settings'}
            aria-controls="onboarding-panel-settings"
            className={`onboarding-tab-btn ${activeTab === 'settings' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('settings')}
          >
            <span>AI &amp; Sistem Ayarları</span>
          </button>
          <button
            type="button"
            role="tab"
            id="onboarding-tab-packages"
            aria-selected={activeTab === 'packages'}
            aria-controls="onboarding-panel-packages"
            className={`onboarding-tab-btn ${activeTab === 'packages' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('packages')}
          >
            <span>İlk Kurulum Paketleri ({catalog.length})</span>
            <span className="onboarding-tab-pill">{selectedCount}</span>
          </button>
        </div>

        {activeTab === 'settings' ? (
          <form
            id="onboarding-panel-settings"
            role="tabpanel"
            aria-labelledby="onboarding-tab-settings"
            className="onboarding-form"
            onSubmit={(e) => void handleSave(e)}
          >
            {/* Inference Mode Toggle */}
            <div className="onboarding-section">
              <div className="onboarding-section-head">
                <span className="onboarding-label">Çıkarım Modu (Inference Routing)</span>
                <span className="onboarding-badge-hint">
                  {airGappedMode ? 'Dış ağ çıkışı kapalı' : 'Tier 1 -> Tier 2 fallback'}
                </span>
              </div>
              <div className="mode-toggle-group" role="radiogroup" aria-label="Çıkarım Modu">
                <button
                  type="button"
                  role="radio"
                  aria-checked={airGappedMode}
                  className={`mode-toggle-btn ${airGappedMode ? 'is-selected' : ''}`}
                  onClick={() => setAirGappedMode(true)}
                >
                  <span className="mode-toggle-title">Air-Gapped (Local-Only)</span>
                  <span className="mode-toggle-desc">
                    Tüm ajan ve bellek işlemleri yalnızca cihaz içi llama.cpp üzerinde çalışır.
                  </span>
                </button>
                <button
                  type="button"
                  role="radio"
                  aria-checked={!airGappedMode}
                  className={`mode-toggle-btn ${!airGappedMode ? 'is-selected' : ''}`}
                  onClick={() => setAirGappedMode(false)}
                >
                  <span className="mode-toggle-title">Hybrid (Local + Cloud)</span>
                  <span className="mode-toggle-desc">
                    Önce Tier 1 yerel model denenir; karmaşık görevlerde Tier 2 bulut ucu kullanılabilir.
                  </span>
                </button>
              </div>
            </div>

            {/* LLM Endpoints */}
            <div className="onboarding-section onboarding-fields-grid">
              <label className="onboarding-field">
                <span className="onboarding-label">Tier 1 Yerel llama.cpp URL</span>
                <input
                  type="url"
                  className="onboarding-input"
                  value={localLlmUrl}
                  onChange={(e) => setLocalLlmUrl(e.target.value)}
                  placeholder={DEFAULT_LOCAL_LLM_URL}
                  required
                />
              </label>

              <label className={`onboarding-field ${airGappedMode ? 'is-disabled' : ''}`}>
                <span className="onboarding-label">
                  Tier 2 Bulut Uç Noktası (Opsiyonel)
                </span>
                <input
                  type="url"
                  className="onboarding-input"
                  value={cloudLlmUrl}
                  onChange={(e) => setCloudLlmUrl(e.target.value)}
                  disabled={airGappedMode}
                  placeholder={
                    airGappedMode
                      ? 'Air-Gapped modda devre dışı'
                      : 'https://api.openai.com/v1/chat/completions'
                  }
                />
              </label>
            </div>

            {/* Wake-Word & Power */}
            <div className="onboarding-section onboarding-switch-row">
              <div className="onboarding-switch-copy">
                <span className="onboarding-label">Ambient Wake-Word Dinleme</span>
                <span className="onboarding-switch-sub">
                  {isPowerSave
                    ? 'Pil %20 altında olduğu için otomatik güç tasarrufu uyandırmayı geçici olarak duraklatır.'
                    : 'Eller serbest uyandırma kelimesi algılamasını etkinleştirir (Right Alt PTT her zaman aktif).'}
                </span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={wakeWordEnabled}
                className={`glass-switch ${wakeWordEnabled ? 'is-on' : ''}`}
                onClick={() => setWakeWordEnabled((prev) => !prev)}
              >
                <span className="glass-switch-thumb" />
                <span className="glass-switch-label">{wakeWordEnabled ? 'Açık' : 'Kapalı'}</span>
              </button>
            </div>

            {/* Live Readiness Pills */}
            <div className="onboarding-section">
              <div className="onboarding-section-head">
                <span className="onboarding-label">Canlı Alt Sistem Hazırlık Durumu</span>
                <button
                  type="button"
                  className="onboarding-refresh-btn"
                  onClick={() => void refreshDiagnostics()}
                  disabled={loading}
                >
                  {loading ? 'Denetleniyor...' : 'Yenile'}
                </button>
              </div>
              <div className="readiness-grid">
                {readinessItems.map((item) => (
                  <div
                    key={item.id}
                    className={`readiness-pill ${item.ready ? 'is-ready' : 'is-offline'}`}
                  >
                    <span className="readiness-dot" />
                    <div className="readiness-copy">
                      <span className="readiness-name">{item.label}</span>
                      <span className="readiness-detail">{item.detail}</span>
                    </div>
                    <span className="readiness-state">{item.ready ? 'HAZIR' : 'BEKLEMEDE'}</span>
                  </div>
                ))}
              </div>
            </div>

            {/* MCP Tools Readiness */}
            <div className="onboarding-section">
              <div className="onboarding-section-head">
                <span className="onboarding-label">MCP Araçları</span>
                <span className="onboarding-badge-hint">
                  {mcpTools.length} araç • {hasLiveMcpTools ? 'Canlı Telemetri' : 'Demo Varsayılan'}
                </span>
              </div>
              <div className="readiness-grid">
                {mcpTools.map((tool) => (
                  <div key={tool.name} className="readiness-pill is-ready">
                    <span className="readiness-dot" />
                    <div className="readiness-copy">
                      <span className="readiness-name">{tool.name}</span>
                      <span className="readiness-detail" title={tool.description}>
                        {tool.description}
                      </span>
                    </div>
                    <span className="readiness-state mcp-tier-tag">T{tool.risk_tier} • HAZIR</span>
                  </div>
                ))}
              </div>
            </div>

            {feedback && (
              <div
                className={`onboarding-feedback ${feedback.kind === 'success' ? 'is-success' : 'is-error'}`}
                role="status"
              >
                {feedback.message}
              </div>
            )}

            <div className="onboarding-footer">
              <span className="onboarding-shortcut-hint">
                Kısayol: <kbd>Ctrl+K</kbd> &rarr; <code>/settings</code> • <kbd>Esc</kbd> kapat
              </span>
              <div className="onboarding-actions">
                <button type="button" className="approval-deny-btn" onClick={onClose}>
                  Kapat
                </button>
                <button type="submit" className="onboarding-save-btn" disabled={saving}>
                  {saving ? 'Kaydediliyor...' : 'Yapılandırmayı Kaydet'}
                </button>
              </div>
            </div>
          </form>
        ) : (
          <div
            id="onboarding-panel-packages"
            role="tabpanel"
            aria-labelledby="onboarding-tab-packages"
            className="onboarding-form"
          >
            {/* Quick selection toolbar */}
            <div className="catalog-toolbar">
              <div className="catalog-quick-actions">
                <button
                  type="button"
                  className="catalog-quick-btn"
                  onClick={selectAllPackages}
                  disabled={installingCatalog}
                >
                  Tümünü Seç
                </button>
                <button
                  type="button"
                  className="catalog-quick-btn"
                  onClick={selectRecommendedPackages}
                  disabled={installingCatalog}
                >
                  Önerilenler
                </button>
                <button
                  type="button"
                  className="catalog-quick-btn"
                  onClick={clearSelectedPackages}
                  disabled={installingCatalog}
                >
                  Temizle
                </button>
              </div>

              <div className="catalog-toolbar-meta">
                <label className="catalog-dryrun-toggle">
                  <input
                    type="checkbox"
                    checked={dryRun}
                    onChange={(e) => setDryRun(e.target.checked)}
                    disabled={installingCatalog}
                  />
                  <span>Dry-Run</span>
                </label>
                <span className="onboarding-badge-hint">
                  {selectedCount} / {catalog.length} seçili
                </span>
              </div>
            </div>

            {/* Grouped package categories */}
            {groupedCatalog.map(([category, packages]) => {
              const catSelectedCount = packages.filter((pkg) =>
                selectedPackageIds.has(pkg.id),
              ).length;
              return (
                <div key={category} className="onboarding-section">
                  <div className="onboarding-section-head">
                    <span className="onboarding-label">{category}</span>
                    <span className="onboarding-badge-hint">
                      {catSelectedCount} / {packages.length} seçili
                    </span>
                  </div>
                  <div className="catalog-grid">
                    {packages.map((pkg) => {
                      const isSelected = selectedPackageIds.has(pkg.id);
                      const pkgResult = installResultById.get(pkg.id);
                      const statusMeta = pkgResult
                        ? getInstallStatusMeta(pkgResult.status)
                        : null;

                      return (
                        <label
                          key={pkg.id}
                          className={`catalog-pkg-card ${isSelected ? 'is-selected' : ''} ${statusMeta ? statusMeta.toneClass : ''}`}
                        >
                          <div className="catalog-pkg-top">
                            <div className="catalog-pkg-check-row">
                              <input
                                type="checkbox"
                                className="catalog-pkg-checkbox"
                                checked={isSelected}
                                onChange={() => togglePackage(pkg.id)}
                                disabled={installingCatalog}
                              />
                              <span className="catalog-pkg-name">{pkg.name}</span>
                            </div>
                            <div className="catalog-pkg-badges">
                              {pkg.default_selected && (
                                <span className="catalog-rec-tag">Önerilen</span>
                              )}
                              <span className="catalog-method-tag">{pkg.method}</span>
                            </div>
                          </div>

                          <p className="catalog-pkg-desc">{pkg.description}</p>

                          <div className="catalog-pkg-source" title={pkg.source}>
                            {pkg.source}
                          </div>

                          {pkgResult && statusMeta && (
                            <div className={`catalog-pkg-feedback ${statusMeta.toneClass}`}>
                              <span className="catalog-pkg-status">{statusMeta.label}</span>
                              {pkgResult.message && (
                                <span className="catalog-pkg-msg" title={pkgResult.message}>
                                  {pkgResult.message}
                                </span>
                              )}
                            </div>
                          )}
                        </label>
                      );
                    })}
                  </div>
                </div>
              );
            })}

            {installError && (
              <div className="onboarding-feedback is-error" role="status">
                {installError}
              </div>
            )}

            {installResult && !installError && (
              <div
                className={`onboarding-feedback ${installResult.ok ? 'is-success' : 'is-error'}`}
                role="status"
              >
                {installResult.summary ??
                  `${installResult.installed.length} paket işlendi${
                    installResult.failed.length > 0 ? `, ${installResult.failed.length} hata` : ''
                  }.`}
              </div>
            )}

            <div className="onboarding-footer">
              <span className="onboarding-shortcut-hint">
                Kısayol: <kbd>Ctrl+K</kbd> &rarr; <code>/settings</code> • <kbd>Esc</kbd> kapat
              </span>
              <div className="onboarding-actions">
                <button type="button" className="approval-deny-btn" onClick={onClose}>
                  Kapat
                </button>
                <button
                  type="button"
                  className="onboarding-save-btn"
                  onClick={() => void handleInstallSelected()}
                  disabled={installingCatalog || selectedCount === 0}
                >
                  {installingCatalog
                    ? 'Kuruluyor...'
                    : `Seçilenleri Kur (${selectedCount})`}
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
