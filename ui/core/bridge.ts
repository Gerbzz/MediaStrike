import {
  SUPPORTED_AUDIO_EXTENSIONS,
  SUPPORTED_VIDEO_EXTENSIONS,
  extractExtension,
  fileLabel,
  isAudioOnlyFilename,
  isMediaFilename,
  isSubtitleFilename,
  parseSubtitleContent,
  srtToWebVtt,
  type MediaTrackItem,
  type RepeatMode,
  type SubtitleSource,
} from './playerCore';

export interface ProbedMediaInfo {
  path: string;
  fileName: string;
  container: string;
  fileSizeBytes?: number;
  durationSecs?: number;
  bitrateKbps?: number;
  videoCodec?: string;
  width?: number;
  height?: number;
  fps?: number;
  audioCodec?: string;
  sampleRateHz?: number;
  channels?: number;
  audioOnly: boolean;
  embeddedSubtitles: Array<{
    streamIndex: number;
    codecName: string;
    language?: string;
    title?: string;
    label: string;
  }>;
}

export interface StudioSessionPrefs {
  volume: number;
  muted: boolean;
  speed: number;
  repeat: RepeatMode;
  showLeftPanel: boolean;
  leftTab: 'browser' | 'inspector';
  leftWidth: number;
  showQueuePanel: boolean;
  rightWidth: number;
  recentFiles: string[];
  lastFolder: string | null;
}

export const DEFAULT_PREFS: StudioSessionPrefs = {
  volume: 0.8,
  muted: false,
  speed: 1.0,
  repeat: 'off',
  showLeftPanel: false,
  leftTab: 'browser',
  leftWidth: 280,
  showQueuePanel: false,
  rightWidth: 344,
  recentFiles: [],
  lastFolder: null,
};

export interface QueueEntryDto {
  index: number;
  path: string;
  name: string;
  extension: string;
  audioOnly: boolean;
  sizeBytes?: number | null;
}

export interface QueueSnapshotDto {
  items: QueueEntryDto[];
  current: number | null;
  repeat: string;
  maxItems: number;
  warning: string | null;
}

interface LoadedSubtitleDto {
  path: string;
  label: string;
  webvtt: string;
  cues: Array<{ startSecs: number; endSecs: number; text: string }>;
}

const STORAGE_KEY = 'mediastrike.session.v2';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

export async function toPlayableMediaUrl(filePath: string): Promise<string> {
  if (
    filePath.startsWith('blob:') ||
    filePath.startsWith('http://') ||
    filePath.startsWith('https://') ||
    filePath.startsWith('data:') ||
    filePath.startsWith('/')
  ) {
    return filePath;
  }
  if (isTauriDesktop()) {
    const { convertFileSrc } = await import('@tauri-apps/api/core');
    return convertFileSrc(filePath);
  }
  return filePath;
}

let uidCounter = 1;
function nextTrackId(): string {
  uidCounter += 1;
  return `track-${Date.now()}-${uidCounter}`;
}

