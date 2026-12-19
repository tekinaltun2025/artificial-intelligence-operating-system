import React, { useCallback, useEffect, useState } from 'react';
import { useI18n } from '../i18n';
import type { AiosIpcClient, ConnectionMode } from '../ipc/client';
import type { FsEntry } from '../types/protocol';
import {
  IconArrowLeft,
  IconFileText,
  IconGrid,
  IconPrismLogo,
  IconShieldCheck,
  IconTerminal,
  IconUndo,
} from './Icons';

interface FilesViewProps {
  open: boolean;
  ipc: AiosIpcClient;
  connectionMode: ConnectionMode;
  onLaunchApp: (appId: string, label: string, target?: string) => void;
  onStatusNotice: (msg: string) => void;
  onClose: () => void;
}

const SIDEBAR_PLACES = [
  { tr: 'Ana Dizin', en: 'Home', path: '~' },
  { tr: 'Belgeler', en: 'Documents', path: '~/Documents' },
  { tr: 'İndirilenler', en: 'Downloads', path: '~/Downloads' },
  { tr: 'Projeler', en: 'Projects', path: '~/Projects' },
  { tr: 'Notlar', en: 'Notes', path: '~/Notes' },
  { tr: 'Anlamsal (~/Semantic)', en: 'Semantic (~/Semantic)', path: '~/Semantic' },
];

function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '—';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

export const FilesView: React.FC<FilesViewProps> = ({
  open,
  ipc,
  connectionMode,
  onLaunchApp,
  onStatusNotice,
  onClose,
}) => {
  const { t } = useI18n();
  const [currentPath, setCurrentPath] = useState('~');
  const [parentPath, setParentPath] = useState<string | null>(null);
  const [entries, setEntries] = useState<FsEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadDir = useCallback(
    async (targetPath: string) => {
      if (connectionMode !== 'live') {
        setError(t('Dosya yöneticisi için sistem servisi (aios-bridge) bağlantısı gerekir.', 'File explorer requires system service (aios-bridge) connection.'));
        setEntries([]);
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const res = await ipc.listFiles(targetPath);
        setCurrentPath(res.path);
        setParentPath(res.parent);
        setEntries(res.entries ?? []);
      } catch (err) {
        setError(err instanceof Error ? err.message : 'Dizin açılamadı.');
        setEntries([]);
      } finally {
        setLoading(false);
      }
    },
    [connectionMode, ipc],
  );

  useEffect(() => {
    if (!open) return;
    void loadDir('~');
  }, [open, loadDir]);

  if (!open) return null;

  const handleOpenEntry = (entry: FsEntry) => {
    if (entry.is_dir) {
      void loadDir(entry.path);
      return;
    }
    const lower = entry.name.toLowerCase();
    if (lower.endsWith('.pdf')) {
      onLaunchApp('evince', entry.name, entry.path);
    } else {
      onLaunchApp('zed', entry.name, entry.path);
    }
  };

  return (
    <div
      className="modal-center-layer"
      role="dialog"
      aria-modal="true"
      aria-label="Aether Dosya ve Anlamsal Gezgin"
      onClick={onClose}
    >
      <section
        className="lg-surface with-glint pkg-hub-window"
        style={{ height: 'min(740px, 86vh)' }}
        onClick={(e) => e.stopPropagation()}
      >
        <aside className="pkg-hub-sidebar">
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span className="aether-prism-icon" style={{ width: 32, height: 32, borderRadius: 10 }}>
                <IconPrismLogo size={16} />
              </span>
              <span style={{ fontSize: 16, fontWeight: 700 }}>{t('Aether Dosyalar', 'Aether Files')}</span>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              {SIDEBAR_PLACES.map((place) => (
                <button
                  key={place.path}
                  type="button"
                  className={`pkg-cat-btn ${currentPath.endsWith(place.path.replace('~', '')) ? 'is-active' : ''}`}
                  onClick={() => void loadDir(place.path)}
                >
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                    <IconGrid size={14} />
                    <span>{t(place.tr, place.en)}</span>
                  </span>
                </button>
              ))}
            </div>
          </div>

          <div className="rail-white-card" style={{ gap: 8 }}>
            <div className="kicker-text" style={{ fontSize: 10.5 }}>{t('GÜVENLİ ÇALIŞMA ALANI', 'SAFE WORKSPACE')}</div>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ width: '100%', height: 32, fontSize: 12, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', gap: 6 }}
              onClick={() => onLaunchApp('sandbox-terminal', 'Sandbox Terminal', currentPath)}
            >
              <IconShieldCheck size={13} />
              <span>{t('Bu Klasörde Sandbox Aç', 'Open Sandbox Here')}</span>
            </button>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ width: '100%', height: 32, fontSize: 12, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', gap: 6 }}
              onClick={() => {
                void ipc.createSnapshot('files-ui', currentPath).then((res) => {
                  onStatusNotice(res.summary ?? t('Anlık görüntü oluşturuldu.', 'Snapshot created.'));
                });
              }}
            >
              <IconUndo size={13} />
              <span>{t('Klasör Yedeği (Snapshot)', 'Folder Snapshot')}</span>
            </button>
          </div>
        </aside>

        <div className="pkg-hub-main">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
              {parentPath && (
                <button
                  type="button"
                  className="audit-filter-btn"
                  style={{ height: 32, padding: '0 10px' }}
                  onClick={() => void loadDir(parentPath)}
                  title="Üst Klasör"
                >
                  <IconArrowLeft size={14} />
                </button>
              )}
              <span className="mono" style={{ fontSize: 13, fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {currentPath}
              </span>
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ height: 32, padding: '0 12px', fontSize: 12, display: 'inline-flex', alignItems: 'center', gap: 5 }}
                onClick={() => onLaunchApp('yazi', 'Yazi')}
              >
                <IconTerminal size={13} /> Yazi TUI
              </button>
              <button
                type="button"
                className="btn-white-pill"
                style={{ height: 32, padding: '0 12px', fontSize: 13, border: '1px solid #e2e8f0' }}
                onClick={onClose}
              >
                ×
              </button>
            </div>
          </div>

          <div className="pkg-scroll-body">
            {error ? (
              <div className="audit-empty-state" style={{ color: '#b91c1c' }}>{error}</div>
            ) : loading ? (
              <div className="audit-empty-state">{t('Klasör okunuyor...', 'Reading directory...')}</div>
            ) : entries.length === 0 ? (
              <div className="audit-empty-state">{t('Bu klasör boş.', 'This folder is empty.')}</div>
            ) : (
              <table className="audit-table">
                <thead>
                  <tr>
                    <th>{t('AD', 'NAME')}</th>
                    <th>{t('TÜR', 'TYPE')}</th>
                    <th>{t('BOYUT', 'SIZE')}</th>
                  </tr>
                </thead>
                <tbody>
                  {entries.map((entry) => (
                    <tr
                      key={entry.path}
                      style={{ cursor: 'pointer' }}
                      onClick={() => handleOpenEntry(entry)}
                    >
                      <td style={{ fontWeight: entry.is_dir ? 700 : 500 }}>
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                          {entry.is_dir ? <IconGrid size={14} /> : <IconFileText size={14} />}
                          <span>{entry.name}</span>
                        </span>
                      </td>
                      <td>
                        <span className="pkg-method-chip">
                          {entry.is_dir ? t('Klasör', 'Folder') : t('Dosya', 'File')}
                        </span>
                      </td>
                      <td style={{ color: '#64748b' }}>
                        {entry.is_dir ? '—' : formatBytes(entry.size_bytes)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>
      </section>
    </div>
  );
};
