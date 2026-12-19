import React, { useEffect, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import type { AiosIpcClient, ConnectionMode } from '../ipc/client';
import type { Card, CardAction } from '../types/protocol';
import { CardRenderer } from './CardRenderer';
import { IconArrowRight, IconPrismLogo, IconScan, IconSearch } from './Icons';

interface ChatTurn {
  id: string;
  role: 'user' | 'assistant';
  text: string;
  cards?: Card[];
}

interface CopilotDrawerProps {
  open: boolean;
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  onCardAction: (action: CardAction, card: Card) => void;
  onAnalyzeScreen: () => void;
  onCommitBrightness: (v: number) => void;
  onCommitVolume: (v: number) => void;
  onClose: () => void;
}

export const CopilotDrawer: React.FC<CopilotDrawerProps> = ({
  open,
  ipc,
  connectionMode,
  onCardAction,
  onAnalyzeScreen,
  onCommitBrightness,
  onCommitVolume,
  onClose,
}) => {
  const { t } = useI18n();
  const [turns, setTurns] = useState<ChatTurn[]>([]);
  const [input, setInput] = useState('');
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const endRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    window.setTimeout(() => inputRef.current?.focus(), 30);
    if (turns.length === 0 && connectionMode === 'live') {
      void ipc
        .restoreContext('copilot-main')
        .then((ctx) => {
          if (ctx?.messages && ctx.messages.length > 0) {
            setTurns(
              ctx.messages.map((m, idx) => ({
                id: `restored-${idx}`,
                role: m.role === 'user' ? 'user' : 'assistant',
                text: m.content,
              })),
            );
          }
        })
        .catch(() => undefined);
    }
  }, [open, connectionMode, ipc, turns.length]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [turns]);

  if (!open) return null;

  const submitPrompt = async (promptText: string) => {
    const trimmed = promptText.trim();
    if (!trimmed || busy) return;
    const userTurn: ChatTurn = { id: `u-${Date.now()}`, role: 'user', text: trimmed };
    const nextTurns = [...turns, userTurn];
    setTurns(nextTurns);
    setInput('');
    setBusy(true);
    try {
      const resp = await ipc.submitTurn({ utterance: trimmed, silent_mode: true });
      const assistantTurn: ChatTurn = {
        id: resp.turn_id || `a-${Date.now()}`,
        role: 'assistant',
        text: resp.spoken_text || (resp.cards[0]?.body ?? t('İşlem tamamlandı.', 'Done.')),
        cards: resp.cards,
      };
      const updated = [...nextTurns, assistantTurn];
      setTurns(updated);
      void ipc
        .saveContext(
          'copilot-main',
          'os-agentd',
          updated.map((t) => ({ role: t.role, content: t.text })),
        )
        .catch(() => undefined);
    } catch (err) {
      setTurns((prev) => [
        ...prev,
        {
          id: `err-${Date.now()}`,
          role: 'assistant',
          text: err instanceof Error ? `Hata: ${err.message}` : 'İstek işlenemedi.',
        },
      ]);
    } finally {
      setBusy(false);
    }
  };

  return (
    <aside className="copilot-drawer-anchor" role="dialog" aria-label="Aether AI Copilot">
      <div className="lg-surface with-glint copilot-drawer-shell">
        <header style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 9 }}>
            <span className="aether-prism-icon" style={{ width: 28, height: 28, borderRadius: 9 }}>
              <IconPrismLogo size={14} />
            </span>
            <div>
              <div style={{ fontSize: 15, fontWeight: 700, color: '#0f172a' }}>Aether Copilot</div>
              <div style={{ fontSize: 11.5, color: '#64748b' }}>
                {connectionMode === 'live'
                  ? t('os-agentd + ContextStore bağlı', 'os-agentd + ContextStore connected')
                  : t('Servis bekleniyor', 'Waiting for service')}
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {turns.length > 0 && (
              <button
                type="button"
                className="audit-filter-btn"
                style={{ height: 28, padding: '0 10px', fontSize: 11.5 }}
                onClick={() => setTurns([])}
              >
                {t('Temizle', 'Clear')}
              </button>
            )}
            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 28, padding: '0 10px', fontSize: 13 }}
              onClick={onClose}
              aria-label={t('Kapat', 'Close')}
            >
              ×
            </button>
          </div>
        </header>

        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
          <button
            type="button"
            className="audit-filter-btn"
            style={{ height: 28, padding: '0 10px', fontSize: 11.5, display: 'inline-flex', alignItems: 'center', gap: 5 }}
            onClick={onAnalyzeScreen}
          >
            <IconScan size={12} /> {t('Ekranı İncele', 'Analyze Screen')}
          </button>
          <button
            type="button"
            className="audit-filter-btn"
            style={{ height: 28, padding: '0 10px', fontSize: 11.5, display: 'inline-flex', alignItems: 'center', gap: 5 }}
            onClick={() => void submitPrompt(t('pil durumunu göster', 'show battery status'))}
          >
            <IconSearch size={12} /> {t('Sistem Durumu', 'System Status')}
          </button>
        </div>

        <div className="copilot-messages-list">
          {turns.length === 0 ? (
            <div className="audit-empty-state" style={{ padding: '40px 16px' }}>
              {t(
                'Herhangi bir OS komutu, belge özeti veya yerel/bulut AI sorusu yazın. Konuşma geçmişi otomatik olarak ContextStore içine kaydedilir.',
                'Type any OS command, document summary request, or local/cloud AI question. Conversation history is saved automatically to ContextStore.',
              )}
            </div>
          ) : (
            turns.map((t) => (
              <div key={t.id} className={`copilot-msg is-${t.role}`}>
                <div className="copilot-msg-text">{t.text}</div>
                {t.cards && t.cards.length > 0 && (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 8 }}>
                    {t.cards.map((card) => (
                      <CardRenderer
                        key={card.id}
                        card={card}
                        compact
                        onAction={onCardAction}
                        onCommitBrightness={onCommitBrightness}
                        onCommitVolume={onCommitVolume}
                      />
                    ))}
                  </div>
                )}
              </div>
            ))
          )}
          <div ref={endRef} />
        </div>

        <form
          className="copilot-input-bar"
          onSubmit={(e) => {
            e.preventDefault();
            void submitPrompt(input);
          }}
        >
          <input
            ref={inputRef}
            type="text"
            className="palette-search-input"
            style={{ fontSize: 13.5 }}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder={t("Aether AI'ya yazın... (Alt+Space)", 'Ask Aether AI... (Alt+Space)')}
            disabled={busy}
          />
          <button
            type="submit"
            className="lock-submit-circle"
            style={{ width: 34, height: 34 }}
            disabled={busy || !input.trim()}
            aria-label={t('Gönder', 'Send')}
          >
            <IconArrowRight size={15} />
          </button>
        </form>
      </div>
    </aside>
  );
};
