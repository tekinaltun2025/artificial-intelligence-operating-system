import React, { useState } from 'react';
import {
  IconArrowLeft,
  IconArrowRight,
  IconCheck,
  IconClock,
  IconCloud,
  IconGlobe,
  IconMic,
  IconPrismLogo,
  IconWifi,
} from './Icons';

interface OnboardingWizardProps {
  open: boolean;
  onBack: () => void;
  onContinueToPackages: () => void;
}

const CALIBRATION_WAVE = [
  14, 26, 36, 48, 30, 58, 42, 72, 54, 92, 68, 108, 86, 134, 102, 148,
  122, 160, 138, 148, 118, 132, 96, 114, 78, 92, 60, 74, 46, 56, 34, 22, 14,
];

export const OnboardingWizard: React.FC<OnboardingWizardProps> = ({
  open,
  onBack,
  onContinueToPackages,
}) => {
  const [aecOn, setAecOn] = useState(true);
  const [llmMode, setLlmMode] = useState<'ollama' | 'llamacpp' | 'cloud'>('ollama');
  const [apiKey, setApiKey] = useState('sk-••••••••••••••');

  if (!open) return null;

  return (
    <div className="modal-center-layer" role="dialog" aria-modal="true" aria-label="İlk Açılış Kurulumu">
      <section className="lg-surface with-glint wizard-glass-window">
        {/* Left Stepper Sidebar */}
        <aside className="wizard-left-col">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span className="aether-prism-icon" style={{ width: 32, height: 32, borderRadius: 10 }}>
              <IconPrismLogo size={16} />
            </span>
            <span style={{ fontSize: 16, fontWeight: 700 }}>Aether OS</span>
          </div>

          <div style={{ marginTop: 14 }}>
            <h1 style={{ fontFamily: 'var(--font-display)', fontSize: 32, fontWeight: 700, letterSpacing: '-0.03em' }}>
              Hoş geldiniz
            </h1>
            <p style={{ fontSize: 13.5, color: '#475569', marginTop: 6 }}>
              Kurulum yaklaşık 4 dakika sürer.
            </p>
          </div>

          <div className="wizard-steps-list">
            <div className="wizard-step-item">
              <span className="step-circle done"><IconCheck size={14} /></span>
              <div>
                <div style={{ fontSize: 14, fontWeight: 600 }}>Dil ve Wi-Fi</div>
                <div style={{ fontSize: 12, color: '#059669', fontWeight: 600 }}>Tamamlandı</div>
              </div>
            </div>

            <div className="wizard-step-item">
              <span className="step-circle active">2</span>
              <div>
                <div style={{ fontSize: 14, fontWeight: 700 }}>Ses ve Wake-Word</div>
                <div style={{ fontSize: 12, color: '#7c3aed', fontWeight: 600 }}>Devam ediyor</div>
              </div>
            </div>

            <div className="wizard-step-item">
              <span className="step-circle next">3</span>
              <div>
                <div style={{ fontSize: 14, fontWeight: 600 }}>AI modeli</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>Bu ekranda</div>
              </div>
            </div>

            <div className="wizard-step-item">
              <span className="step-circle later">4</span>
              <div>
                <div style={{ fontSize: 14, fontWeight: 500, color: '#475569' }}>Paketler</div>
                <div style={{ fontSize: 12, color: '#64748b' }}>Sonra</div>
              </div>
            </div>
          </div>
        </aside>

        {/* Right 3 Step Cards */}
        <div className="wizard-3-cards">
          {/* Card 01: Dil ve Wi-Fi */}
          <div className="wizard-step-card">
            <div>
              <div className="wizard-num-row">
                <span className="wizard-num">01</span>
                <span className="tier-tag t0" style={{ height: 26, padding: '0 10px', gap: 5 }}>
                  <IconCheck size={12} /> Tamamlandı
                </span>
              </div>
              <h2 style={{ fontSize: 17, fontWeight: 700 }}>Dil ve Wi-Fi</h2>
              <p style={{ fontSize: 13, color: '#64748b', marginTop: 4 }}>
                Sistem dili ve ağ bağlantısı hazır.
              </p>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12, marginTop: 22 }}>
                <div className="wizard-info-box">
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
                    <IconGlobe size={16} /> Türkçe (Türkiye)
                  </span>
                  <span className="tier-tag t0" style={{ width: 24, height: 24, padding: 0 }}>
                    <IconCheck size={12} />
                  </span>
                </div>

                <div className="wizard-info-box">
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
                    <IconWifi size={16} />
                    <span>
                      <div>Aether-Lab 6E</div>
                      <div style={{ fontSize: 12, color: '#059669', fontWeight: 600 }}>Bağlı</div>
                    </span>
                  </span>
                  <span className="tier-tag t0" style={{ width: 24, height: 24, padding: 0 }}>
                    <IconCheck size={12} />
                  </span>
                </div>

                <div className="wizard-info-box">
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
                    <IconClock size={16} /> Saat dilimi: İstanbul
                  </span>
                </div>
              </div>
            </div>

            <p style={{ fontSize: 12, color: '#64748b', lineHeight: 1.45 }}>
              Bu seçimleri daha sonra Ayarlar&apos;dan değiştirebilirsiniz.
            </p>
          </div>

          {/* Card 02: Mikrofon ve Wake-Word (Active) */}
          <div className="wizard-step-card is-live">
            <div>
              <div className="wizard-num-row">
                <span className="wizard-num">02</span>
                <span className="tier-tag t1" style={{ height: 26, padding: '0 10px', gap: 6 }}>
                  <span className="live-dot violet" style={{ width: 6, height: 6 }} /> Canlı
                </span>
              </div>
              <h2 style={{ fontSize: 17, fontWeight: 700 }}>Mikrofon ve Wake-Word</h2>
              <p style={{ fontSize: 13, color: '#64748b', marginTop: 4 }}>
                Sesinizi tanımam için üç örnek gerekli.
              </p>

              <div className="wizard-wave-box" style={{ marginTop: 18 }}>
                {CALIBRATION_WAVE.map((h, i) => (
                  <span key={i} className="wizard-wave-bar" style={{ height: `${h}px` }} />
                ))}
              </div>

              <div style={{ textAlign: 'center', fontSize: 18, fontWeight: 700, marginTop: 14 }}>
                &ldquo;Hey Aether&rdquo; deyin
              </div>

              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginTop: 10, fontSize: 13, color: '#334155' }}>
                <span>2 / 3 örnek alındı</span>
                <span style={{ display: 'inline-flex', gap: 6 }}>
                  <span className="live-dot emerald" />
                  <span className="live-dot emerald" />
                  <span style={{ width: 8, height: 8, borderRadius: '50%', border: '1.5px solid #94a3b8' }} />
                </span>
              </div>

              <div className="wizard-info-box" style={{ marginTop: 12, padding: '10px 14px' }}>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                  <IconMic size={15} /> PipeWire AEC
                </span>
                <button
                  type="button"
                  className={`toggle-switch ${aecOn ? 'is-on' : ''}`}
                  onClick={() => setAecOn((p) => !p)}
                  role="switch"
                  aria-checked={aecOn}
                >
                  <span className="toggle-thumb" />
                </button>
              </div>
            </div>

            <div style={{ marginTop: 10 }}>
              <div className="kicker-text" style={{ fontSize: 10, marginBottom: 6 }}>GİRİŞ SEVİYESİ</div>
              <div style={{ height: 6, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
                <div style={{ width: '64%', height: '100%', background: '#10b981', borderRadius: 999 }} />
              </div>
            </div>
          </div>

          {/* Card 03: Hibrit LLM */}
          <div className="wizard-step-card">
            <div>
              <div className="wizard-num-row">
                <span className="wizard-num">03</span>
                <span className="tier-tag" style={{ background: '#f1f5f9', color: '#475569', height: 26, padding: '0 10px' }}>
                  Sıradaki
                </span>
              </div>
              <h2 style={{ fontSize: 17, fontWeight: 700 }}>Hibrit LLM</h2>
              <p style={{ fontSize: 13, color: '#64748b', marginTop: 4 }}>
                Yapay zekâ nerede çalışsın?
              </p>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 11, marginTop: 20 }}>
                <button
                  type="button"
                  onClick={() => setLlmMode('ollama')}
                  style={{
                    textAlign: 'left',
                    padding: '13px 14px',
                    borderRadius: 14,
                    border: llmMode === 'ollama' ? '1.5px solid #8b5cf6' : '1px solid #e2e8f0',
                    background: llmMode === 'ollama' ? '#f5f3ff' : '#ffffff',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 11,
                  }}
                >
                  <span className={`radio-dot ${llmMode === 'ollama' ? 'is-on' : ''}`} style={{ borderColor: llmMode === 'ollama' ? '#7c3aed' : undefined }} />
                  <div>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 7, fontSize: 13.5, fontWeight: 700, whiteSpace: 'nowrap' }}>
                      <span>Yerel — Ollama</span>
                      <span className="tier-tag t0" style={{ fontSize: 10 }}>Önerilen</span>
                    </div>
                    <div style={{ fontSize: 12, color: '#64748b', marginTop: 2 }}>Kolay kurulum, çevrimdışı</div>
                  </div>
                </button>

                <button
                  type="button"
                  onClick={() => setLlmMode('llamacpp')}
                  style={{
                    textAlign: 'left',
                    padding: '13px 14px',
                    borderRadius: 14,
                    border: llmMode === 'llamacpp' ? '1.5px solid #8b5cf6' : '1px solid #e2e8f0',
                    background: '#ffffff',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 11,
                  }}
                >
                  <span className={`radio-dot ${llmMode === 'llamacpp' ? 'is-on' : ''}`} />
                  <div>
                    <div style={{ fontSize: 13.5, fontWeight: 700 }}>Yerel — llama.cpp</div>
                    <div style={{ fontSize: 12, color: '#64748b', marginTop: 2 }}>Gelişmiş ayarlar, çevrimdışı</div>
                  </div>
                </button>

                <div
                  style={{
                    padding: '13px 14px',
                    borderRadius: 14,
                    border: llmMode === 'cloud' ? '1.5px solid #8b5cf6' : '1px solid #e2e8f0',
                    background: '#ffffff',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 10,
                  }}
                >
                  <button
                    type="button"
                    onClick={() => setLlmMode('cloud')}
                    style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10, fontSize: 13.5, fontWeight: 700 }}>
                      <span className={`radio-dot ${llmMode === 'cloud' ? 'is-on' : ''}`} />
                      Bulut API anahtarları
                    </span>
                    <IconCloud size={15} />
                  </button>

                  <div>
                    <div className="kicker-text" style={{ fontSize: 10, marginBottom: 5 }}>API ANAHTARI</div>
                    <input
                      type="text"
                      value={apiKey}
                      onChange={(e) => setApiKey(e.target.value)}
                      className="mono"
                      style={{
                        width: '100%',
                        height: 38,
                        padding: '0 12px',
                        borderRadius: 10,
                        border: '1px solid #e2e8f0',
                        background: '#f8fafc',
                        fontSize: 12.5,
                      }}
                    />
                  </div>

                  <button
                    type="button"
                    className="btn-white-pill"
                    style={{ height: 36, width: '100%', fontSize: 13, border: '1px solid #e2e8f0' }}
                  >
                    + Anahtar ekle
                  </button>
                </div>
              </div>
            </div>

            <p style={{ fontSize: 12, color: '#64748b', lineHeight: 1.45 }}>
              Yerel öncelikli çalışır; bulut yalnızca siz izin verince kullanılır.
            </p>
          </div>
        </div>

        {/* Footer Bar */}
        <footer className="wizard-footer-row">
          <div style={{ display: 'flex', alignItems: 'center', gap: 24 }}>
            <div style={{ width: 200 }}>
              <div style={{ fontSize: 13, fontWeight: 600, marginBottom: 6 }}>Adım 2 / 4</div>
              <div style={{ height: 5, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
                <div style={{ width: '50%', height: '100%', background: '#7c3aed', borderRadius: 999 }} />
              </div>
            </div>

            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 40, display: 'inline-flex', alignItems: 'center', gap: 7 }}
              onClick={onBack}
            >
              <IconArrowLeft size={14} /> Geri
            </button>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 7 }}>
            <span style={{ width: 8, height: 8, borderRadius: '50%', background: '#10b981' }} />
            <span style={{ width: 24, height: 8, borderRadius: 999, background: '#7c3aed' }} />
            <span style={{ width: 8, height: 8, borderRadius: '50%', background: '#cbd5e1' }} />
            <span style={{ width: 8, height: 8, borderRadius: '50%', background: '#cbd5e1' }} />
          </div>

          <button type="button" className="btn-dark-pill" onClick={onContinueToPackages}>
            <span>Devam</span>
            <IconArrowRight size={15} />
          </button>
        </footer>
      </section>
    </div>
  );
};
