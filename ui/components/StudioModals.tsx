import { useEffect, useId, useRef } from 'react';
import {
  IconClose,
  MediaStrikeBrandMark,
  PwdsPublisherLogo,
} from './Icons';

interface ModalShellProps {
  open: boolean;
  onClose: () => void;
  titleId: string;
  narrow?: boolean;
  children: React.ReactNode;
}

function ModalDialogShell({ open, onClose, titleId, narrow, children }: ModalShellProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const pressedOutsideRef = useRef(false);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [open]);

  const isOutsideRect = (clientX: number, clientY: number, dialog: HTMLDialogElement) => {
    const r = dialog.getBoundingClientRect();
    return clientX < r.left || clientX > r.right || clientY < r.top || clientY > r.bottom;
  };

  return (
    <dialog
      ref={dialogRef}
      className={`ms-dialog ${narrow ? 'ms-dialog-narrow' : ''}`}
      aria-labelledby={titleId}
      {...({ closedby: 'any' } as Record<string, string>)}
      onClose={() => {
        if (open) onClose();
      }}
      onPointerDown={(e) => {
        const dialog = dialogRef.current;
        if (!dialog) return;
        pressedOutsideRef.current = isOutsideRect(e.clientX, e.clientY, dialog);
      }}
      onPointerUp={(e) => {
        const dialog = dialogRef.current;
        if (!dialog) return;
        if (pressedOutsideRef.current && isOutsideRect(e.clientX, e.clientY, dialog)) {
          dialog.close();
        }
        pressedOutsideRef.current = false;
      }}
    >
      {open ? children : null}
    </dialog>
  );
}

interface ShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const SHORTCUT_GROUPS = [
  {
    title: 'Playback',
    items: [
      { key: 'Space / K', action: 'Play or pause' },
      { key: 'Left / J', action: 'Step back 5 seconds' },
      { key: 'Right / L', action: 'Step forward 5 seconds' },
      { key: ', / .', action: 'Step back / forward 1 frame' },
      { key: 'S', action: 'Cycle speed preset' },
      { key: 'R', action: 'Cycle repeat mode' },
    ],
  },
  {
    title: 'Audio & Captions',
    items: [
      { key: 'M', action: 'Mute or unmute' },
      { key: 'Up / Down', action: 'Volume ±5%' },
      { key: 'C', action: 'Toggle captions' },
      { key: 'Alt+Left / Right', action: 'Previous / next track' },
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
      { key: 'Ctrl+I', action: 'Toggle stream inspector' },
      { key: 'Ctrl+Q', action: 'Toggle session queue' },
      { key: 'F11', action: 'Toggle focus view' },
      { key: '?', action: 'Keyboard shortcuts' },
    ],
  },
];

export function ShortcutsModal({ open, onClose }: ShortcutsModalProps) {
  const titleId = useId();

  return (
    <ModalDialogShell open={open} onClose={onClose} titleId={titleId}>
      <div className="ms-modal-body">
        <div className="ms-modal-header">
          <h2 id={titleId} className="ms-modal-title">
            Keyboard shortcuts
          </h2>
          <button
            type="button"
            autoFocus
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
              <h3>{group.title}</h3>
              <div className="ms-shortcut-list">
                {group.items.map((item) => (
                  <div key={item.key} className="ms-shortcut-row">
                    <span>{item.action}</span>
                    <kbd className="ms-kbd">{item.key}</kbd>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </ModalDialogShell>
  );
}

interface AboutModalProps {
  open: boolean;
  configDir: string;
  onClose: () => void;
}

export function AboutModal({ open, configDir, onClose }: AboutModalProps) {
  const titleId = useId();

  return (
    <ModalDialogShell open={open} onClose={onClose} titleId={titleId} narrow>
      <div className="ms-modal-body ms-modal-body-centered">
        <div className="ms-modal-header" style={{ justifyContent: 'flex-end', marginBottom: -8 }}>
          <button
            type="button"
            autoFocus
            className="ms-btn ms-btn-ghost ms-icon-btn"
            aria-label="Close about dialog"
            onClick={onClose}
          >
            <IconClose size={15} />
          </button>
        </div>

        <MediaStrikeBrandMark className="ms-empty-logo" />
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, alignItems: 'center' }}>
          <h2 id={titleId} className="ms-modal-title" style={{ fontSize: 18 }}>
            MediaStrike
          </h2>
          <span style={{ color: 'var(--ms-text-secondary)', fontSize: 12.5 }}>
            Local video &amp; audio screening player · Version 0.2.0
          </span>
        </div>

        <div className="ms-modal-divider">
          <dl className="ms-kv-grid" style={{ gridTemplateColumns: '90px minmax(0, 1fr)' }}>
            <dt className="ms-kv-key">Runtime</dt>
            <dd className="ms-kv-val">Tauri 2 · Rust Core · WebView2</dd>
            <dt className="ms-kv-key">Config path</dt>
            <dd className="ms-kv-val" title={configDir}>
              {configDir}
            </dd>
            <dt className="ms-kv-key">License</dt>
            <dd className="ms-kv-val">MIT · PWDS Strike geometric mark</dd>
          </dl>
        </div>

        <div className="ms-publisher-row">
          <PwdsPublisherLogo height={20} />
          <span>Published by ProWebDevSolutions</span>
        </div>
      </div>
    </ModalDialogShell>
  );
}
