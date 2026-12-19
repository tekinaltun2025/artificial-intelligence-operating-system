import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import {
  DEFAULT_PACKAGE_CATALOG,
  type AiosIpcClient,
  type ConnectionMode,
} from '../ipc/client';
import type {
  AgentConfig,
  CatalogInstallItemResult,
  CatalogInstallResult,
  CatalogPackage,
  SystemTelemetry,
} from '../types/protocol';
import {
  IconCheck,
  IconCpu,
  IconDownload,
  IconGrid,
  IconNetwork,
  IconPrismLogo,
  IconShieldAlert,
  IconSliders,
  IconTerminal,
} from './Icons';

interface OnboardingModalProps {
  open: boolean;
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  telemetry: SystemTelemetry | null;
  isPowerSave: boolean;
  onClose: () => void;
  onConfigSaved: (cfg: AgentConfig) => void;
}

interface PackageVisual {
  code: string;
  bg: string;
}

const PKG_VISUALS: Record<string, PackageVisual> = {
  'claude-code': { code: 'CC', bg: '#b44118' },
  antigravity: { code: 'AG', bg: '#2563eb' },
  opencode: { code: 'OC', bg: '#047857' },
  codex: { code: 'CX', bg: '#334155' },
  goose: { code: 'GS', bg: '#0f766e' },
  'agent-tars': { code: 'AT', bg: '#6d28d9' },
  'browser-use': { code: 'BU', bg: '#0284c7' },
  'open-interpreter': { code: 'OI', bg: '#1e293b' },
  screenpipe: { code: 'SP', bg: '#4f46e5' },
  hermes: { code: 'HE', bg: '#7c3aed' },
  openclaw: { code: 'CL', bg: '#b91c1c' },
  herdr: { code: 'HR', bg: '#0f766e' },
  'claude-core-free': { code: 'CR', bg: '#0284c7' },
  zed: { code: 'ZD', bg: '#1d4ed8' },
  'zen-browser': { code: 'ZN', bg: '#ea580c' },
  ghostty: { code: 'GH', bg: '#312e81' },
  yazi: { code: 'YZ', bg: '#d97706' },
  ollama: { code: 'OL', bg: '#4338ca' },
  jan: { code: 'JN', bg: '#0891b2' },
  'anything-llm': { code: 'AL', bg: '#059669' },
  'lm-studio': { code: 'LM', bg: '#1d4ed8' },
  openwebui: { code: 'OW', bg: '#0891b2' },
  exo: { code: 'EX', bg: '#4f46e5' },
  unsloth: { code: 'US', bg: '#059669' },
  openwakeword: { code: 'WW', bg: '#be185d' },
  'kokoro-tts': { code: 'KK', bg: '#9333ea' },
  bionci: { code: 'BI', bg: '#7c3aed' },
  'tekno-router': { code: 'LR', bg: '#0369a1' },
  n8n: { code: 'N8', bg: '#e11d48' },
  vscode: { code: 'VS', bg: '#007acc' },
  chrome: { code: 'GC', bg: '#1a73e8' },
  magnitude: { code: 'MG', bg: '#9333ea' },
  hex: { code: 'HX', bg: '#475569' },
  kickside: { code: 'KS', bg: '#d97706' },
  remmina: { code: 'RM', bg: '#0d9488' },
  gparted: { code: 'GP', bg: '#dc2626' },
  tailscale: { code: 'TS', bg: '#1e293b' },
};

function normalizeCategory(raw: string): string {
  switch (raw) {
    case 'ai-agents':
    case 'AI Kodlama Ajanları':
    case 'AI Ajanları & Bilgisayar Kullanımı':
      return 'ai-agents';
    case 'modern-apps':
    case 'Modern Wayland Uygulamaları':
      return 'modern-apps';
    case 'local-llm':
    case 'Yerel LLM & Fine-Tuning':
    case 'Yerel LLM, Ses & Kümeleme':
      return 'local-llm';
    case 'dev-tools':
    case 'Geliştirme & Otomasyon':
      return 'dev-tools';
    case 'system-net':
    case 'Sistem & Uzak Erişim':
      return 'system-net';
    default:
      return raw;
  }
}

