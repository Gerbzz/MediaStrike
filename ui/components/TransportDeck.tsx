import { useEffect, useRef, useState } from 'react';
import {
  STUDIO_SPEEDS,
  formatTime,
  formatTimePrecise,
  repeatModeLabel,
  type AbLoopRange,
  type MediaTrackItem,
  type RepeatMode,
  type SubtitleSource,
  type TimeBookmark,
} from '../core/playerCore';
import type { ProbedMediaInfo } from '../core/bridge';
import {
  IconBookmark,
  IconFocus,
  IconFrameStep,
  IconMinimize,
  IconNext,
  IconPause,
  IconPlay,
  IconPrev,
  IconRepeat,
  IconRepeatOne,
  IconStepBack,
  IconStepForward,
  IconSubtitles,
  IconVolumeHigh,
  IconVolumeLow,
  IconVolumeMuted,
} from './Icons';
import { ScrubTimeline } from './ScrubTimeline';

interface TransportDeckProps {
  activeTrack: MediaTrackItem | null;
  playing: boolean;
  position: number;
  duration: number;
  bufferedEnd: number;
  volume: number;
  muted: boolean;
  speed: number;
  repeat: RepeatMode;
  focusView: boolean;
  abLoop: AbLoopRange;
  bookmarks: readonly TimeBookmark[];
  subtitlesEnabled: boolean;
  activeSubtitleId: string | null;
  subtitleTracks: readonly SubtitleSource[];
  embeddedTracks: ProbedMediaInfo['embeddedSubtitles'];
  subtitleOffset: number;
  statusText: string;
  onTogglePlay: () => void;
  onPrevTrack: () => void;
  onNextTrack: () => void;
  onSkip: (deltaSecs: number) => void;
  onFrameStep: () => void;
  onSeekCommit: (seconds: number) => void;
  onVolumeChange: (vol: number) => void;
  onToggleMute: () => void;
  onSelectSpeed: (rate: number) => void;
  onCycleSpeed: () => void;
  onCycleRepeat: () => void;
  onToggleFocus: () => void;
  onSetLoopA: () => void;
  onSetLoopB: () => void;
  onClearLoop: () => void;
  onAddBookmark: () => void;
  onSelectSubtitle: (id: string | null) => void;
  onSelectEmbeddedSubtitle: (streamIndex: number, label: string) => void;
  onLoadExternalSubtitle: () => void;
  onAdjustSubtitleOffset: (delta: number, reset?: boolean) => void;
}

