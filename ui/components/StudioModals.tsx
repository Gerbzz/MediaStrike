import { useEffect } from 'react';
import {
  IconClose,
  MediaStrikeBrandMark,
  PwdsPublisherLogo,
} from './Icons';

interface ShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const SHORTCUT_GROUPS = [
  {
    title: 'Playback',
    items: [
      { key: 'Space / K', action: 'Play or pause' },
      { key: '← / J', action: 'Step back 5 seconds' },
      { key: '→ / L', action: 'Step forward 5 seconds' },
      { key: '.', action: 'Advance 1 video frame' },
      { key: 'S', action: 'Cycle speed preset' },
      { key: 'R', action: 'Cycle repeat mode' },
    ],
  },
  {
    title: 'Audio & Captions',
    items: [
      { key: 'M', action: 'Mute or unmute' },
      { key: '↑ / ↓', action: 'Volume ±5%' },
      { key: 'C', action: 'Toggle subtitles' },
      { key: 'Alt + ← / →', action: 'Previous / next track' },
    ],
  },
  {
    title: 'Review & Loop',
    items: [
      { key: '[', action: 'Set A–B loop start' },
      { key: ']', action: 'Set A–B loop end' },
      { key: '\\', action: 'Clear A–B loop' },
      { key: 'B', action: 'Bookmark playhead time' },
    ],
  },
  {
    title: 'Workspace',
    items: [
      { key: 'Ctrl+O', action: 'Open media files' },
      { key: 'Ctrl+B', action: 'Toggle folder browser' },
      { key: 'Ctrl+I', action: 'Open stream inspector' },
      { key: 'Ctrl+Q', action: 'Toggle session queue' },
      { key: 'F11', action: 'Toggle focus view' },
      { key: '?', action: 'Keyboard shortcuts' },
    ],
  },
];

export function ShortcutsModal({ open, onClose }: ShortcutsModalProps) {
  useEffect(() => {
    if (!open) return;
    const handler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="ms-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Keyboard shortcuts"
      onClick={onClose}
    >
      <div className="ms-modal" onClick={(e) => e.stopPropagation()}>
        <div className="ms-modal-header">
          <h3 className="ms-modal-title">Keyboard shortcuts</h3>
          <button
            type="button"
            className="ms-btn ms-btn-ghost ms-icon-btn"
            aria-label="Close keyboard shortcuts"
            onClick={onClose}
          >
            <IconClose size={15} />
          </button>
        </div>

        <div className="ms-shortcut-grid">
          {SHORTCUT_GROUPS.map((group) => (
            <div key={group.title} className="ms-shortcut-section">
              <h4>{group.title}</h4>
              <div className="ms-shortcut-list">
                {group.items.map((item) => (
                  <div key={item.key} className="ms-shortcut-row">
                    <span>{item.action}</span>
                    <kbd className="ms-kbd" style={{ marginRight: 0 }}>
                      {item.key}
                    </kbd>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

interface AboutModalProps {
  open: boolean;
  configDir: string;
  onClose: () => void;
}

export function AboutModal({ open, configDir, onClose }: AboutModalProps) {
  useEffect(() => {
    if (!open) return;
    const handler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="ms-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="About MediaStrike"
      onClick={onClose}
    >
      <div
        className="ms-modal"
        style={{ maxWidth: 420, alignItems: 'center', textAlign: 'center' }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ alignSelf: 'flex-end', marginBottom: -8 }}>
          <button
            type="button"
            className="ms-btn ms-btn-ghost ms-icon-btn"
            aria-label="Close about dialog"
            onClick={onClose}
          >
            <IconClose size={15} />
          </button>
        </div>

        <MediaStrikeBrandMark className="ms-empty-logo" />
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, alignItems: 'center' }}>
          <h3 className="ms-modal-title" style={{ fontSize: 18 }}>
            MediaStrike
          </h3>
          <span style={{ color: 'var(--ms-text-secondary)', fontSize: 12.5 }}>
            Local video & audio screening player · Version 0.2.0
          </span>
        </div>

        <div
          className="ms-card"
          style={{ width: '100%', textAlign: 'left', fontSize: 12 }}
        >
          <div className="ms-kv-grid">
            <span className="ms-kv-key">Architecture</span>
            <span className="ms-kv-val">Tauri 2 + Rust Core + Hardware Video</span>
            <span className="ms-kv-key">Config path</span>
            <span className="ms-kv-val" title={configDir}>
              {configDir}
            </span>
            <span className="ms-kv-key">License</span>
            <span className="ms-kv-val">MIT · Original Strike geometric mark</span>
          </div>
        </div>

        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 10,
            paddingTop: 4,
            color: 'var(--ms-text-secondary)',
            fontSize: 12,
          }}
        >
          <PwdsPublisherLogo height={20} />
          <span>Published by ProWebDevSolutions</span>
        </div>
      </div>
    </div>
  );
}