const SIDEBAR_CATS = [
  { id: 'ALL', tr: 'Tüm Paketler', en: 'All Packages', icon: IconGrid },
  { id: 'ai-agents', tr: 'AI Ajanları & Otomasyon', en: 'AI Agents & Automation', icon: IconTerminal },
  { id: 'modern-apps', tr: 'Modern Wayland Uygulamaları', en: 'Modern Wayland Apps', icon: IconPrismLogo },
  { id: 'local-llm', tr: 'Yerel LLM, Ses & Kümeleme', en: 'Local LLM, Voice & Clusters', icon: IconCpu },
  { id: 'dev-tools', tr: 'Geliştirme & İş Akışı', en: 'Development & Workflows', icon: IconNetwork },
  { id: 'system-net', tr: 'Sistem & Uzak Erişim', en: 'System & Remote Access', icon: IconSliders },
];

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  open,
  ipc,
  connectionMode,
  onClose,
}) => {
  const { t, locale } = useI18n();
  const [catalog, setCatalog] = useState<CatalogPackage[]>(() =>
    DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg })),
  );
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => {
    const defaults = DEFAULT_PACKAGE_CATALOG.filter((p) => p.default_selected).map((p) => p.id);
    return new Set(defaults);
  });
  const [activeCategory, setActiveCategory] = useState<string>('ALL');
  const [dryRun, setDryRun] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [installResult, setInstallResult] = useState<CatalogInstallResult | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);
  const touchedRef = useRef(false);

  const loadCatalog = useCallback(async () => {
    try {
      const remote = await ipc.getCatalog();
      if (Array.isArray(remote) && remote.length > 0) {
        setCatalog(remote);
        if (!touchedRef.current) {
          const defaults = remote.filter((p) => p.default_selected).map((p) => p.id);
          setSelectedIds(new Set(defaults));
        }
      }
    } catch {
      // Keep bundled catalog list so user can still inspect packages
    }
  }, [ipc]);

  useEffect(() => {
    if (!open) return;
    void loadCatalog();
  }, [open, loadCatalog]);

  const visiblePackages = useMemo(() => {
    if (activeCategory === 'ALL') return catalog;
    return catalog.filter((pkg) => normalizeCategory(pkg.category) === activeCategory);
  }, [activeCategory, catalog]);

  const resultByPkgId = useMemo(() => {
    const map = new Map<string, CatalogInstallItemResult>();
    if (installResult?.results) {
      for (const item of installResult.results) {
        map.set(item.id, item);
      }
    }
    return map;
  }, [installResult]);

  if (!open) return null;

  const togglePkg = (id: string) => {
    if (installing) return;
    touchedRef.current = true;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectRecommended = () => {
    if (installing) return;
    touchedRef.current = true;
    setSelectedIds(new Set(catalog.filter((p) => p.default_selected).map((p) => p.id)));
  };

  const selectVisibleAll = () => {
    if (installing) return;
    touchedRef.current = true;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const pkg of visiblePackages) next.add(pkg.id);
      return next;
    });
  };

  const clearSelection = () => {
    if (installing) return;
    touchedRef.current = true;
    setSelectedIds(new Set());
  };

  const handleInstall = async () => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0 || installing) return;
    setInstalling(true);
    setInstallError(null);
    setInstallResult(null);
    try {
      const res = await ipc.installCatalog(ids, dryRun);
      setInstallResult(res);
      if (!res.ok) {
        setInstallError(
          res.summary ?? `${res.failed.length} paket kurulumunda hata oluştu.`,
        );
      }
    } catch (err) {
      setInstallError(
        err instanceof Error ? err.message : 'Paket kurulumu sırasında beklenmeyen hata oluştu.',
      );
    } finally {
      setInstalling(false);
    }
  };

  const selectedCount = selectedIds.size;
  const activeCatEntry = SIDEBAR_CATS.find((c) => c.id === activeCategory);
  const activeCatLabel = activeCatEntry ? t(activeCatEntry.tr, activeCatEntry.en) : activeCategory;

  const renderPkgCard = (pkg: CatalogPackage) => {
    const vis = PKG_VISUALS[pkg.id] ?? {
      code: pkg.name.slice(0, 2).toUpperCase(),
      bg: '#475569',
    };
    const isSel = selectedIds.has(pkg.id);
    const resItem = resultByPkgId.get(pkg.id);

    return (
      <button
        key={pkg.id}
        type="button"
        className={`pkg-select-card ${isSel ? 'is-selected' : ''}`}
        onClick={() => togglePkg(pkg.id)}
        disabled={installing}
      >
        <div className="pkg-select-left">
          <span className="pkg-icon-sq" style={{ background: vis.bg }}>
            {vis.code}
          </span>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
              <span style={{ fontSize: 14.5, fontWeight: 700, color: '#0f172a' }}>{pkg.name}</span>
              <span className="pkg-method-chip">{pkg.method}</span>
              {pkg.default_selected && (
                <span className="tier-tag t0" style={{ height: 20, fontSize: 10.5 }}>
                  {t('Önerilen', 'Recommended')}
                </span>
              )}
              {resItem && (
                <span
                  className={`pkg-status-pill ${
                    resItem.status === 'installed'
                      ? 'is-installed'
                      : resItem.status === 'simulated'
                        ? 'is-simulated'
                        : 'is-failed'
                  }`}
                >
                  {resItem.status === 'installed'
                    ? t('KURULDU', 'INSTALLED')
                    : resItem.status === 'simulated'
                      ? 'DRY-RUN'
                      : t('HATA', 'FAILED')}
                </span>
              )}
            </div>
            <div style={{ fontSize: 12, color: '#475569', marginTop: 3, lineHeight: 1.35 }}>
              {pkg.description}
            </div>
            {resItem?.message && (
              <div
                className="mono"
                style={{
                  fontSize: 11,
                  color: resItem.status === 'failed' ? '#b91c1c' : '#047857',
                  marginTop: 4,
                  wordBreak: 'break-word',
                }}
              >
                {resItem.message}
              </div>
            )}
          </div>
        </div>
        <span className={`custom-check ${isSel ? 'is-checked' : ''}`}>
          {isSel && <IconCheck size={12} />}
        </span>
      </button>
    );
  };

  return (
    <div
      className="modal-center-layer"
      role="dialog"
      aria-modal="true"
      aria-label="AI Paket Merkezi"
      onClick={() => {
        if (!installing) onClose();
      }}
    >
      <section
        className="lg-surface with-glint pkg-hub-window"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Left Translucent Sidebar */}
        <aside className="pkg-hub-sidebar">
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span className="aether-prism-icon" style={{ width: 32, height: 32, borderRadius: 10 }}>
                <IconPrismLogo size={16} />
              </span>
              <span style={{ fontSize: 16, fontWeight: 700 }}>Aether OS</span>
            </div>

            <div>
              <h1
                style={{
                  fontFamily: 'var(--font-display)',
                  fontSize: 25,
                  fontWeight: 700,
                  letterSpacing: '-0.025em',
                }}
              >
                {t('AI Paket Merkezi', 'AI Package Hub')}
              </h1>
              <p style={{ fontSize: 13, color: '#475569', marginTop: 4 }}>
                {catalog.length} {t('paket', 'packages')} · {selectedCount} {t('seçili', 'selected')}
              </p>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              {SIDEBAR_CATS.map((cat) => {
                const IconComp = cat.icon;
                const active = activeCategory === cat.id;
                const catPkgs =
                  cat.id === 'ALL'
                    ? catalog
                    : catalog.filter((p) => normalizeCategory(p.category) === cat.id);
                const catSel = catPkgs.filter((p) => selectedIds.has(p.id)).length;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    className={`pkg-cat-btn ${active ? 'is-active' : ''}`}
                    onClick={() => setActiveCategory(cat.id)}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 9 }}>
                      <IconComp size={15} />
                      <span>{t(cat.tr, cat.en)}</span>
                    </span>
                    <span style={{ fontSize: 12, color: '#64748b', fontWeight: 600 }}>
                      {catSel}/{catPkgs.length}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Bottom Real Service Status & Quick Selection Card */}
          <div className="rail-white-card" style={{ gap: 10 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span className="kicker-text" style={{ fontSize: 10.5 }}>
                {t('KURULUM SERVİSİ', 'INSTALLER SERVICE')}
              </span>
              <span
                className={`live-dot ${connectionMode === 'live' ? 'emerald' : 'amber'}`}
                title={connectionMode}
              />
            </div>

            <div style={{ fontSize: 13, fontWeight: 600, color: '#0f172a' }}>
              {connectionMode === 'live'
                ? t('os-agentd bağlı (gerçek kurulum hazır)', 'os-agentd live (ready to install)')
                : t('aios-bridge bağlı değil', 'aios-bridge offline')}
            </div>

            {connectionMode !== 'live' && (
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 32, fontSize: 12, border: '1px solid #e2e8f0' }}
                onClick={() => ipc.connect()}
              >
                {t('Yeniden Bağlan', 'Reconnect')}
              </button>
            )}

            <div style={{ display: 'flex', gap: 6, marginTop: 2 }}>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ flex: 1, height: 32, padding: '0 10px', fontSize: 12 }}
                onClick={selectRecommended}
                disabled={installing}
              >
                {t('Önerilenler', 'Recommended')}
              </button>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ flex: 1, height: 32, padding: '0 10px', fontSize: 12 }}
                onClick={clearSelection}
                disabled={installing}
              >
                {t('Temizle', 'Clear')}
              </button>
            </div>
          </div>
        </aside>

        {/* Right Crisp White Main Panel */}
        <div className="pkg-hub-main">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
            <div>
              <div className="kicker-text">{activeCatLabel.toLocaleUpperCase(locale)}</div>
              <div style={{ fontSize: 12.5, color: '#64748b', marginTop: 2 }}>
                {visiblePackages.length} {t('uygulama listeleniyor', 'apps listed')}
              </div>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ height: 32, padding: '0 12px', fontSize: 12 }}
                onClick={selectVisibleAll}
                disabled={installing}
              >
                {t('Tümünü Seç', 'Select All')}
              </button>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 32, padding: '0 12px', fontSize: 13, border: '1px solid #e2e8f0' }}
                onClick={onClose}
                disabled={installing}
                aria-label={t('Kapat', 'Close')}
              >
                ×
              </button>
            </div>
          </div>

          {connectionMode !== 'live' && (
            <div className="pkg-warning-bar">
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <IconShieldAlert size={15} />
                <span>
                  {t(
                    'Sistem ajanı (aios-bridge / os-agentd) çevrimdışı. Gerçek paket kurulumu için servisin bağlı olması gerekir.',
                    'System daemon (aios-bridge / os-agentd) is offline. Live connection is required for real installation.',
                  )}
                </span>
              </span>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 30, padding: '0 12px', fontSize: 12 }}
                onClick={() => ipc.connect()}
              >
                {t('Yeniden Bağlan', 'Reconnect')}
              </button>
            </div>
          )}

          <div className="pkg-scroll-body">
            <div className="pkg-grid-2">{visiblePackages.map(renderPkgCard)}</div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            {(installing || installResult || installError) && (
              <div
                className={`pkg-sandbox-bar ${installError ? 'is-error' : ''}`}
                role="status"
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
                  {installing && <span className="pkg-spinner" aria-hidden="true" />}
                  <strong style={{ color: installError ? '#b91c1c' : '#0f172a' }}>
                    {installing
                      ? `${selectedCount} paket ${dryRun ? 'doğrulanıyor (Dry-Run)' : 'sistemde kuruluyor'}...`
                      : installError ??
                        installResult?.summary ??
                        `${installResult?.installed.length ?? 0} paket işlendi.`}
                  </strong>
                </div>
                {installResult && !installing && (
                  <span className="mono" style={{ fontSize: 12, color: '#475569', flexShrink: 0 }}>
                    {installResult.installed.length} başarılı · {installResult.failed.length} hata
                  </span>
                )}
              </div>
            )}

            {/* Bottom Dry-Run + Action Footer */}
            <div className="pkg-footer-bar">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span style={{ fontSize: 13.5, fontWeight: 600 }}>Dry-Run</span>
                <button
                  type="button"
                  className={`toggle-switch ${dryRun ? 'is-on' : ''}`}
                  onClick={() => setDryRun((p) => !p)}
                  role="switch"
                  aria-checked={dryRun}
                  aria-label="Dry-Run"
                  disabled={installing}
                >
                  <span className="toggle-thumb" />
                </button>
                <span style={{ fontSize: 12.5, color: '#475569' }}>
                  {t('Sadece kurulum planını kontrol et', 'Preview installation plan only')}
                </span>
              </div>

              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <button
                  type="button"
                  className="btn-white-pill"
                  style={{ height: 42, border: '1px solid #e2e8f0' }}
                  onClick={onClose}
                  disabled={installing}
                >
                  {t('Kapat', 'Close')}
                </button>
                <button
                  type="button"
                  className="btn-dark-pill"
                  style={{ height: 42 }}
                  disabled={installing || selectedCount === 0}
                  onClick={() => void handleInstall()}
                >
                  <IconDownload size={15} />
                  <span>
                    {installing
                      ? t('Kuruluyor...', 'Installing...')
                      : dryRun
                        ? t(`Seçilen ${selectedCount} Paketi Doğrula`, `Verify ${selectedCount} Selected`)
                        : t(`Seçilen ${selectedCount} Paketi Kur`, `Install ${selectedCount} Selected`)}
                  </span>
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
