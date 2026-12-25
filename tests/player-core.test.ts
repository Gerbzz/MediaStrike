import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  MAX_QUEUE_ITEMS,
  SessionQueue,
  abLoopWrapTarget,
  activeCuesAt,
  formatTime,
  formatTimePrecise,
  isAudioOnlyFilename,
  isMediaFilename,
  nextSpeed,
  parseSubtitleContent,
  shouldSuppressPlayerShortcuts,
  srtToWebVtt,
  updateAbLoopA,
  updateAbLoopB,
  validateRate,
  type MediaTrackItem,
} from '../ui/core/playerCore.ts';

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
  it('cycles playback speed presets within [0.5, 2.0]', () => {
    assert.equal(nextSpeed(1.0), 1.5);
    assert.equal(nextSpeed(1.5), 2.0);
    assert.equal(nextSpeed(2.0), 0.5);
    assert.equal(nextSpeed(0.5), 1.0);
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
    assert.equal(isMediaFilename('malware.exe'), false);

    assert.equal(shouldSuppressPlayerShortcuts('INPUT', false), true);
    assert.equal(shouldSuppressPlayerShortcuts('TEXTAREA', false), true);
    assert.equal(shouldSuppressPlayerShortcuts('DIV', false), false);
    assert.equal(shouldSuppressPlayerShortcuts('DIV', true), true);
  });
});
