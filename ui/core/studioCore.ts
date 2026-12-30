import { formatTime, type MediaTrackItem } from './playerCore.ts';

export const FREQUENCIES = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] as const;

export const EQ_PRESETS = {
  Flat:           [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Cinema:         [6, 5, 3, 0, -2, -1, 2, 4, 3, 1],
  'Bass Boost':   [7, 6, 5, 3, 1, 0, 0, 0, 0, 0],
  'Vocal Clarity':[-3, -2, -1, 0, 2, 4, 5, 3, 1, 0],
  Acoustic:       [2, 3, 2, 0, 1, 2, 1, 3, 4, 3],
  'Late Night':   [-6, -5, -3, -1, 1, 2, 2, 0, -3, -5],
} as const;

export interface Equalizer {
  enabled: boolean;
  preamp: number;
  gains: readonly number[];
}

export const FLAT_EQ: Equalizer = { enabled: false, preamp: 0, gains: EQ_PRESETS.Flat };

export function applyPreset(name: keyof typeof EQ_PRESETS): Equalizer {
  const gains = EQ_PRESETS[name];
  // Leave headroom for boosted bands.
  return { enabled: true, gains, preamp: 0 - Math.max(...gains) };
}

export const ASPECT_RATIOS = ['Auto', '16:9', '4:3', '21:9', 'Fill'] as const;
export interface VideoEffects {
  brightness: number;
  contrast: number;
  saturation: number;
  hue: number;
  aspect: typeof ASPECT_RATIOS[number];
  crop: number;
  flipH: boolean;
  flipV: boolean;
}

export const ORIGINAL_VIDEO: VideoEffects = {
  brightness: 100, contrast: 100, saturation: 100, hue: 0, aspect: 'Auto',
  crop: 0, flipH: false, flipV: false,
};

export function videoFilter(fx: VideoEffects) {
  return `brightness(${fx.brightness}%) contrast(${fx.contrast}%) saturate(${fx.saturation}%) hue-rotate(${fx.hue}deg)`;
}

export function aspectRatio(fx: VideoEffects, width: number, height: number) {
  if (fx.aspect === 'Auto' || fx.aspect === 'Fill') return width / height;
  const [w, h] = fx.aspect.split(':').map(Number);
  return w / h;
}

export function streamUrl(input: string): string | null {
  const raw = input.trim();
  if (!/^https?:\/\/[^/\s?#]/i.test(raw) || /[\s\\]/.test(raw)) return null;
  try {
    const url = new URL(raw);
    if (!url.hostname || url.username || url.password) return null;
    return url.href;
  } catch {
    return null;
  }
}

export function isHls(url: string) {
  return /\.m3u8(?:[?#]|$)/i.test(url);
}

export function clockLabel(seconds: number) {
  return formatTime(seconds).padStart(5, '0');
}

export type WatchHistory = { key: string; position: number; duration: number }[];
export const WATCH_KEY = 'mediastrike.watch.v1';

export function watchKey(item: MediaTrackItem) {
  if (item.mediaUrl.startsWith('blob:')) return JSON.stringify([item.path, item.sizeBytes, item.modified]);
  // Signed URLs may contain private tokens. Never write query strings to disk.
  return /^(https?:|\/)/i.test(item.path) ? item.path.split(/[?#]/)[0] : item.path;
}

function inProgress(position: number, duration: number) {
  return Number.isFinite(duration) && position > 0 && position < duration - Math.min(1, duration * 0.02);
}

export function updateWatchHistory(entries: WatchHistory, key: string, position: number, duration: number) {
  const next = entries.filter((entry) => entry.key !== key);
  if (inProgress(position, duration)) next.unshift({ key, position, duration });
  return next.slice(0, 100);
}

export function readWatchHistory(): WatchHistory {
  try {
    const entries = JSON.parse(localStorage.getItem(WATCH_KEY) ?? '[]');
    if (Array.isArray(entries)) {
      return entries.filter((entry) => typeof entry?.key === 'string' &&
        typeof entry.position === 'number' && inProgress(entry.position, entry.duration)).slice(0, 100);
    }
  } catch { /* Unavailable storage or invalid records. */ }
  return [];
}

export function saveWatchHistory(entries: WatchHistory) {
  try {
    localStorage.setItem(WATCH_KEY, JSON.stringify(entries));
  } catch { /* In-memory resume still works in private WebViews. */ }
}
