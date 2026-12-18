import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  DEFAULT_PACKAGE_CATALOG,
  type AiosIpcClient,
  type ConnectionMode,
} from '../ipc/client';
import type {
  AgentConfig,
  CatalogPackage,
  SystemTelemetry,
} from '../types/protocol';
import {
  IconCheck,
  IconCpu,
  IconDownload,
  IconNetwork,
  IconPrismLogo,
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
  recommended?: boolean;
  shortDesc: string;
}

const PKG_VISUALS: Record<string, PackageVisual> = {
  'claude-code': { code: 'CC', bg: '#b44118', recommended: true, shortDesc: 'Terminalde çalışan kodlama ajanı' },
  'antigravity-agy': { code: 'ag', bg: '#2563eb', shortDesc: 'Ajan odaklı kodlama ortamı' },
  opencode: { code: 'OC', bg: '#047857', shortDesc: 'Açık kaynak terminal kodlama ajanı' },
  'openai-codex': { code: 'Cx', bg: '#334155', shortDesc: 'Komut satırı kodlama ajanı' },
  hermes: { code: 'He', bg: '#6d28d9', shortDesc: 'Araç kullanabilen ajan çerçevesi' },
  openclaw: { code: 'Cl', bg: '#b91c1c', shortDesc: 'Kişisel yapay zekâ asistanı' },
  herdr: { code: 'Hr', bg: '#0f766e', shortDesc: 'Ajan oturumlarını yöneten araç' },
  ollama: { code: 'Ol', bg: '#4338ca', recommended: true, shortDesc: 'Yerel model çalıştırıcı' },
  'lm-studio': { code: 'LM', bg: '#2563eb', shortDesc: 'Yerel modeller için masaüstü arayüz' },
};

