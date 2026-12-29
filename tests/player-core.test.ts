import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  MAX_QUEUE_ITEMS,
  SessionQueue,
  abLoopWrapTarget,
  activeCuesAt,
  extractExtension,
  fileLabel,
  formatBytes,
  formatTime,
  formatTimePrecise,
  isAudioOnlyFilename,
  isMediaFilename,
  isSubtitleFilename,
  nextSpeed,
  parseSubtitleContent,
  repeatModeLabel,
  shouldSuppressPlayerShortcuts,
  srtToWebVtt,
  updateAbLoopA,
  updateAbLoopB,
  validateRate,
  type MediaTrackItem,
} from '../ui/core/playerCore.ts';
import { computeVirtualSlice } from '../ui/core/useVirtualWindow.ts';

function makeTrack(name: string): MediaTrackItem {
  return {
    id: `id-${name}-${Math.random()}`,
    path: `C:\\Media\\${name}`,
    name,
    extension: name.split('.').pop()?.toUpperCase() ?? 'MP4',
    audioOnly: isAudioOnlyFilename(name),
    mediaUrl: `file:///C:/Media/${name}`,
  };
}

describe('SessionQueue parity & studio queue operations', () => {
  it('keeps selection unset until a track is explicitly opened', () => {
    const queue = new SessionQueue();
    const res = queue.enqueue([makeTrack('a.mp4'), makeTrack('b.mp4')]);
    assert.equal(res.firstAdded, 0);
    assert.equal(res.truncated, false);
    assert.equal(queue.current(), null);
    assert.equal(queue.nextIndex(), 0);
    assert.equal(queue.select(4), false);
    assert.equal(queue.current(), null);
    assert.equal(queue.select(0), true);
    assert.equal(queue.nextIndex(), 1);
    assert.equal(queue.previousIndex(), null);
    assert.equal(queue.select(1), true);
    assert.equal(queue.nextIndex(), null);
    assert.equal(queue.previousIndex(), 0);
  });

  it('distinguishes manual skip from end-of-stream across repeat modes', () => {
    const queue = new SessionQueue();
    queue.enqueue([makeTrack('a.mp4'), makeTrack('b.mp4')]);
    queue.select(1);
    assert.equal(queue.finishedIndex(), null);

    assert.equal(queue.cycleRepeat(), 'all');
    assert.equal(queue.nextIndex(), 0);
    assert.equal(queue.finishedIndex(), 0);

    assert.equal(queue.cycleRepeat(), 'one');
    assert.equal(queue.nextIndex(), null);
    assert.equal(queue.finishedIndex(), 1);

    assert.equal(queue.cycleRepeat(), 'off');
    assert.equal(queue.finishedIndex(), null);
  });

  it('enforces the 1,000-item session queue bound cleanly', () => {
    const queue = new SessionQueue();
    const many = Array.from({ length: MAX_QUEUE_ITEMS + 5 }, (_, i) =>
      makeTrack(`clip-${i}.mp4`),
    );
    const res = queue.enqueue(many);
    assert.equal(res.firstAdded, 0);
    assert.equal(res.truncated, true);
    assert.equal(queue.items().length, MAX_QUEUE_ITEMS);
    const extra = queue.enqueue([makeTrack('overflow.mp4')]);
    assert.equal(extra.firstAdded, null);
    assert.equal(extra.truncated, true);
  });

  it('preserves active track identity through reorder and removal', () => {
    const queue = new SessionQueue();
    queue.enqueue([makeTrack('one.mp4'), makeTrack('two.mp4'), makeTrack('three.mp4')]);
    queue.select(1); // two.mp4
    assert.equal(queue.move(0, 2), true);
    assert.equal(queue.current(), 0);
    assert.equal(queue.currentItem()?.name, 'two.mp4');

    const removed = queue.remove(1);
    assert.equal(removed?.name, 'three.mp4');
    assert.equal(queue.current(), 0);
    assert.equal(queue.currentItem()?.name, 'two.mp4');

    queue.clear();
    assert.equal(queue.items().length, 0);
    assert.equal(queue.current(), null);
  });
});

