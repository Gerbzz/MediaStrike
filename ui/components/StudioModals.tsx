import { isTauriDesktop, type EngineInfo } from '../core/bridge';
import { streamUrl } from '../core/studioCore';
import { useEffect, useId, useRef, useState } from 'react';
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
      { key: 'Shift+S', action: 'Save snapshot as PNG' },
    ],
  },
  {
    title: 'Workspace',
    items: [
      { key: 'Ctrl+O', action: 'Open media files' },
      { key: 'Ctrl+B', action: 'Toggle media library' },
      { key: 'Ctrl+N', action: 'Open network stream' },
      { key: 'Ctrl+K', action: 'Command menu' },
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
  engine: EngineInfo | null;
  onClose: () => void;
}

export function AboutModal({ open, configDir, engine, onClose }: AboutModalProps) {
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
            Video &amp; audio player · Version 0.2.0
          </span>
        </div>

        <div className="ms-modal-divider">
          <dl className="ms-kv-grid" style={{ gridTemplateColumns: '90px minmax(0, 1fr)' }}>
            <dt className="ms-kv-key">Runtime</dt>
            <dd className="ms-kv-val">{isTauriDesktop() ? 'Tauri 2 · WebView playback' : 'Browser playback'}</dd>
            <EngineStatus engine={engine} />
            <dt className="ms-kv-key">Config path</dt>
            <dd className="ms-kv-val" title={configDir}>
              {isTauriDesktop() ? configDir : "Browser storage"}
            </dd>
            <dt className="ms-kv-key">License</dt>
            <dd className="ms-kv-val">MIT · vlc-rust LGPL-2.1-or-later</dd>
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

export function EngineStatus({ engine }: { engine: EngineInfo | null }) {
  return (
    <>
      <dt>Engine</dt>
      <dd>{engine ? `${engine.crateName} · ${engine.pureRust ? 'Pure Rust' : 'Mixed'}` :
        isTauriDesktop() ? 'Bridge unavailable' : 'Desktop bridge unavailable in browser'}</dd>
      {engine && <>
        <dt>Sources ported</dt><dd>{engine.portedModules.toLocaleString('en-US')} / {engine.totalVlcFiles.toLocaleString('en-US')}</dd>
        <dt>FourCC test</dt><dd>{engine.fourccSample}</dd>
      </>}
    </>
  );
}

export function StudioDialog({ title, children, onClose }: {
  title: string; children: React.ReactNode; onClose: () => void;
}) {
  const id = useId();
  return (
    <ModalDialogShell titleId={id} open narrow onClose={onClose}>
      <div className="ms-modal-body">
        <div className="ms-modal-header">
          <h2 id={id}>{title}</h2>
          <button className="ms-tool" aria-label="Close dialog" onClick={onClose}><IconClose size={17} /></button>
        </div>
        {children}
      </div>
    </ModalDialogShell>
  );
}

export function NetworkStream({ onOpen, onClose }: { onOpen: (url: string) => void; onClose: () => void }) {
  const [input, setInput] = useState('');
  const [invalid, setInvalid] = useState(false);
  return (
    <StudioDialog title="Network stream" onClose={onClose}>
      <form onSubmit={(event) => {
        event.preventDefault();
        const url = streamUrl(input);
        if (url) onOpen(url);
        else setInvalid(true);
      }}>
        <label htmlFor="stream-url">Media URL</label>
        <input id="stream-url" placeholder="https://example.com/live.m3u8" autoComplete="off" autoFocus
          aria-invalid={invalid} value={input} onChange={(e) => { setInput(e.target.value); setInvalid(false); }} />
        {invalid ? <p role="alert">Enter a valid HTTP or HTTPS address without a username or password.</p> :
          <p>Open a direct link to an HLS playlist, MP4, WebM or audio file.</p>}
        <button className="ms-btn ms-btn-primary" type="submit">Open stream</button>
      </form>
    </StudioDialog>
  );
}