export async function createTrackFromPath(
  filePath: string,
  sizeBytes?: number,
): Promise<MediaTrackItem> {
  const remote = /^https?:\/\//i.test(filePath) ? new URL(filePath) : null;
  const path = remote?.pathname ?? (filePath.startsWith('/') && !isTauriDesktop() ? filePath.split(/[?#]/)[0] : filePath);
  let name = remote && path === '/' ? remote.hostname : fileLabel(path);
  if (remote || path !== filePath) {
    try { name = decodeURIComponent(name); } catch { /* Invalid percent encoding. */ }
  }
  const ext = remote && path === '/' ? 'HTTP' : extractExtension(name).toUpperCase() || 'MEDIA';
  const mediaUrl = await toPlayableMediaUrl(filePath);
  return {
    id: nextTrackId(),
    path: filePath,
    name,
    extension: ext,
    audioOnly: isAudioOnlyFilename(name),
    mediaUrl,
    sizeBytes: sizeBytes ?? undefined,
  };
}

export function createTrackFromBrowserFile(file: File): MediaTrackItem {
  const ext = extractExtension(file.name).toUpperCase() || 'MEDIA';
  const blobUrl = URL.createObjectURL(file);
  return {
    id: nextTrackId(),
    path: file.webkitRelativePath || file.name,
    name: file.name,
    extension: ext,
    audioOnly: isAudioOnlyFilename(file.name),
    mediaUrl: blobUrl,
    sizeBytes: file.size,
    modified: file.lastModified,
  };
}

export async function fetchMediaContentLength(url: string, signal?: AbortSignal): Promise<number | undefined> {
  if (!url || url.startsWith('blob:') || url.startsWith('data:')) {
    return undefined;
  }
  try {
    const resp = await fetch(url, { method: 'HEAD', signal });
    if (!resp.ok) return undefined;
    const lenHeader = resp.headers.get('content-length');
    if (!lenHeader) return undefined;
    const parsed = Number(lenHeader);
    return Number.isFinite(parsed) && parsed > 0 ? parsed : undefined;
  } catch {
    return undefined;
  }
}

export async function loadInitialDesktopState(): Promise<{
  tracks: MediaTrackItem[];
  currentIndex: number | null;
  focusView: boolean;
  initialSubtitle: SubtitleSource | null;
  initialSubtitleError: string | null;
  prefs: StudioSessionPrefs;
  configDir: string;
}> {
  if (isTauriDesktop()) {
    const { invoke } = await import('@tauri-apps/api/core');
    const state = await invoke<{
      queue: {
        items: QueueEntryDto[];
        current: number | null;
        repeat: string;
      };
      initialSubtitle: LoadedSubtitleDto | null;
      initialSubtitleError: string | null;
      focusView: boolean;
      prefs: StudioSessionPrefs;
      configDir: string;
    }>('get_launch_state');

    const tracks = await Promise.all(
      state.queue.items.map(async (item) => ({
        id: nextTrackId(),
        path: item.path,
        name: item.name,
        extension: item.extension,
        audioOnly: item.audioOnly,
        mediaUrl: await toPlayableMediaUrl(item.path),
        sizeBytes: item.sizeBytes ?? undefined,
      })),
    );

    const initialSubtitle: SubtitleSource | null = state.initialSubtitle
      ? {
          id: `ext-${Date.now()}`,
          label: state.initialSubtitle.label,
          kind: 'external',
          pathOrStream: state.initialSubtitle.path,
          cues: state.initialSubtitle.cues,
          webvtt: state.initialSubtitle.webvtt,
        }
      : null;

    return {
      tracks,
      currentIndex: state.queue.current,
      focusView: state.focusView,
      initialSubtitle,
      initialSubtitleError: state.initialSubtitleError,
      prefs: {
        ...DEFAULT_PREFS,
        ...state.prefs,
        leftTab: state.prefs.leftTab === 'inspector' ? 'inspector' : 'browser',
        repeat:
          state.prefs.repeat === 'all' || state.prefs.repeat === 'one'
            ? state.prefs.repeat
            : 'off',
      },
      configDir: state.configDir,
    };
  }

  let prefs = DEFAULT_PREFS;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<StudioSessionPrefs>;
      prefs = {
        ...DEFAULT_PREFS,
        ...parsed,
        volume: Math.min(1, Math.max(0, parsed.volume ?? DEFAULT_PREFS.volume)),
      };
    }
  } catch {
    // Ignore restricted storage environments.
  }

  return {
    tracks: [],
    currentIndex: null,
    focusView: false,
    initialSubtitle: null,
    initialSubtitleError: null,
    prefs,
    configDir: '%APPDATA%\\MediaStrike',
  };
}

export async function persistSessionPrefs(prefs: StudioSessionPrefs): Promise<void> {
  if (isTauriDesktop()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('save_session_prefs', { prefs });
    } catch {
      // Non-fatal preference save failure.
    }
    return;
  }
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota error.
  }
}

