import {
  extractExtension,
  fileLabel,
  isAudioOnlyFilename,
  isMediaFilename,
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
  showLeftPanel: true,
  leftTab: 'browser',
  leftWidth: 280,
  showQueuePanel: true,
  rightWidth: 292,
  recentFiles: [],
  lastFolder: null,
};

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

export async function createTrackFromPath(filePath: string, sizeBytes?: number): Promise<MediaTrackItem> {
  const name = fileLabel(filePath);
  const ext = extractExtension(name).toUpperCase() || 'MEDIA';
  const mediaUrl = await toPlayableMediaUrl(filePath);
  return {
    id: nextTrackId(),
    path: filePath,
    name,
    extension: ext,
    audioOnly: isAudioOnlyFilename(name),
    mediaUrl,
    sizeBytes,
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
  };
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
        items: Array<{ index: number; path: string; name: string; extension: string; audioOnly: boolean }>;
        current: number | null;
        repeat: string;
      };
      initialSubtitle: {
        path: string;
        label: string;
        webvtt: string;
        cues: Array<{ startSecs: number; endSecs: number; text: string }>;
      } | null;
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

export async function pickLocalMediaFiles(): Promise<MediaTrackItem[] | null> {
  if (isTauriDesktop()) {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({
      multiple: true,
      title: 'Open local video or audio files',
      filters: [
        {
          name: 'Supported Media',
          extensions: [
            'mp4', 'm4v', 'mkv', 'avi', 'mov', 'webm', 'wmv', 'mpg', 'mpeg', 'ogv', 'ts', 'm2ts',
            'mp3', 'm4a', 'aac', 'wav', 'flac', 'ogg', 'opus', 'aiff',
          ],
        },
      ],
    });
    if (!selected) return null;
    const paths = Array.isArray(selected) ? selected : [selected];
    return Promise.all(paths.map((p) => createTrackFromPath(p)));
  }
  return null;
}

export async function pickAndScanLocalFolder(): Promise<{
  folderLabel: string;
  items: MediaTrackItem[];
} | null> {
  if (isTauriDesktop()) {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const { invoke } = await import('@tauri-apps/api/core');
    const folder = await open({
      directory: true,
      multiple: false,
      title: 'Choose media folder',
    });
    if (!folder || Array.isArray(folder)) return null;
    const entries = await invoke<
      Array<{ index: number; path: string; name: string; extension: string; audioOnly: boolean }>
    >('scan_folder', { folder });
    const items = await Promise.all(entries.map((entry) => createTrackFromPath(entry.path)));
    return { folderLabel: folder, items };
  }
  return null;
}

export async function probeTrackMetadata(track: MediaTrackItem): Promise<ProbedMediaInfo | null> {
  if (isTauriDesktop() && !track.path.startsWith('blob:')) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      return await invoke<ProbedMediaInfo>('probe_media', { path: track.path });
    } catch {
      return null;
    }
  }
  return null;
}

export async function pickExternalSubtitleDesktop(): Promise<SubtitleSource | null> {
  if (!isTauriDesktop()) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const { invoke } = await import('@tauri-apps/api/core');
  const selected = await open({
    multiple: false,
    title: 'Load subtitle file (.srt or .vtt)',
    filters: [{ name: 'Subtitles', extensions: ['srt', 'vtt'] }],
  });
  if (!selected || Array.isArray(selected)) return null;
  const loaded = await invoke<{
    path: string;
    label: string;
    webvtt: string;
    cues: Array<{ startSecs: number; endSecs: number; text: string }>;
  }>('load_subtitle_file', { path: selected });
  return {
    id: `ext-${Date.now()}`,
    label: loaded.label,
    kind: 'external',
    pathOrStream: loaded.path,
    cues: loaded.cues,
    webvtt: loaded.webvtt,
  };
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
  const loaded = await invoke<{
    path: string;
    label: string;
    webvtt: string;
    cues: Array<{ startSecs: number; endSecs: number; text: string }>;
  }>('extract_embedded_subtitle', { mediaPath, streamIndex });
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
  const subtitleFile =
    arr.find((f) => {
      const ext = extractExtension(f.name);
      return ext === 'srt' || ext === 'vtt';
    }) ?? null;
  return { mediaFiles, subtitleFile };
}
