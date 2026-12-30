/**
 * MediaStrike pure TypeScript playback, session queue, subtitle, and shortcut core.
 * Mirrors `crates/mediastrike-core` 1:1 so Tauri desktop IPC and standalone/test execution
 * share identical deterministic state rules.
 */

export const MAX_QUEUE_ITEMS = 1000;
export const PLAYBACK_SPEEDS = [0.5, 1.0, 1.5, 2.0] as const;
export const STUDIO_SPEEDS = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] as const;

export const SUPPORTED_VIDEO_EXTENSIONS = [
  'mp4', 'm4v', 'mkv', 'mov', 'webm', 'ogv',
] as const;

export const SUPPORTED_AUDIO_EXTENSIONS = [
  'mp3', 'm4a', 'aac', 'wav', 'flac', 'ogg', 'opus',
] as const;

export type RepeatMode = 'off' | 'all' | 'one';

export interface MediaTrackItem {
  id: string;
  path: string;
  name: string;
  extension: string;
  audioOnly: boolean;
  mediaUrl: string;
  sizeBytes?: number;
  durationSecs?: number;
  modified?: number;
}

export interface SubtitleCue {
  startSecs: number;
  endSecs: number;
  text: string;
}

export interface SubtitleSource {
  id: string;
  label: string;
  kind: 'external' | 'embedded';
  pathOrStream: string;
  cues: SubtitleCue[];
  webvtt: string;
}

export interface AbLoopRange {
  pointA: number | null;
  pointB: number | null;
}

export interface TimeBookmark {
  id: string;
  timeSecs: number;
  label: string;
}

export function extractExtension(nameOrPath: string): string {
  const base = fileLabel(nameOrPath);
  const dot = base.lastIndexOf('.');
  if (dot <= 0 || dot === base.length - 1) return '';
  return base.slice(dot + 1).toLowerCase();
}

export function fileLabel(pathOrName: string): string {
  const normalized = pathOrName.replace(/\\/g, '/');
  const parts = normalized.split('/').filter(Boolean);
  return parts.length > 0 ? parts[parts.length - 1] : pathOrName;
}

export function isMediaFilename(nameOrPath: string): boolean {
  const ext = extractExtension(nameOrPath);
  return (
    (SUPPORTED_VIDEO_EXTENSIONS as readonly string[]).includes(ext) ||
    (SUPPORTED_AUDIO_EXTENSIONS as readonly string[]).includes(ext)
  );
}

export function isAudioOnlyFilename(nameOrPath: string): boolean {
  const ext = extractExtension(nameOrPath);
  return (SUPPORTED_AUDIO_EXTENSIONS as readonly string[]).includes(ext);
}

export function isSubtitleFilename(nameOrPath: string): boolean {
  const ext = extractExtension(nameOrPath);
  return ext === 'srt' || ext === 'vtt';
}

export function nextRepeatMode(mode: RepeatMode): RepeatMode {
  if (mode === 'off') return 'all';
  if (mode === 'all') return 'one';
  return 'off';
}

export function repeatModeLabel(mode: RepeatMode): string {
  if (mode === 'all') return 'Repeat all';
  if (mode === 'one') return 'Repeat one';
  return 'Repeat off';
}

export function nextSpeed(rate: number): number {
  const idx = STUDIO_SPEEDS.findIndex((candidate) => Math.abs(candidate - rate) < 0.001);
  if (idx !== -1) {
    return STUDIO_SPEEDS[(idx + 1) % STUDIO_SPEEDS.length];
  }
  const higher = STUDIO_SPEEDS.find((candidate) => candidate > rate + 0.001);
  return higher ?? STUDIO_SPEEDS[0];
}

export function formatSpeedLabel(rate: number): string {
  return `${rate.toFixed(2).replace(/\.00$/, '.0').replace(/(\.\d)0$/, '$1')}×`;
}

export function validateRate(rate: number): number {
  if (!Number.isFinite(rate) || rate < 0.5 || rate > 2.0) {
    throw new Error('Playback speed must be between 0.5× and 2×');
  }
  return rate;
}

