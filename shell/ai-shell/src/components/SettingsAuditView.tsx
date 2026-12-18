import React, { useMemo, useState } from 'react';
import type { AiosIpcClient } from '../ipc/client';
import type { AgentConfig } from '../types/protocol';
import { IconCheck, IconDownload, IconLock, IconSearch, IconTrash } from './Icons';

interface SettingsAuditViewProps {
  ipc: AiosIpcClient;
  powerSave: boolean;
  liquidGlassEnabled: boolean;
  onTogglePowerSave: (v: boolean) => void;
  onToggleLiquidGlass: (v: boolean) => void;
  onConfigSaved: (cfg: AgentConfig) => void;
  onStatusNotice: (msg: string) => void;
}

interface AuditEntry {
  time: string;
  tool: string;
  target: string;
  tier: 'T0' | 'T1' | 'T2';
  signature: string | null;
}

const AUDIT_ENTRIES: AuditEntry[] = [
  { time: '14:52', tool: 'fs.delete_recursive', target: '/home/user/Archive/2024-backups', tier: 'T2', signature: 'TPM2 · a41f…c9e2' },
  { time: '14:31', tool: 'pkg.install', target: 'ollama (korumalı alan)', tier: 'T2', signature: 'TPM2 · 77b0…1d4a' },
  { time: '13:58', tool: 'screen.context.read', target: 'org.gnome.Evince', tier: 'T1', signature: null },
  { time: '13:40', tool: 'notes.create', target: 'Tedarikçi görüşmesi', tier: 'T0', signature: null },
  { time: '11:12', tool: 'net.wifi.connect', target: 'Aether-Lab 6E', tier: 'T1', signature: null },
  { time: 'Dün 18:05', tool: 'fs.move', target: '~/Belgeler/Sözleşmeler', tier: 'T1', signature: null },
  { time: 'Dün 17:44', tool: 'pkg.remove', target: 'eski-llm-runtime', tier: 'T2', signature: 'TPM2 · 03cd…88f1' },
];

