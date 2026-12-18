import React, { useEffect, useState } from 'react';
import type { Card, CardAction, CardType, RiskTier } from '../types/protocol';

interface CardRendererProps {
  card: Card;
  compact?: boolean;
  onAction: (action: CardAction, card: Card) => void;
  onCommitBrightness?: (v: number) => void;
  onCommitVolume?: (v: number) => void;
}

const CARD_TYPE_META: Record<CardType, { label: string; accent: string }> = {
  summary: { label: 'Özet', accent: 'cyan' },
  action_list: { label: 'Eylemler', accent: 'indigo' },
  approval: { label: 'Güvenlik Onayı', accent: 'amber' },
  system_control: { label: 'Sistem Kontrolü', accent: 'emerald' },
  embedded_surface: { label: 'Gömülü Yüzey', accent: 'sky' },
  media_or_timer: { label: 'Zamanlayıcı / Medya', accent: 'violet' },
};

const TIER_LABEL: Record<RiskTier, string> = {
  0: 'Tier 0 • Oto',
  1: 'Tier 1 • Hızlı',
  2: 'Tier 2 • Onaylı',
};

function formatDuration(totalSeconds: number): string {
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

export const CardRenderer: React.FC<CardRendererProps> = ({
  card,
  compact = false,
  onAction,
  onCommitBrightness,
  onCommitVolume,
}) => {
  const meta = CARD_TYPE_META[card.type];
  const [brightness, setBrightness] = useState(60);
  const [volume, setVolume] = useState(45);
  const [timerSeconds, setTimerSeconds] = useState(25 * 60);
  const [timerRunning, setTimerRunning] = useState(card.type === 'media_or_timer');
  const [tableFilter, setTableFilter] = useState('');

  useEffect(() => {
    if (card.type !== 'media_or_timer' || !timerRunning) return;
    const id = window.setInterval(() => {
      setTimerSeconds((prev) => (prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => window.clearInterval(id);
  }, [card.type, timerRunning]);

  const handleCardAction = (action: CardAction) => {
    if (card.type === 'media_or_timer') {
      if (action.id === 'timer-toggle') {
        setTimerRunning((prev) => !prev);
      } else if (action.id === 'timer-reset') {
        setTimerSeconds(25 * 60);
        setTimerRunning(false);
      }
    }
    onAction(action, card);
  };

  return (
    <article
      className={`gen-card gen-card--${meta.accent} ${card.type === 'approval' ? 'gen-card--approval' : ''} ${compact ? 'gen-card--compact' : ''}`}
    >
      <header className="gen-card-header">
        <div className="gen-card-title-group">
          <div className="gen-card-eyebrow">
            <span className={`card-type-chip chip--${meta.accent}`}>{meta.label}</span>
            {card.status && <span className="card-status-pill">{card.status}</span>}
          </div>
          <h3 className="gen-card-title">{card.title}</h3>
          {card.subtitle && <p className="gen-card-subtitle">{card.subtitle}</p>}
        </div>
      </header>

      {card.body && <p className="gen-card-body">{card.body}</p>}

      {card.type === 'system_control' && (
        <div className="system-sliders">
          <label className="slider-row">
            <span className="slider-label">Parlaklık</span>
            <input
              type="range"
              min={10}
              max={100}
              value={brightness}
              onChange={(e) => setBrightness(Number(e.target.value))}
              onPointerUp={(e) => onCommitBrightness?.(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitBrightness?.(Number((e.target as HTMLInputElement).value))}
            />
            <span className="slider-value">%{brightness}</span>
          </label>
          <label className="slider-row">
            <span className="slider-label">Ses Çıkışı</span>
            <input
              type="range"
              min={0}
              max={100}
              value={volume}
              onChange={(e) => setVolume(Number(e.target.value))}
              onPointerUp={(e) => onCommitVolume?.(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitVolume?.(Number((e.target as HTMLInputElement).value))}
            />
            <span className="slider-value">%{volume}</span>
          </label>
        </div>
      )}

      {card.type === 'media_or_timer' && (
        <div className="timer-readout-box">
          <span className="timer-digits">{formatDuration(timerSeconds)}</span>
          <span className="timer-state">{timerRunning ? 'Aktif Sayaç' : 'Duraklatıldı'}</span>
        </div>
      )}

      {card.metrics && card.metrics.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {card.metrics.map((m, i) => {
            const pct = Math.max(0, Math.min(100, Math.round((m.value / (m.max ?? 100)) * 100)));
            return (
              <div key={`${card.id}-metric-${i}`} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12.5, fontWeight: 600 }}>
                  <span>{m.label}</span>
                  <span>
                    {m.value}
                    {m.unit ?? ''}
                  </span>
                </div>
                <div style={{ height: 6, borderRadius: 999, background: '#e2e8f0', overflow: 'hidden' }}>
                  <div style={{ width: `${pct}%`, height: '100%', background: '#2563eb', borderRadius: 999 }} />
                </div>
              </div>
            );
          })}
        </div>
      )}

      {card.table_columns && card.table_rows && card.table_rows.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <input
            type="text"
            className="settings-input"
            style={{ height: 30, fontSize: 12 }}
            value={tableFilter}
            onChange={(e) => setTableFilter(e.target.value)}
            placeholder="Tabloda filtrele..."
          />
          <div style={{ overflowX: 'auto' }}>
            <table className="audit-table">
              <thead>
                <tr>
                  {card.table_columns.map((col, idx) => (
                    <th key={idx}>{col}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {card.table_rows
                  .filter((row) =>
                    !tableFilter.trim()
                      ? true
                      : row.some((cell) =>
                          cell.toLocaleLowerCase('tr-TR').includes(tableFilter.trim().toLocaleLowerCase('tr-TR')),
                        ),
                  )
                  .map((row, rIdx) => (
                    <tr key={rIdx}>
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} style={{ padding: '8px 6px', fontSize: 12.5 }}>
                          {cell}
                        </td>
                      ))}
                    </tr>
                  ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {card.items && card.items.length > 0 && (
        <ul className="gen-card-items">
          {card.items.map((item, idx) => (
            <li key={`${card.id}-item-${idx}`} className={`card-item severity-${item.severity ?? 'info'}`}>
              <div className="card-item-head">
                <span className={`severity-dot dot-${item.severity ?? 'info'}`} />
                <span className="card-item-title">{item.title}</span>
              </div>
              <p className="card-item-detail">{item.detail}</p>
            </li>
          ))}
        </ul>
      )}

      {card.actions && card.actions.length > 0 && (
        <div className="gen-card-actions">
          {card.actions.map((action) => (
            <button
              key={action.id}
              type="button"
              className={`card-action-btn tier-${action.tier} ${action.snippet ? 'card-action-btn--rich' : ''}`}
              onClick={() => handleCardAction(action)}
            >
              {action.snippet ? (
                <div className="card-action-copy">
                  <span className="card-action-label">{action.label}</span>
                  {action.target && <code className="card-action-path">{action.target}</code>}
                  <p className="card-action-snippet">{action.snippet}</p>
                </div>
              ) : (
                <span>{action.label}</span>
              )}
              <span className="tier-badge">{TIER_LABEL[action.tier]}</span>
            </button>
          ))}
        </div>
      )}
    </article>
  );
};