describe('SRT & WebVTT subtitle parser and sync offset', () => {
  it('parses SRT cues, strips inline markup, converts to WebVTT, and applies sync offset', () => {
    const srt = [
      '1',
      '00:00:01,250 --> 00:00:04,500',
      '<i>Mirage</i> A-site window smoke',
      '',
      '2',
      '00:00:05,000 --> 00:00:07,200',
      'Jump-throw from spawn',
      '',
    ].join('\r\n');

    const cues = parseSubtitleContent(srt, false);
    assert.equal(cues.length, 2);
    assert.equal(cues[0].text, 'Mirage A-site window smoke');
    assert.deepEqual(activeCuesAt(cues, 2.0, 0), ['Mirage A-site window smoke']);
    assert.deepEqual(activeCuesAt(cues, 0.9, 0), []);
    // With -0.5s offset (captions appear 0.5s earlier):
    assert.deepEqual(activeCuesAt(cues, 0.9, -0.5), ['Mirage A-site window smoke']);

    const vtt = srtToWebVtt(cues, 0.25);
    assert.ok(vtt.startsWith('WEBVTT'));
    const roundTrip = parseSubtitleContent(vtt, true);
    assert.equal(roundTrip.length, 2);
    assert.ok(Math.abs(roundTrip[0].startSecs - 1.5) < 0.01);
  });

  it('rejects empty or malformed SRT and headerless WebVTT files', () => {
    assert.throws(() => parseSubtitleContent('   ', false), /empty/i);
    assert.throws(() => parseSubtitleContent('not a subtitle file', false), /Subtitle loading failed/);
    assert.throws(
      () => parseSubtitleContent('1\n00:00:01.000 --> 00:00:03.000\nNo header', true),
      /WEBVTT/,
    );
  });
});

describe('Playback speed presets, A-B loop, media extensions, and shortcut focus guard', () => {
  it('cycles all studio playback speed presets monotonically within [0.5, 2.0]', () => {
    assert.equal(nextSpeed(0.5), 0.75);
    assert.equal(nextSpeed(0.75), 1.0);
    assert.equal(nextSpeed(1.0), 1.25);
    assert.equal(nextSpeed(1.25), 1.5);
    assert.equal(nextSpeed(1.5), 2.0);
    assert.equal(nextSpeed(2.0), 0.5);
    assert.equal(nextSpeed(1.1), 1.25);
    assert.equal(validateRate(1.25), 1.25);
    assert.throws(() => validateRate(0), /between 0.5× and 2×/);
  });

  it('formats short and multi-hour timecodes accurately', () => {
    assert.equal(formatTime(65.9), '1:05');
    assert.equal(formatTime(3661.0), '1:01:01');
    assert.equal(formatTimePrecise(14.38), '0:14.3');
  });

  it('wraps playback cleanly across A-B loop range', () => {
    let loop = updateAbLoopA({ pointA: null, pointB: null }, 2.0);
    loop = updateAbLoopB(loop, 5.5);
    assert.equal(abLoopWrapTarget(loop, 5.4), null);
    assert.equal(abLoopWrapTarget(loop, 5.55), 2.0);
  });

  it('classifies supported video/audio formats and suppresses shortcuts in inputs', () => {
    assert.equal(isMediaFilename('round12_pov.MP4'), true);
    assert.equal(isMediaFilename('voice_comm.OPUS'), true);
    assert.equal(isAudioOnlyFilename('voice_comm.OPUS'), true);
    assert.equal(isAudioOnlyFilename('round12_pov.MP4'), false);
    assert.equal(isMediaFilename('legacy_divx.avi'), false);
    assert.equal(isMediaFilename('malware.exe'), false);

    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false), true);
    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false, 'text', ' '), true);
    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false, 'range', ' '), false);
    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false, 'range', 'k'), false);
    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false, 'range', 'ArrowRight'), true);
    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false, 'range', 'Home'), true);
    assert.equal(shouldSuppressPlayerShortcuts('TEXTAREA', false), true);
    assert.equal(shouldSuppressPlayerShortcuts('DIV', false), false);
    assert.equal(shouldSuppressPlayerShortcuts('DIV', true), true);

    // Virtual window clamps stale scrollTop cleanly when a scrolled >60-item list is filtered
    const slice = computeVirtualSlice({
      count: 75,
      rowHeight: 41,
      scrollTop: 5000,
      viewportHeight: 480,
      overscan: 8,
      threshold: 60,
    });
    assert.equal(slice.virtualized, true);
    assert.ok(slice.startIndex < slice.endIndex, 'Filtered virtual window must never be empty');
    assert.equal(slice.endIndex, 75);

    assert.equal(extractExtension('C:\\Clips\\highlight.MKV'), 'mkv');
    assert.equal(fileLabel('C:\\Clips\\highlight.MKV'), 'highlight.MKV');
    assert.equal(isSubtitleFilename('captions.vtt'), true);
    assert.equal(isSubtitleFilename('clip.mp4'), false);
    assert.equal(repeatModeLabel('all'), 'Repeat all');
    assert.equal(formatBytes(1536), '1.5 KB');
  });
});