export const SettingsAuditView: React.FC<SettingsAuditViewProps> = ({
  powerSave,
  liquidGlassEnabled,
  onTogglePowerSave,
  onToggleLiquidGlass,
  onStatusNotice,
}) => {
  const [t0Auto, setT0Auto] = useState(true);
  const [t1Notify, setT1Notify] = useState(true);
  const [saveScreenCtx, setSaveScreenCtx] = useState(false);
  const [voiceHistory, setVoiceHistory] = useState(true);

  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<'all' | 'tier2' | 'signed'>('all');

  const filteredLogs = useMemo(() => {
    const q = query.trim().toLocaleLowerCase('tr-TR');
    return AUDIT_ENTRIES.filter((entry) => {
      if (filter === 'tier2' && entry.tier !== 'T2') return false;
      if (filter === 'signed' && !entry.signature) return false;
      if (!q) return true;
      return (
        entry.tool.toLocaleLowerCase('tr-TR').includes(q) ||
        entry.target.toLocaleLowerCase('tr-TR').includes(q) ||
        entry.time.toLocaleLowerCase('tr-TR').includes(q)
      );
    });
  }, [filter, query]);

  return (
    <div className="settings-stage">
      <section className="lg-surface settings-glass-window" aria-label="Ayarlar ve Ajan Denetim Günlüğü">
        {/* Left Column: Ayarlar */}
        <div className="settings-col">
          <h1 className="settings-h1">Ayarlar</h1>

          {/* İZİN KURALLARI */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>İZİN KURALLARI</div>

            <div className="settings-row">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span className="tier-tag t0">T0</span>
                <div>
                  <div style={{ fontSize: 13.5, fontWeight: 600 }}>Otomatik yürüt</div>
                  <div style={{ fontSize: 12, color: '#64748b' }}>Not, parlaklık, okuma</div>
                </div>
              </div>
              <button
                type="button"
                className={`toggle-switch ${t0Auto ? 'is-on' : ''}`}
                onClick={() => setT0Auto((p) => !p)}
                role="switch"
                aria-checked={t0Auto}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span className="tier-tag t1">T1</span>
                <div>
                  <div style={{ fontSize: 13.5, fontWeight: 600 }}>Bildirerek yürüt</div>
                  <div style={{ fontSize: 12, color: '#64748b' }}>Ekran bağlamı, ağ</div>
                </div>
              </div>
              <button
                type="button"
                className={`toggle-switch ${t1Notify ? 'is-on' : ''}`}
                onClick={() => setT1Notify((p) => !p)}
                role="switch"
                aria-checked={t1Notify}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span className="tier-tag t2">T2</span>
                <div>
                  <div style={{ fontSize: 13.5, fontWeight: 600 }}>Her zaman imzalı onay</div>
                  <div style={{ fontSize: 12, color: '#64748b' }}>Silme, kurulum, ödeme</div>
                </div>
              </div>
              <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8, color: '#b45309' }}>
                <IconLock size={14} />
                <span className="toggle-switch is-on" aria-label="Tier 2 kilitli açık">
                  <span className="toggle-thumb" />
                </span>
              </div>
            </div>
          </div>

          {/* ANLAMSAL BELLEK */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
              ANLAMSAL BELLEK · <span className="mono" style={{ textTransform: 'none' }}>memoryd</span>
            </div>

            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>Ekran bağlamını kaydet</span>
              <button
                type="button"
                className={`toggle-switch ${saveScreenCtx ? 'is-on' : ''}`}
                onClick={() => setSaveScreenCtx((p) => !p)}
                role="switch"
                aria-checked={saveScreenCtx}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>Sesli komut geçmişi</span>
              <button
                type="button"
                className={`toggle-switch ${voiceHistory ? 'is-on' : ''}`}
                onClick={() => setVoiceHistory((p) => !p)}
                role="switch"
                aria-checked={voiceHistory}
              >
                <span className="toggle-thumb" />
              </button>
            </div>

            <div className="settings-row-divider" />

            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>Saklama süresi</span>
              <span className="tier-tag" style={{ background: '#f1f5f9', color: '#0f172a', height: 28, padding: '0 12px', fontSize: 12 }}>
                30 gün
              </span>
            </div>

            <div style={{ display: 'flex', gap: 10, marginTop: 4 }}>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 36, padding: '0 14px', fontSize: 13, border: '1px solid #e2e8f0', display: 'inline-flex', alignItems: 'center', gap: 7 }}
                onClick={() => onStatusNotice('Anlamsal bellek yedeği dışa aktarıldı.')}
              >
                <IconDownload size={14} /> Dışa aktar
              </button>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 36, padding: '0 14px', fontSize: 13, border: '1px solid #fecaca', color: '#dc2626', display: 'inline-flex', alignItems: 'center', gap: 7 }}
                onClick={() => onStatusNotice('Bellek temizleme için Tier 2 onay gereklidir.')}
              >
                <IconTrash size={14} /> Belleği sil
              </button>
            </div>
          </div>

          {/* GÖRÜNÜM VE ERİŞİLEBİLİRLİK */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>GÖRÜNÜM VE ERİŞİLEBİLİRLİK</div>

            <div className="settings-row">
              <span style={{ fontSize: 13.5, fontWeight: 600 }}>Liquid Glass efektleri</span>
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
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>Düşük güç modu</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>Saydamlığı ve kırılmayı azaltır</div>
              </div>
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

        {/* Right Column: Ajan Denetim Günlüğü */}
        <div className="settings-col">
          <h1 className="settings-h1">Ajan Denetim Günlüğü</h1>

          <div className="audit-white-panel">
            <div className="audit-toolbar">
              <div className="audit-search-wrap">
                <IconSearch size={15} />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Günlükte ara..."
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
                className={`audit-filter-btn ${filter === 'signed' ? 'is-active' : ''}`}
                onClick={() => setFilter('signed')}
              >
                İmzalı
              </button>
            </div>

            <div style={{ flex: 1, overflowY: 'auto' }}>
              <table className="audit-table">
                <thead>
                  <tr>
                    <th>ZAMAN</th>
                    <th>ARAÇ</th>
                    <th>HEDEF</th>
                    <th>TIER</th>
                    <th>İMZA</th>
                  </tr>
                </thead>
                <tbody>
                  {filteredLogs.map((row, idx) => (
                    <tr key={`${row.tool}-${idx}`}>
                      <td style={{ color: '#334155', whiteSpace: 'nowrap' }}>{row.time}</td>
                      <td className="mono" style={{ fontWeight: 500 }}>{row.tool}</td>
                      <td className="mono" style={{ color: '#334155' }}>{row.target}</td>
                      <td>
                        <span className={`tier-tag ${row.tier.toLowerCase()}`}>{row.tier}</span>
                      </td>
                      <td>
                        {row.signature ? (
                          <span className="audit-sig">
                            <span style={{ color: '#059669' }}><IconCheck size={13} /></span>
                            <span>{row.signature}</span>
                          </span>
                        ) : (
                          <span style={{ color: '#94a3b8' }}>—</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5, color: '#475569', paddingTop: 6 }}>
              <IconLock size={13} />
              <span>Tier 2 kayıtları TPM2 ile imzalanır ve değiştirilemez.</span>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