export function TransportDeck({
  activeTrack,
  playing,
  position,
  duration,
  bufferedEnd,
  volume,
  muted,
  speed,
  repeat,
  focusView,
  abLoop,
  bookmarks,
  subtitlesEnabled,
  activeSubtitleId,
  subtitleTracks,
  embeddedTracks,
  subtitleOffset,
  statusText,
  onTogglePlay,
  onPrevTrack,
  onNextTrack,
  onSkip,
  onFrameStep,
  onSeekCommit,
  onVolumeChange,
  onToggleMute,
  onSelectSpeed,
  onCycleSpeed,
  onCycleRepeat,
  onToggleFocus,
  onSetLoopA,
  onSetLoopB,
  onClearLoop,
  onAddBookmark,
  onSelectSubtitle,
  onSelectEmbeddedSubtitle,
  onLoadExternalSubtitle,
  onAdjustSubtitleOffset,
}: TransportDeckProps) {
  const [showRemaining, setShowRemaining] = useState(false);
  const [previewSecs, setPreviewSecs] = useState<number | null>(null);
  const [openMenu, setOpenMenu] = useState<'speed' | 'subtitles' | null>(null);
  const deckRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!openMenu) return;
    const onPointerDown = (e: PointerEvent) => {
      if (deckRef.current && !deckRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    window.addEventListener('pointerdown', onPointerDown);
    return () => window.removeEventListener('pointerdown', onPointerDown);
  }, [openMenu]);

  const hasMedia = activeTrack !== null;
  const shownTime = previewSecs !== null ? previewSecs : position;
  const rightTimeLabel =
    duration > 0
      ? showRemaining
        ? `−${formatTime(Math.max(0, duration - shownTime))}`
        : formatTime(duration)
      : '--:--';

  const activeSubLabel =
    subtitlesEnabled && activeSubtitleId
      ? subtitleTracks.find((s) => s.id === activeSubtitleId)?.label ?? 'CC On'
      : null;

  return (
    <footer
      ref={deckRef}
      className={`ms-transport ${focusView ? 'ms-transport-focus' : ''}`}
      aria-label="Playback controls"
    >
      <ScrubTimeline
        position={position}
        duration={duration}
        bufferedEnd={bufferedEnd}
        disabled={!hasMedia}
        abLoop={abLoop}
        bookmarks={bookmarks}
        onSeekCommit={onSeekCommit}
        onSeekPreview={setPreviewSecs}
      />

      <div className="ms-transport-row">
        {/* Left Zone: Timecode + A-B Loop & Bookmark Quick Controls */}
        <div className="ms-transport-left">
          <button
            type="button"
            className="ms-timecode-btn"
            onClick={() => setShowRemaining((v) => !v)}
            title="Click to toggle total vs remaining time"
          >
            <span>{formatTimePrecise(shownTime)}</span>
            <span className="ms-timecode-sep">/</span>
            <span className="ms-timecode-total">{rightTimeLabel}</span>
          </button>

          {!focusView && (
            <>
              <button
                type="button"
                className={`ms-btn ${abLoop.pointA !== null ? 'ms-btn-active' : ''}`}
                style={{ height: 28, padding: '0 8px', fontSize: 11.5 }}
                disabled={!hasMedia}
                onClick={
                  abLoop.pointA !== null && abLoop.pointB !== null
                    ? onClearLoop
                    : abLoop.pointA === null
                      ? onSetLoopA
                      : onSetLoopB
                }
                title={
                  abLoop.pointA === null
                    ? 'Set A-B loop start ['
                    : abLoop.pointB === null
                      ? 'Set A-B loop end ]'
                      : 'Clear A-B loop \\'
                }
              >
                {abLoop.pointA === null
                  ? 'A–B'
                  : abLoop.pointB === null
                    ? `A ${formatTime(abLoop.pointA)} → B`
                    : `${formatTime(abLoop.pointA)}–${formatTime(abLoop.pointB)}`}
              </button>

              <button
                type="button"
                className="ms-btn ms-icon-btn"
                style={{ width: 28, height: 28 }}
                disabled={!hasMedia}
                onClick={onAddBookmark}
                title="Bookmark current timestamp (B)"
                aria-label="Add timecode bookmark"
              >
                <IconBookmark size={13} />
              </button>

              <span
                style={{
                  fontSize: 11.5,
                  color: 'var(--ms-text-secondary)',
                  whiteSpace: 'nowrap',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                }}
              >
                {statusText}
              </span>
            </>
          )}
        </div>

        {/* Center Zone: Precision Transport Cluster */}
        <div className="ms-transport-center">
          <button
            type="button"
            className={`ms-btn ms-icon-btn ${repeat !== 'off' ? 'ms-btn-active' : ''}`}
            onClick={onCycleRepeat}
            title={`${repeatModeLabel(repeat)} (R)`}
            aria-label={repeatModeLabel(repeat)}
          >
            {repeat === 'one' ? <IconRepeatOne size={15} /> : <IconRepeat size={15} />}
          </button>

          <button
            type="button"
            className="ms-btn ms-icon-btn"
            disabled={!hasMedia}
            onClick={onPrevTrack}
            title="Previous track or restart (Alt+Left)"
            aria-label="Previous track"
          >
            <IconPrev size={15} />
          </button>

          <button
            type="button"
            className="ms-btn ms-icon-btn"
            disabled={!hasMedia}
            onClick={() => onSkip(-5)}
            title="Step back 5 seconds (Left / J)"
            aria-label="Step back 5 seconds"
          >
            <IconStepBack size={15} />
          </button>

          <button
            type="button"
            className="ms-play-hero"
            disabled={!hasMedia}
            onClick={onTogglePlay}
            title={playing ? 'Pause (Space / K)' : 'Play (Space / K)'}
            aria-label={playing ? 'Pause' : 'Play'}
          >
            {playing ? <IconPause size={17} /> : <IconPlay size={17} />}
          </button>

          <button
            type="button"
            className="ms-btn ms-icon-btn"
            disabled={!hasMedia}
            onClick={() => onSkip(5)}
            title="Step forward 5 seconds (Right / L)"
            aria-label="Step forward 5 seconds"
          >
            <IconStepForward size={15} />
          </button>

          <button
            type="button"
            className="ms-btn ms-icon-btn"
            disabled={!hasMedia}
            onClick={onNextTrack}
            title="Next track (Alt+Right)"
            aria-label="Next track"
          >
            <IconNext size={15} />
          </button>

          <button
            type="button"
            className="ms-btn ms-icon-btn"
            disabled={!hasMedia || activeTrack?.audioOnly}
            onClick={onFrameStep}
            title="Step forward 1 frame (.)"
            aria-label="Next frame"
          >
            <IconFrameStep size={15} />
          </button>
        </div>

        {/* Right Zone: Volume, Speed, Subtitles, Focus */}
        <div className="ms-transport-right">
          <div className="ms-volume-cluster">
            <button
              type="button"
              className={`ms-btn ms-icon-btn ${muted ? 'ms-btn-active' : ''}`}
              onClick={onToggleMute}
              title={muted ? 'Unmute (M)' : 'Mute (M)'}
              aria-label={muted ? 'Unmute' : 'Mute'}
            >
              {muted || volume === 0 ? (
                <IconVolumeMuted size={15} />
              ) : volume < 0.5 ? (
                <IconVolumeLow size={15} />
              ) : (
                <IconVolumeHigh size={15} />
              )}
            </button>
            <input
              type="range"
              className="ms-volume-slider"
              aria-label="Volume"
              min={0}
              max={1}
              step={0.01}
              value={muted ? 0 : volume}
              style={{
                background: `linear-gradient(to right, var(--ms-accent) ${Math.round((muted ? 0 : volume) * 100)}%, var(--ms-bg-hover) ${Math.round((muted ? 0 : volume) * 100)}%)`,
              }}
              onChange={(e) => onVolumeChange(Number(e.target.value))}
            />
            <span className="ms-volume-pct">
              {muted ? 'Mute' : `${Math.round(volume * 100)}%`}
            </span>
          </div>

          {/* Speed Selector */}
          <div className="ms-popover-anchor">
            <button
              type="button"
              className={`ms-btn ${Math.abs(speed - 1) > 0.01 ? 'ms-btn-active' : ''}`}
              onClick={() => setOpenMenu((cur) => (cur === 'speed' ? null : 'speed'))}
              onContextMenu={(e) => {
                e.preventDefault();
                onCycleSpeed();
              }}
              title="Playback speed (click for presets, right-click to cycle)"
              aria-expanded={openMenu === 'speed'}
            >
              <span style={{ fontFamily: 'var(--ms-font-mono)', fontSize: 12 }}>
                {speed.toFixed(2).replace(/\.00$/, '.0').replace(/(\.\d)0$/, '$1')}×
              </span>
            </button>

            {openMenu === 'speed' && (
              <div className="ms-popover" role="menu" aria-label="Playback speed presets">
                <div className="ms-popover-label">Playback speed</div>
                {STUDIO_SPEEDS.map((preset) => {
                  const selected = Math.abs(preset - speed) < 0.01;
                  return (
                    <button
                      key={preset}
                      type="button"
                      role="menuitemradio"
                      aria-checked={selected}
                      className={`ms-popover-item ${selected ? 'ms-popover-item-selected' : ''}`}
                      onClick={() => {
                        onSelectSpeed(preset);
                        setOpenMenu(null);
                      }}
                    >
                      <span>{preset === 1 ? '1.0× (Normal)' : `${preset}×`}</span>
                      {selected && <span>Active</span>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Subtitles Menu */}
          <div className="ms-popover-anchor">
            <button
              type="button"
              className={`ms-btn ${activeSubLabel ? 'ms-btn-active' : ''}`}
              onClick={() => setOpenMenu((cur) => (cur === 'subtitles' ? null : 'subtitles'))}
              title={activeSubLabel ? `Subtitles: ${activeSubLabel}` : 'Subtitles (C)'}
              aria-expanded={openMenu === 'subtitles'}
            >
              <IconSubtitles size={15} />
              <span>{activeSubLabel ? 'CC' : 'Subtitles'}</span>
            </button>

            {openMenu === 'subtitles' && (
              <div className="ms-popover" role="menu" aria-label="Subtitle tracks">
                <div className="ms-popover-label">Subtitle tracks</div>
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={!subtitlesEnabled || activeSubtitleId === null}
                  className={`ms-popover-item ${!subtitlesEnabled || activeSubtitleId === null ? 'ms-popover-item-selected' : ''}`}
                  onClick={() => {
                    onSelectSubtitle(null);
                    setOpenMenu(null);
                  }}
                >
                  <span>Off</span>
                </button>

                {subtitleTracks.map((track) => {
                  const selected = subtitlesEnabled && activeSubtitleId === track.id;
                  return (
                    <button
                      key={track.id}
                      type="button"
                      role="menuitemradio"
                      aria-checked={selected}
                      className={`ms-popover-item ${selected ? 'ms-popover-item-selected' : ''}`}
                      onClick={() => {
                        onSelectSubtitle(track.id);
                        setOpenMenu(null);
                      }}
                    >
                      <span
                        style={{
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                          whiteSpace: 'nowrap',
                        }}
                      >
                        {track.label}
                      </span>
                    </button>
                  );
                })}

                {embeddedTracks
                  .filter(
                    (emb) =>
                      !subtitleTracks.some((s) => s.id === `emb-${emb.streamIndex}`),
                  )
                  .map((emb) => (
                    <button
                      key={emb.streamIndex}
                      type="button"
                      role="menuitem"
                      className="ms-popover-item"
                      onClick={() => {
                        onSelectEmbeddedSubtitle(emb.streamIndex, emb.label);
                        setOpenMenu(null);
                      }}
                    >
                      <span>{emb.label}</span>
                    </button>
                  ))}

                <div className="ms-popover-sep" />
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    padding: '2px 8px',
                    fontSize: 11.5,
                    color: 'var(--ms-text-secondary)',
                  }}
                >
                  <span>Sync: {subtitleOffset >= 0 ? `+${subtitleOffset.toFixed(1)}s` : `${subtitleOffset.toFixed(1)}s`}</span>
                  <div style={{ display: 'flex', gap: 4 }}>
                    <button
                      type="button"
                      className="ms-btn"
                      style={{ height: 22, padding: '0 6px', fontSize: 11 }}
                      onClick={() => onAdjustSubtitleOffset(-0.1)}
                    >
                      −0.1s
                    </button>
                    <button
                      type="button"
                      className="ms-btn"
                      style={{ height: 22, padding: '0 6px', fontSize: 11 }}
                      onClick={() => onAdjustSubtitleOffset(0.1)}
                    >
                      +0.1s
                    </button>
                  </div>
                </div>
                <div className="ms-popover-sep" />

                <button
                  type="button"
                  role="menuitem"
                  className="ms-popover-item"
                  disabled={!hasMedia}
                  onClick={() => {
                    setOpenMenu(null);
                    onLoadExternalSubtitle();
                  }}
                >
                  <span>Load .srt or .vtt file…</span>
                </button>
              </div>
            )}
          </div>

          <button
            type="button"
            className={`ms-btn ${focusView ? 'ms-btn-active' : ''}`}
            disabled={!hasMedia && !focusView}
            onClick={onToggleFocus}
            title={focusView ? 'Exit focus view (F11 / Esc)' : 'Focus theater view (F11)'}
          >
            {focusView ? <IconMinimize size={15} /> : <IconFocus size={15} />}
            {focusView && <span>Exit focus</span>}
          </button>
        </div>
      </div>
    </footer>
  );
}
