import { fileLabel, type MediaTrackItem } from '../core/playerCore';
import {
  IconEffects, IconFilePlus, IconGrid, IconInfo, IconInspector, IconKeyboard, IconMenu,
  IconMoon, IconNetwork, IconSettings, IconSnapshot, IconStage, IconSubtitles, IconSun,
  MediaStrikeBrandMark, ToolButton,
} from './Icons';
import { NetworkStream, StudioDialog } from './StudioModals';
import type { EffectsTab } from './EffectsDrawer';

export type StudioModal = 'commands' | 'network' | 'settings' | null;

interface Props {
  library: boolean;
  inspector: boolean;
  effects: EffectsTab | null;
  modal: StudioModal;
  onModal: (modal: StudioModal) => void;
  dark: boolean;
  shortcuts: boolean;
  about: boolean;
  resume: boolean;
  canCapture: boolean;
  onResume: (resume: boolean) => void;
  onTheme: () => void;
  onStage: () => void;
  onLibrary: () => void;
  onEffects: (tab: EffectsTab) => void;
  onInspector: () => void;
  onShortcuts: () => void;
  onAbout: () => void;
  onSnapshot: () => void;
  onOpen: () => void;
  onFolder: () => void;
  onStream: (url: string) => void;
  recent: readonly MediaTrackItem[];
  onPlay: (item: MediaTrackItem) => void;
}

export function StudioChrome(props: Props) {
  const { library, inspector, effects, modal, onModal, dark, onTheme } = props;
  const themeLabel = dark ? 'Switch to light theme' : 'Switch to dark theme';
  const commands = [
    ['Open files', 'Ctrl+O', props.onOpen],
    ['Open folder', '', props.onFolder],
    ['Network stream', 'Ctrl+N', () => onModal('network')],
    ['Media library', 'Ctrl+B', props.onLibrary],
    ['Media inspector', 'Ctrl+I', props.onInspector],
    ['Audio EQ and video effects', '', () => props.onEffects('audio')],
    ['Subtitles & sync', '', () => props.onEffects('subtitles')],
    ['Settings', '', () => onModal('settings')],
    ['Keyboard shortcuts', '?', props.onShortcuts],
    ['About MediaStrike', '', props.onAbout],
  ] as const;
  const close = () => onModal(null);
  return (
    <>
      <header className="ms-topbar">
        <div className="ms-brand"><MediaStrikeBrandMark /><span>MediaStrike</span></div>
        <ToolButton label="Command menu" tip="Command menu (Ctrl+K)" onClick={() => onModal('commands')}><IconMenu /></ToolButton>
        <button className="ms-open" onClick={props.onOpen} title="Open files (Ctrl+O)"><IconFilePlus size={17} />Open media</button>
        <div className="ms-spacer" />
        <ToolButton label="Snapshot" tip="Save frame as PNG (Shift+S)" disabled={!props.canCapture} onClick={props.onSnapshot}><IconSnapshot /></ToolButton>
        <button className="ms-inspector-btn" aria-pressed={inspector} aria-label="Media inspector" onClick={props.onInspector}
          title="Media inspector (Ctrl+I)"><IconInspector size={17} /><span>Inspector</span></button>
        <ToolButton label={themeLabel} onClick={onTheme}>{dark ? <IconSun /> : <IconMoon />}</ToolButton>
      </header>
      <nav className="ms-rail" aria-label="Studio navigation">
        <ToolButton label="Now playing" active={!library && !effects && !inspector && !modal && !props.about && !props.shortcuts} onClick={props.onStage}><IconStage /></ToolButton>
        <ToolButton label="Media library" tip="Media library (Ctrl+B)" active={library} onClick={props.onLibrary}><IconGrid /></ToolButton>
        <ToolButton label="Network stream" tip="Network stream (Ctrl+N)" active={modal === 'network'} onClick={() => onModal('network')}><IconNetwork /></ToolButton>
        <hr />
        <ToolButton label="Audio EQ & video effects" active={effects === 'audio' || effects === 'video'} onClick={() => props.onEffects('audio')}><IconEffects /></ToolButton>
        <ToolButton label="Subtitles & sync" active={effects === 'subtitles'} onClick={() => props.onEffects('subtitles')}><IconSubtitles size={21} /></ToolButton>
        <div className="ms-spacer" />
        <ToolButton label="Keyboard shortcuts" active={props.shortcuts} tip="Keyboard shortcuts (?)" onClick={props.onShortcuts}><IconKeyboard size={20} /></ToolButton>
        <ToolButton label="About MediaStrike" active={props.about} onClick={props.onAbout}><IconInfo size={19} /></ToolButton>
        <ToolButton label="Settings" active={modal === 'settings'} onClick={() => onModal('settings')}><IconSettings /></ToolButton>
      </nav>
      {modal === 'commands' && <StudioDialog title="Command menu" onClose={close}>
        <div className="ms-command-list">
          {commands.map(([label, key, run]) => (
            <button key={label} onClick={() => { close(); run(); }}>{label}{key && <kbd>{key}</kbd>}</button>
          ))}
          {!!props.recent.length && <h3>Open recent</h3>}
          {props.recent.map((item) =>
            <button key={item.id} onClick={() => { close(); props.onPlay(item); }}>{fileLabel(item.name)}</button>)}
        </div>
      </StudioDialog>}
      {modal === 'settings' && <StudioDialog title="Settings" onClose={close}>
        <div className="ms-select-row">Appearance
          <button className="ms-btn" onClick={onTheme}>{dark ? <IconSun /> : <IconMoon />}{dark ? 'Use light theme' : 'Use dark theme'}</button>
        </div>
        <label className="ms-select-row">Resume unfinished media
          <input type="checkbox" checked={props.resume} onChange={(e) => props.onResume(e.target.checked)} />
        </label>
        <button className="ms-btn" onClick={() => { close(); props.onShortcuts(); }}>Keyboard shortcuts</button>
      </StudioDialog>}
      {modal === 'network' && <NetworkStream onClose={close} onOpen={(url) => { close(); props.onStream(url); }} />}
    </>
  );
}
