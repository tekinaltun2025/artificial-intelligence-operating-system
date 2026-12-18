import React, { useEffect, useMemo, useState } from 'react';
import type { AiosIpcClient, ConnectionMode } from '../ipc/client';
import type { AgentConfig, PolicyAuditEventParams } from '../types/protocol';
import { IconCheck, IconLock, IconSearch } from './Icons';

interface SettingsAuditViewProps {
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  auditEvents: PolicyAuditEventParams[];
  powerSave: boolean;
  liquidGlassEnabled: boolean;
  onTogglePowerSave: (v: boolean) => void;
  onToggleLiquidGlass: (v: boolean) => void;
  onConfigSaved: (cfg: AgentConfig) => void;
  onStatusNotice: (msg: string) => void;
  onClose: () => void;
}

function formatAuditTime(ts: string): string {
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return ts;
  return date.toLocaleTimeString('tr-TR', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export const SettingsAuditView: React.FC<SettingsAuditViewProps> = ({
  ipc,
  connectionMode,
  auditEvents,
  powerSave,
  liquidGlassEnabled,
  onTogglePowerSave,
  onToggleLiquidGlass,
  onConfigSaved,
  onStatusNotice,
  onClose,
}) => {
  const [airGapped, setAirGapped] = useState(true);
  const [wakeWordEnabled, setWakeWordEnabled] = useState(true);
  const [localLlmUrl, setLocalLlmUrl] = useState('http://127.0.0.1:8080/v1/chat/completions');
  const [cloudLlmUrl, setCloudLlmUrl] = useState('');
  const [saving, setSaving] = useState(false);

  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<'all' | 'tier2' | 'denied'>('all');

  useEffect(() => {
    let active = true;
    void ipc
      .getConfig()
      .then((cfg) => {
        if (!active) return;
        setAirGapped(Boolean(cfg.air_gapped_mode));
        setWakeWordEnabled(Boolean(cfg.wake_word_enabled));
        if (cfg.local_llm_url) setLocalLlmUrl(cfg.local_llm_url);
        setCloudLlmUrl(cfg.cloud_llm_url ?? '');
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [ipc]);

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const saved = await ipc.setConfig({
        air_gapped_mode: airGapped,
        wake_word_enabled: wakeWordEnabled,
        local_llm_url: localLlmUrl.trim(),
        cloud_llm_url: cloudLlmUrl.trim() || null,
      });
      onConfigSaved(saved);
    } catch (err) {
      onStatusNotice(
        err instanceof Error ? `Ayarlar kaydedilemedi: ${err.message}` : 'Ayarlar kaydedilemedi.',
      );
    } finally {
      setSaving(false);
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
      <section className="lg-surface settings-glass-window" aria-label="Ayarlar ve Ajan Denetim Günlüğü">
        {/* Left Column: Real OS & Agent Settings */}
        <div className="settings-col">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <h1 className="settings-h1">Ayarlar</h1>
            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 32, padding: '0 12px', fontSize: 13 }}
              onClick={onClose}
            >
              Kapat
            </button>
          </div>

          <form className="settings-card" onSubmit={(e) => void handleSaveConfig(e)}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
                AJAN &amp; LLM YAPILANDIRMASI
              </span>
              <span className={`tier-tag ${connectionMode === 'live' ? 't0' : 't2'}`} style={{ fontSize: 10.5 }}>
                {connectionMode === 'live' ? 'Canlı' : 'Çevrimdışı'}
              </span>
            </div>

            <div className="settings-row">
              <div>
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>Air-Gapped Mod</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>Yalnızca yerel LLM uç noktasını kullan</div>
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
                <div style={{ fontSize: 13.5, fontWeight: 600 }}>Wake-Word Dinleme</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>Pil %20 altına inince otomatik durur</div>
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

            <label style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>Yerel LLM URL</span>
              <input
                type="url"
                className="settings-input mono"
                value={localLlmUrl}
                onChange={(e) => setLocalLlmUrl(e.target.value)}
                placeholder="http://127.0.0.1:8080/v1/chat/completions"
              />
            </label>

            <label style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
              <span style={{ fontSize: 12, fontWeight: 600, color: '#475569' }}>
                Bulut LLM URL (İsteğe Bağlı)
              </span>
              <input
                type="url"
                className="settings-input mono"
                value={cloudLlmUrl}
                onChange={(e) => setCloudLlmUrl(e.target.value)}
                disabled={airGapped}
                placeholder="Air-gapped kapalıysa uç nokta girin"
              />
            </label>

            <button
              type="submit"
              className="btn-dark-pill"
              style={{ height: 38, justifyContent: 'center', marginTop: 4 }}
              disabled={saving}
            >
              <IconCheck size={14} />
              <span>{saving ? 'Kaydediliyor...' : 'Yapılandırmayı Kaydet'}</span>
            </button>
          </form>

          {/* Görünüm ve Güç */}
          <div className="settings-card">
            <div className="kicker-text" style={{ fontSize: 10.5, color: '#64748b' }}>
              GÖRÜNÜM VE GÜÇ
            </div>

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
                <div style={{ fontSize: 12, color: '#64748b' }}>Saydamlığı ve bulanıklığı kapatır</div>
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

        {/* Right Column: Real Live Agent Audit Log */}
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
                  placeholder="Canlı günlükte ara..."
                  aria-label="Denetim günlüğünde ara"
                />
              </div>

              <button
                type="button"
                className={`audit-filter-btn ${filter === 'all' ? 'is-active' : ''}`}
                onClick={() => setFilter('all')}
              >
                Tümü ({auditEvents.length})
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
                  Bu oturumda henüz ajan denetim kaydı yok. Ajan bir araç çalıştırdığında kayıtlar
                  burada canlı olarak görünür.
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
                        <td style={{ color: '#334155', whiteSpace: 'nowrap' }}>
                          {formatAuditTime(row.timestamp)}
                        </td>
                        <td className="mono" style={{ fontWeight: 500 }}>
                          {row.action}
                        </td>
                        <td className="mono" style={{ color: '#334155' }}>
                          {row.target}
                        </td>
                        <td>
                          <span className={`tier-tag t${row.tier}`}>T{row.tier}</span>
                        </td>
                        <td>
                          <span className="audit-sig">{row.decision}</span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>

            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 8,
                fontSize: 12.5,
                color: '#475569',
                paddingTop: 6,
              }}
            >
              <IconLock size={13} />
              <span>Politika motoru (aios-policy) tüm Tier 0/1/2 araç çağrılarını gerçek zamanlı kaydeder.</span>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