export async function setWindowTitle(title: string): Promise<void> {
  if (typeof document !== 'undefined') {
    document.title = title;
  }
  if (isTauriDesktop()) {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().setTitle(title);
    } catch {
      // Non-fatal window title failure.
    }
  }
}

export async function subscribeDesktopDragDrop(handlers: {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
}): Promise<() => void> {
  if (!isTauriDesktop()) {
    return () => {};
  }
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const unlisten = await getCurrentWindow().onDragDropEvent((event) => {
      if (event.payload.type === 'enter' || event.payload.type === 'over') {
        handlers.onEnter();
      } else if (event.payload.type === 'leave') {
        handlers.onLeave();
      } else if (event.payload.type === 'drop') {
        handlers.onLeave();
        handlers.onDrop(event.payload.paths);
      }
    });
    return unlisten;
  } catch {
    return () => {};
  }
}

export async function syncEnqueuePathsDesktop(
  paths: string[],
  playNew: boolean,
): Promise<QueueSnapshotDto | null> {
  if (!isTauriDesktop()) return null;
  const localPaths = paths.filter((p) => !p.startsWith('blob:'));
  if (localPaths.length === 0) return null;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<QueueSnapshotDto>('enqueue_paths', { paths: localPaths, playNew });
  } catch {
    return null;
  }
}

export async function syncOpenOrSelectPathDesktop(
  path: string,
): Promise<QueueSnapshotDto | null> {
  if (!isTauriDesktop() || path.startsWith('blob:') || path.startsWith('http')) return null;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<QueueSnapshotDto>('open_or_select_path', { path });
  } catch {
    return null;
  }
}

export async function syncQueueSelectDesktop(index: number): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_select', { index });
  } catch {
    // Non-fatal sync error.
  }
}

export async function syncQueueStepDesktop(
  direction: 'next' | 'prev' | 'finished',
): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_step', { direction });
  } catch {
    // Non-fatal sync error.
  }
}

export async function syncQueueRemoveDesktop(index: number): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_remove', { index });
  } catch {
    // Non-fatal sync error.
  }
}

export async function syncQueueMoveDesktop(from: number, to: number): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_move', { from, to });
  } catch {
    // Non-fatal sync error.
  }
}

export async function syncQueueClearDesktop(): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_clear');
  } catch {
    // Non-fatal sync error.
  }
}

export async function syncQueueCycleRepeatDesktop(): Promise<void> {
  if (!isTauriDesktop()) return;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('queue_cycle_repeat');
  } catch {
    // Non-fatal sync error.
  }
}

export async function pickLocalMediaFiles(): Promise<MediaTrackItem[] | null> {
  if (isTauriDesktop()) {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({
      multiple: true,
      title: 'Open local video or audio files',
      filters: [
        {
          name: 'Supported Media',
          extensions: [...SUPPORTED_VIDEO_EXTENSIONS, ...SUPPORTED_AUDIO_EXTENSIONS],
        },
      ],
    });
    if (!selected) return null;
    const paths = Array.isArray(selected) ? selected : [selected];
    return Promise.all(paths.map((p) => createTrackFromPath(p)));
  }
  return null;
}

export async function scanLocalFolderPath(folder: string): Promise<{
  folderLabel: string;
  items: MediaTrackItem[];
} | null> {
  if (!isTauriDesktop()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  const entries = await invoke<QueueEntryDto[]>('scan_folder', { folder });
  const items = await Promise.all(
    entries.map((entry) => createTrackFromPath(entry.path, entry.sizeBytes ?? undefined)),
  );
  return { folderLabel: folder, items };
}

export async function pickAndScanLocalFolder(): Promise<{
  folderLabel: string;
  items: MediaTrackItem[];
} | null> {
  if (isTauriDesktop()) {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const folder = await open({
      directory: true,
      multiple: false,
      title: 'Choose media folder',
    });
    if (!folder || Array.isArray(folder)) return null;
    return scanLocalFolderPath(folder);
  }
  return null;
}

export async function probeTrackMetadata(track: MediaTrackItem): Promise<ProbedMediaInfo | null> {
  if (isTauriDesktop() && !/^(blob:|https?:)/i.test(track.path)) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      return await invoke<ProbedMediaInfo>('probe_media', { path: track.path });
    } catch {
      return null;
    }
  }
  return null;
}

