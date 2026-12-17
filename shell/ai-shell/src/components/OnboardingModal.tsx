import React, { useCallback, useEffect, useState } from 'react';
import { DEFAULT_MCP_TOOLS, type AiosIpcClient, type ConnectionMode } from '../ipc/client';
import type { AgentConfig, McpToolDef, SystemTelemetry, VoiceModelStatus } from '../types/protocol';

interface OnboardingModalProps {
  open: boolean;
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  telemetry: SystemTelemetry | null;
  isPowerSave: boolean;
  onClose: () => void;
  onConfigSaved: (cfg: AgentConfig) => void;
}

const DEFAULT_LOCAL_LLM_URL = 'http://127.0.0.1:8080/v1/chat/completions';

interface SaveFeedback {
  kind: 'success' | 'error';
  message: string;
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

  const refreshDiagnostics = useCallback(async () => {
    setLoading(true);
    const [cfgRes, telRes, modelsRes, memRes] = await Promise.allSettled([
      ipc.getConfig(),
      ipc.getTelemetry(),
      ipc.getVoiceModels(),
      ipc.searchMemory('aios', 1),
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

    setLoading(false);
  }, [ipc]);

  useEffect(() => {
    if (!open) return;
    setFeedback(null);
    void refreshDiagnostics();
  }, [open, refreshDiagnostics]);

  useEffect(() => {
    if (telemetry) {
      setLiveTelemetry(telemetry);
    }
  }, [telemetry]);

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
            <h2 id="onboarding-modal-title">AI Yönlendirme &amp; Gizlilik Profili</h2>
            <p className="onboarding-subtitle">
              Yerel llama.cpp çıkarımını, opsiyonel Tier 2 bulut ucunu ve ses uyandırma davranışını yapılandırın.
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

        <form className="onboarding-form" onSubmit={(e) => void handleSave(e)}>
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
      </div>
    </div>
  );
};