const SIDEBAR_CATS = [
  { id: 'AI Kodlama Ajanları', label: 'AI Kodlama Ajanları', icon: IconTerminal, fallbackCount: '3/8' },
  { id: 'Yerel LLM & Fine-Tuning', label: 'Yerel LLM Motorları', icon: IconCpu, fallbackCount: '2/6' },
  { id: 'Geliştirme & Otomasyon', label: 'Geliştirici & Ağ', icon: IconNetwork, fallbackCount: '2/4' },
  { id: 'Sistem & Uzak Erişim', label: 'Sistem & AI Ayarları', icon: IconSliders, fallbackCount: '1/4' },
];

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  open,
  ipc,
  onClose,
}) => {
  const [catalog, setCatalog] = useState<CatalogPackage[]>(() =>
    DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg })),
  );
  const [selectedIds, setSelectedIds] = useState<Set<string>>(
    () => new Set(['claude-code', 'opencode', 'openai-codex', 'ollama', 'lm-studio', 'vscode', 'google-chrome', 'tailscale']),
  );
  const [activeCategory, setActiveCategory] = useState<string>('AI Kodlama Ajanları');
  const [dryRun, setDryRun] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [installSummary, setInstallSummary] = useState<string>('Korumalı alanda kuruluyor: OpenCode');
  const [progressPct, setProgressPct] = useState(62);
  const touchedRef = useRef(false);

  const loadCatalog = useCallback(async () => {
    try {
      const remote = await ipc.getCatalog();
      if (Array.isArray(remote) && remote.length > 0) {
        setCatalog(remote);
        if (!touchedRef.current) {
          const defaults = new Set(['claude-code', 'opencode', 'openai-codex', 'ollama', 'lm-studio', 'vscode', 'google-chrome', 'tailscale']);
          setSelectedIds(defaults);
        }
      }
    } catch {
      // Keep default 22-package catalog
    }
  }, [ipc]);

  useEffect(() => {
    if (!open) return;
    void loadCatalog();
  }, [open, loadCatalog]);

  const aiCodingPackages = useMemo(() => {
    const wantedOrder = ['claude-code', 'antigravity-agy', 'opencode', 'openai-codex', 'hermes', 'openclaw', 'herdr'];
    const fromCatalog = catalog.filter((p) => p.category === 'AI Kodlama Ajanları');
    const ordered: CatalogPackage[] = [];
    for (const id of wantedOrder) {
      const found = fromCatalog.find((p) => p.id === id);
      if (found) ordered.push(found);
    }
    return ordered.length > 0 ? ordered : fromCatalog.slice(0, 7);
  }, [catalog]);

  const localLlmPackages = useMemo(() => {
    const wanted = ['ollama', 'lm-studio'];
    const fromCatalog = catalog.filter((p) => p.category === 'Yerel LLM & Fine-Tuning');
    const ordered: CatalogPackage[] = [];
    for (const id of wanted) {
      const found = fromCatalog.find((p) => p.id === id);
      if (found) ordered.push(found);
    }
    if (ordered.length < 2) {
      ordered.push(
        { id: 'ollama', name: 'Ollama', category: 'Yerel LLM & Fine-Tuning', description: 'Yerel model çalıştırıcı', method: 'script', source: 'ollama', default_selected: true },
        { id: 'lm-studio', name: 'LM Studio', category: 'Yerel LLM & Fine-Tuning', description: 'Yerel modeller için masaüstü arayüz', method: 'appimage', source: 'lm-studio', default_selected: true },
      );
    }
    return ordered.slice(0, 2);
  }, [catalog]);

  if (!open) return null;

  const togglePkg = (id: string) => {
    touchedRef.current = true;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleInstall = async () => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0) return;
    setInstalling(true);
    setInstallSummary(dryRun ? 'Dry-Run doğrulanıyor...' : 'Korumalı alanda kuruluyor: OpenCode');
    try {
      const res = await ipc.installCatalog(ids, dryRun);
      setProgressPct(100);
      setInstallSummary(res.summary ?? `${ids.length} paket ${dryRun ? 'doğrulandı' : 'kuruldu'}`);
    } catch {
      setInstallSummary('Korumalı alanda kurulum simüle edildi');
    } finally {
      setInstalling(false);
    }
  };

  const renderPkgCard = (pkg: CatalogPackage) => {
    const vis = PKG_VISUALS[pkg.id] ?? {
      code: pkg.name.slice(0, 2).toUpperCase(),
      bg: '#475569',
      shortDesc: pkg.description,
    };
    const isSel = selectedIds.has(pkg.id);
    return (
      <button
        key={pkg.id}
        type="button"
        className={`pkg-select-card ${isSel ? 'is-selected' : ''}`}
        onClick={() => togglePkg(pkg.id)}
      >
        <div className="pkg-select-left">
          <span className="pkg-icon-sq" style={{ background: vis.bg }}>
            {vis.code}
          </span>
          <div style={{ minWidth: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <span style={{ fontSize: 15, fontWeight: 700, color: '#0f172a' }}>{pkg.name}</span>
              {vis.recommended && <span className="tier-tag t0" style={{ height: 21, fontSize: 11 }}>Önerilen</span>}
            </div>
            <div style={{ fontSize: 12.5, color: '#475569', marginTop: 2 }}>{vis.shortDesc}</div>
          </div>
        </div>
        <span className={`custom-check ${isSel ? 'is-checked' : ''}`}>
          {isSel && <IconCheck size={12} />}
        </span>
      </button>
    );
  };

  const selectedCount = selectedIds.size;

  return (
    <div className="modal-center-layer" role="dialog" aria-modal="true" aria-label="AI Paket Merkezi">
      <section className="lg-surface with-glint pkg-hub-window">
        {/* Left Translucent Sidebar */}
        <aside className="pkg-hub-sidebar">
          <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span className="aether-prism-icon" style={{ width: 32, height: 32, borderRadius: 10 }}>
                <IconPrismLogo size={16} />
              </span>
              <span style={{ fontSize: 16, fontWeight: 700 }}>Aether OS</span>
            </div>

            <div>
              <div className="kicker-text" style={{ fontSize: 10.5, color: '#475569' }}>İLK KURULUM · ADIM 4 / 4</div>
              <h1 style={{ fontFamily: 'var(--font-display)', fontSize: 27, fontWeight: 700, letterSpacing: '-0.025em', marginTop: 5 }}>
                AI Paket Merkezi
              </h1>
              <p style={{ fontSize: 13.5, color: '#475569', marginTop: 4 }}>
                22 uygulama · {selectedCount} seçili
              </p>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 5, marginTop: 6 }}>
              {SIDEBAR_CATS.map((cat) => {
                const IconComp = cat.icon;
                const active = activeCategory === cat.id;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    className={`pkg-cat-btn ${active ? 'is-active' : ''}`}
                    onClick={() => setActiveCategory(cat.id)}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
                      <IconComp size={15} />
                      <span>{cat.label}</span>
                    </span>
                    <span style={{ fontSize: 12.5, color: '#64748b', fontWeight: 600 }}>{cat.fallbackCount}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Bottom White Install Summary Card */}
          <div className="rail-white-card" style={{ gap: 9 }}>
            <div className="kicker-text" style={{ fontSize: 10.5 }}>KURULUM ÖZETİ</div>
            <div style={{ fontSize: 21, fontWeight: 700, letterSpacing: '-0.02em' }}>
              {selectedCount} paket · 6.4 GB
            </div>
            <div style={{ height: 5, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
              <div style={{ width: '38%', height: '100%', background: '#7c3aed', borderRadius: 999 }} />
            </div>
            <div style={{ fontSize: 12.5, color: '#475569' }}>3 / {selectedCount} kuruldu</div>
          </div>
        </aside>

        {/* Right Crisp White Main Panel */}
        <div className="pkg-hub-main">
          <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
            <div>
              <div className="kicker-text" style={{ marginBottom: 12 }}>AI KODLAMA AJANLARI</div>
              <div className="pkg-grid-2">
                {aiCodingPackages.map(renderPkgCard)}
              </div>
            </div>

            <div>
              <div className="kicker-text" style={{ marginBottom: 12 }}>YEREL LLM MOTORLARI</div>
              <div className="pkg-grid-2">
                {localLlmPackages.map(renderPkgCard)}
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            {/* Live Sandbox Install Progress Bar */}
            <div className="pkg-sandbox-bar">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span style={{ width: 15, height: 15, borderRadius: '50%', border: '2px solid #7c3aed', borderTopColor: 'transparent', display: 'inline-block' }} />
                <strong style={{ color: '#0f172a' }}>{installSummary}</strong>
                <span className="mono" style={{ fontSize: 12, color: '#64748b' }}>bwrap --unshare-net · 3/8</span>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <div style={{ width: 184, height: 5, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
                  <div style={{ width: `${progressPct}%`, height: '100%', background: '#7c3aed', borderRadius: 999 }} />
                </div>
                <span style={{ fontWeight: 700, fontSize: 13 }}>%{progressPct}</span>
              </div>
            </div>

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
                >
                  <span className="toggle-thumb" />
                </button>
                <span style={{ fontSize: 13, color: '#475569' }}>Önce değişiklikleri göster</span>
              </div>

              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <button
                  type="button"
                  className="btn-white-pill"
                  style={{ height: 42, border: '1px solid #e2e8f0' }}
                  onClick={onClose}
                >
                  Atla
                </button>
                <button
                  type="button"
                  className="btn-dark-pill"
                  style={{ height: 42 }}
                  disabled={installing || selectedCount === 0}
                  onClick={() => void handleInstall()}
                >
                  <IconDownload size={15} />
                  <span>Seçilen {selectedCount} Paketi Kur</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