export async function loadSubtitleFromPathDesktop(path: string): Promise<SubtitleSource> {
  const { invoke } = await import('@tauri-apps/api/core');
  const loaded = await invoke<LoadedSubtitleDto>('load_subtitle_file', { path });
  return {
    id: `ext-${Date.now()}`,
    label: loaded.label,
    kind: 'external',
    pathOrStream: loaded.path,
    cues: loaded.cues,
    webvtt: loaded.webvtt,
  };
}

export async function pickExternalSubtitleDesktop(): Promise<SubtitleSource | null> {
  if (!isTauriDesktop()) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    multiple: false,
    title: 'Load subtitle file (.srt or .vtt)',
    filters: [{ name: 'Subtitles', extensions: ['srt', 'vtt'] }],
  });
  if (!selected || Array.isArray(selected)) return null;
  return loadSubtitleFromPathDesktop(selected);
}

export async function parseBrowserSubtitleFile(file: File): Promise<SubtitleSource> {
  const ext = extractExtension(file.name);
  if (ext !== 'srt' && ext !== 'vtt') {
    throw new Error('Only local .srt and .vtt subtitle files are supported');
  }
  if (file.size === 0) {
    throw new Error('Subtitle file is empty');
  }
  const text = await file.text();
  const cues = parseSubtitleContent(text, ext === 'vtt');
  return {
    id: `ext-${Date.now()}`,
    label: file.name,
    kind: 'external',
    pathOrStream: file.name,
    cues,
    webvtt: srtToWebVtt(cues, 0),
  };
}

export async function extractEmbeddedSubtitleDesktop(
  mediaPath: string,
  streamIndex: number,
  label: string,
): Promise<SubtitleSource> {
  const { invoke } = await import('@tauri-apps/api/core');
  const loaded = await invoke<LoadedSubtitleDto>('extract_embedded_subtitle', {
    mediaPath,
    streamIndex,
  });
  return {
    id: `emb-${streamIndex}`,
    label,
    kind: 'embedded',
    pathOrStream: String(streamIndex),
    cues: loaded.cues,
    webvtt: loaded.webvtt,
  };
}

export async function setDesktopFullscreen(enabled: boolean): Promise<void> {
  if (isTauriDesktop()) {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().setFullscreen(enabled);
      return;
    } catch {
      // Fall back to browser Fullscreen API below.
    }
  }
  try {
    if (enabled && !document.fullscreenElement) {
      await document.documentElement.requestFullscreen();
    } else if (!enabled && document.fullscreenElement) {
      await document.exitFullscreen();
    }
  } catch {
    // Headless / windowed focus-view fallback works even when OS fullscreen is blocked.
  }
}

export function filterSupportedBrowserFiles(files: FileList | File[]): {
  mediaFiles: File[];
  subtitleFile: File | null;
} {
  const arr = Array.from(files);
  const mediaFiles = arr.filter((f) => isMediaFilename(f.name));
  const subtitleFile = arr.find((f) => isSubtitleFilename(f.name)) ?? null;
  return { mediaFiles, subtitleFile };
}

export function partitionDroppedPaths(paths: readonly string[]): {
  mediaPaths: string[];
  subtitlePath: string | null;
} {
  const mediaPaths = paths.filter((p) => isMediaFilename(p));
  const subtitlePath = paths.find((p) => isSubtitleFilename(p)) ?? null;
  return { mediaPaths, subtitlePath };
}

export interface EngineInfo {
  crateName: string;
  portedModules: number;
  totalVlcFiles: number;
  pureRust: boolean;
  fourccSample: string;
}

export async function getVlcEngineInfo(): Promise<EngineInfo | null> {
  if (!isTauriDesktop()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<EngineInfo>('get_vlc_engine_info');
}