export function formatTime(seconds: number): string {
  const clamped = Math.max(0, Number.isFinite(seconds) ? Math.floor(seconds) : 0);
  const minutes = Math.floor(clamped / 60);
  const secs = clamped % 60;
  if (minutes >= 60) {
    const hours = Math.floor(minutes / 60);
    const remMins = minutes % 60;
    return `${hours}:${String(remMins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }
  return `${minutes}:${String(secs).padStart(2, '0')}`;
}

export function formatTimePrecise(seconds: number): string {
  const clamped = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const tenths = Math.floor(clamped * 10) % 10;
  return `${formatTime(clamped)}.${tenths}`;
}

export function formatBytes(bytes?: number): string {
  if (bytes === undefined || !Number.isFinite(bytes) || bytes < 0) return '—';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export class SessionQueue {
  private entries: MediaTrackItem[] = [];
  private activeIndex: number | null = null;
  private repeatMode: RepeatMode = 'off';

  items(): readonly MediaTrackItem[] {
    return this.entries;
  }

  current(): number | null {
    return this.activeIndex;
  }

  currentItem(): MediaTrackItem | null {
    return this.activeIndex !== null ? this.entries[this.activeIndex] ?? null : null;
  }

  repeat(): RepeatMode {
    return this.repeatMode;
  }

  setRepeat(mode: RepeatMode): void {
    this.repeatMode = mode;
  }

  cycleRepeat(): RepeatMode {
    this.repeatMode = nextRepeatMode(this.repeatMode);
    return this.repeatMode;
  }

  enqueue(items: MediaTrackItem[]): { firstAdded: number | null; truncated: boolean } {
    const first = this.entries.length;
    const available = MAX_QUEUE_ITEMS - first;
    if (available <= 0 || items.length === 0) {
      return { firstAdded: null, truncated: items.length > 0 };
    }
    const slice = items.slice(0, available);
    this.entries.push(...slice);
    return {
      firstAdded: slice.length > 0 ? first : null,
      truncated: slice.length < items.length,
    };
  }

  select(index: number): boolean {
    if (index < 0 || index >= this.entries.length) return false;
    this.activeIndex = index;
    return true;
  }

  nextIndex(): number | null {
    if (this.entries.length === 0) return null;
    if (this.activeIndex === null) return 0;
    if (this.activeIndex + 1 < this.entries.length) return this.activeIndex + 1;
    if (this.repeatMode === 'all') return 0;
    return null;
  }

  previousIndex(): number | null {
    if (this.entries.length === 0 || this.activeIndex === null) return null;
    if (this.activeIndex > 0) return this.activeIndex - 1;
    if (this.repeatMode === 'all') return this.entries.length - 1;
    return null;
  }

  finishedIndex(): number | null {
    if (this.repeatMode === 'one') return this.activeIndex;
    return this.nextIndex();
  }

  remove(index: number): MediaTrackItem | null {
    if (index < 0 || index >= this.entries.length) return null;
    const [removed] = this.entries.splice(index, 1);
    if (this.entries.length === 0) {
      this.activeIndex = null;
    } else if (this.activeIndex !== null) {
      if (index < this.activeIndex) {
        this.activeIndex -= 1;
      } else if (index === this.activeIndex && this.activeIndex >= this.entries.length) {
        this.activeIndex = this.entries.length - 1;
      }
    }
    return removed ?? null;
  }

  move(from: number, to: number): boolean {
    if (
      from < 0 ||
      to < 0 ||
      from >= this.entries.length ||
      to >= this.entries.length
    ) {
      return false;
    }
    if (from === to) return true;
    const [moved] = this.entries.splice(from, 1);
    this.entries.splice(to, 0, moved);
    if (this.activeIndex !== null) {
      if (this.activeIndex === from) {
        this.activeIndex = to;
      } else if (from < this.activeIndex && this.activeIndex <= to) {
        this.activeIndex -= 1;
      } else if (to <= this.activeIndex && this.activeIndex < from) {
        this.activeIndex += 1;
      }
    }
    return true;
  }

  clear(): void {
    this.entries = [];
    this.activeIndex = null;
  }

  clone(): SessionQueue {
    const copy = new SessionQueue();
    copy.entries = [...this.entries];
    copy.activeIndex = this.activeIndex;
    copy.repeatMode = this.repeatMode;
    return copy;
  }
}

export function parseTimestampSecs(raw: string): number | null {
  const token = raw.trim().split(/\s+/)[0];
  if (!token) return null;
  const normalized = token.replace(',', '.');
  const parts = normalized.split(':');
  if (parts.length === 3) {
    const h = Number(parts[0]);
    const m = Number(parts[1]);
    const s = Number(parts[2]);
    if (!Number.isFinite(h) || !Number.isFinite(m) || !Number.isFinite(s) || m >= 60 || s >= 60 || h < 0 || m < 0 || s < 0) {
      return null;
    }
    return h * 3600 + m * 60 + s;
  }
  if (parts.length === 2) {
    const m = Number(parts[0]);
    const s = Number(parts[1]);
    if (!Number.isFinite(m) || !Number.isFinite(s) || s >= 60 || m < 0 || s < 0) {
      return null;
    }
    return m * 60 + s;
  }
  return null;
}

function stripInlineTags(line: string): string {
  return line.replace(/<[^>]*>/g, '').trim();
}

export function parseSubtitleContent(raw: string, isVtt: boolean): SubtitleCue[] {
  const cleaned = raw.replace(/^\uFEFF/, '').replace(/\r\n/g, '\n');
  if (!cleaned.trim()) {
    throw new Error('Subtitle file is empty');
  }
  if (isVtt && !cleaned.trimStart().startsWith('WEBVTT')) {
    throw new Error('Subtitle loading failed: WebVTT file must start with WEBVTT');
  }

  const cues: SubtitleCue[] = [];
  for (const block of cleaned.split(/\n{2,}/)) {
    const lines = block
      .split('\n')
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
    if (lines.length === 0) continue;
    if (
      lines[0].startsWith('WEBVTT') ||
      lines[0].startsWith('NOTE') ||
      lines[0].startsWith('STYLE')
    ) {
      continue;
    }
    const timingIdx = lines.findIndex((line) => line.includes('-->'));
    if (timingIdx === -1) continue;
    const arrowParts = lines[timingIdx].split('-->');
    if (arrowParts.length !== 2) {
      throw new Error('Subtitle loading failed: malformed timing line');
    }
    const startSecs = parseTimestampSecs(arrowParts[0]);
    const endSecs = parseTimestampSecs(arrowParts[1]);
    if (startSecs === null || endSecs === null) {
      throw new Error('Subtitle loading failed: invalid cue timestamp');
    }
    if (endSecs < startSecs) {
      throw new Error('Subtitle loading failed: cue end precedes start');
    }
    const textLines = lines
      .slice(timingIdx + 1)
      .map(stripInlineTags)
      .filter((l) => l.length > 0);
    if (textLines.length > 0) {
      cues.push({
        startSecs,
        endSecs,
        text: textLines.join('\n'),
      });
    }
  }

  if (cues.length === 0) {
    throw new Error('Subtitle loading failed: no valid subtitle cues found');
  }
  return cues;
}

export function formatVttTimestamp(seconds: number): string {
  const clamped = Math.max(0, seconds);
  const totalMs = Math.round(clamped * 1000);
  const ms = totalMs % 1000;
  const totalSecs = Math.floor(totalMs / 1000);
  const secs = totalSecs % 60;
  const totalMins = Math.floor(totalSecs / 60);
  const mins = totalMins % 60;
  const hours = Math.floor(totalMins / 60);
  return `${String(hours).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(ms).padStart(3, '0')}`;
}

export function srtToWebVtt(cues: readonly SubtitleCue[], offsetSecs = 0): string {
  const chunks = ['WEBVTT', ''];
  cues.forEach((cue, i) => {
    const start = Math.max(0, cue.startSecs + offsetSecs);
    const end = Math.max(start, cue.endSecs + offsetSecs);
    chunks.push(
      `${i + 1}\n${formatVttTimestamp(start)} --> ${formatVttTimestamp(end)}\n${cue.text}\n`,
    );
  });
  return chunks.join('\n');
}

export function activeCuesAt(
  cues: readonly SubtitleCue[],
  positionSecs: number,
  offsetSecs = 0,
): string[] {
  const shifted = positionSecs - offsetSecs;
  return cues
    .filter((cue) => shifted >= cue.startSecs && shifted <= cue.endSecs)
    .map((cue) => cue.text);
}

export function updateAbLoopA(loop: AbLoopRange, seconds: number): AbLoopRange {
  const clamped = Math.max(0, seconds);
  const nextB = loop.pointB !== null && loop.pointB > clamped + 0.05 ? loop.pointB : null;
  return { pointA: clamped, pointB: nextB };
}

export function updateAbLoopB(loop: AbLoopRange, seconds: number): AbLoopRange {
  const clamped = Math.max(0, seconds);
  const baseA = loop.pointA ?? 0;
  if (clamped <= baseA + 0.05) {
    return { pointA: baseA, pointB: null };
  }
  return { pointA: baseA, pointB: clamped };
}

export function abLoopWrapTarget(loop: AbLoopRange, positionSecs: number): number | null {
  if (
    loop.pointA !== null &&
    loop.pointB !== null &&
    loop.pointB > loop.pointA &&
    positionSecs >= loop.pointB
  ) {
    return loop.pointA;
  }
  return null;
}

const RANGE_SLIDER_KEYS = new Set([
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'ArrowDown',
  'Home',
  'End',
  'PageUp',
  'PageDown',
]);

export function shouldSuppressPlayerShortcuts(
  activeElementTag: string | null,
  isContentEditable = false,
  inputType?: string | null,
  key?: string | null,
): boolean {
  if (isContentEditable) return true;
  if (!activeElementTag) return false;
  const upper = activeElementTag.toUpperCase();
  if (upper === 'INPUT' && inputType?.toLowerCase() === 'range') {
    return key ? RANGE_SLIDER_KEYS.has(key) : true;
  }
  return upper === 'INPUT' || upper === 'TEXTAREA' || upper === 'SELECT';
}