function hexLuminance(hex: string): number {
  const clean = hex.replace('#', '');
  const channels = [0, 2, 4].map((offset) => {
    const srgb = parseInt(clean.slice(offset, offset + 2), 16) / 255;
    return srgb <= 0.03928 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

function contrastRatio(fgHex: string, bgHex: string): number {
  const l1 = hexLuminance(fgHex);
  const l2 = hexLuminance(bgHex);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

describe('PWDS Dark-Studio WCAG AA contrast & strike-app.json launcher contract', () => {
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

  it('enforces WCAG AA contrast (>= 4.5:1) across Dark-Studio tokens', () => {
    const css = fs.readFileSync(path.join(repoRoot, 'ui/styles/tokens.css'), 'utf8');
    const token = (name: string): string => {
      const m = css.match(new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6})`));
      assert.ok(m, `Missing hex token ${name}`);
      return m[1];
    };

    const bgBase = token('--ms-bg-base');
    const bgPanel = token('--ms-bg-panel');
    const bgChrome = token('--ms-bg-chrome');
    const bgDisabled = token('--ms-bg-disabled');
    const border = token('--ms-border');
    const accent = token('--ms-accent');
    const onAccent = token('--ms-on-accent');
    const textPrimary = token('--ms-text-primary');
    const textSecondary = token('--ms-text-secondary');
    const textMuted = token('--ms-text-muted');
    const textDisabled = token('--ms-text-disabled');

    assert.ok(contrastRatio(textPrimary, bgBase) >= 12.0);
    assert.ok(contrastRatio(textSecondary, bgPanel) >= 6.0);
    assert.ok(contrastRatio(textMuted, bgBase) >= 4.5);
    assert.ok(contrastRatio(textMuted, bgPanel) >= 4.5);
    const disabledContrast = contrastRatio(textDisabled, bgDisabled);
    assert.ok(
      disabledContrast >= 2.6 && disabledContrast <= 3.8,
      `Disabled ink should read unmistakably dimmed below secondary/muted text (got ${disabledContrast.toFixed(2)}:1)`,
    );
    assert.ok(contrastRatio(onAccent, accent) >= 6.5);
    assert.ok(contrastRatio(border, bgChrome) >= 1.35);
    assert.ok(contrastRatio(border, bgPanel) >= 1.30);
  });

  it('ships valid strike-app.json and release-windows.yml metadata', () => {
    const meta = JSON.parse(
      fs.readFileSync(path.join(repoRoot, 'strike-app.json'), 'utf8'),
    ) as Record<string, unknown>;
    assert.equal(meta.id, 'mediastrike');
    assert.equal(meta.name, 'MediaStrike');
    assert.equal(meta.repo, 'Gerbzz/MediaStrike');
    assert.equal(meta.lane, 'bucket_b');
    assert.equal(meta.binary_name, 'MediaStrike.exe');
    assert.equal(meta.portable_zip_pattern, 'MediaStrike-windows-x64.zip');
    assert.equal(meta.appdata_dir, '%APPDATA%\\MediaStrike');
    assert.equal(meta.ui_theme, 'pwds-dark-studio');
    assert.equal(meta.release_workflow, '.github/workflows/release-windows.yml');
    assert.ok(
      fs.existsSync(path.join(repoRoot, String(meta.release_workflow))),
      'release-windows.yml must exist at path declared in strike-app.json',
    );
  });
});
