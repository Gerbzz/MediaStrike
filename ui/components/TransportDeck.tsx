import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  STUDIO_SPEEDS,
  formatSpeedLabel,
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
  IconCheck,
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
  extractingSubtitle: boolean;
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
  extractingSubtitle,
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
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const speedTriggerRef = useRef<HTMLButtonElement | null>(null);
  const subtitlesTriggerRef = useRef<HTMLButtonElement | null>(null);
  const focusFirstOnOpenRef = useRef(false);

  const closeMenu = useCallback((restoreFocus: boolean) => {
    const closing = openMenu;
    setOpenMenu(null);
    if (restoreFocus) {
      window.requestAnimationFrame(() => {
        if (closing === 'speed') speedTriggerRef.current?.focus();
        if (closing === 'subtitles') subtitlesTriggerRef.current?.focus();
      });
    }
  }, [openMenu]);

  // Dismiss open popover on outside pointer click, outside focus, or Escape key
  useEffect(() => {
    if (!openMenu) return;
    const onPointerDown = (e: PointerEvent) => {
      if (deckRef.current && !deckRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    const onFocusIn = (e: FocusEvent) => {
      const target = e.target as Node | null;
      if (!target) return;
      const inPopover = popoverRef.current?.contains(target) ?? false;
      const onTrigger =
        (openMenu === 'speed' && speedTriggerRef.current?.contains(target)) ||
        (openMenu === 'subtitles' && subtitlesTriggerRef.current?.contains(target));
      if (!inPopover && !onTrigger) {
        setOpenMenu(null);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closeMenu(true);
      }
    };
    window.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('focusin', onFocusIn);
    window.addEventListener('keydown', onKeyDown, true);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('focusin', onFocusIn);
      window.removeEventListener('keydown', onKeyDown, true);
    };
  }, [openMenu, closeMenu]);

  // Focus selected/first item when a popover is opened via keyboard
  useEffect(() => {
    if (!openMenu || !focusFirstOnOpenRef.current) return;
    focusFirstOnOpenRef.current = false;
    const menuEl = popoverRef.current;
    if (!menuEl) return;
    const selected = menuEl.querySelector<HTMLButtonElement>(
      '[aria-checked="true"]:not(:disabled)',
    );
    const first = menuEl.querySelector<HTMLButtonElement>('button:not(:disabled)');
    (selected ?? first)?.focus();
  }, [openMenu]);

  const handleSpeedMenuKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const menuEl = popoverRef.current;
    if (!menuEl) return;

    if (e.key === 'Tab') {
      setOpenMenu(null);
      return;
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;

    const items = Array.from(
      menuEl.querySelectorAll<HTMLButtonElement>(
        '[role="menuitem"]:not(:disabled), [role="menuitemradio"]:not(:disabled)',
      ),
    );
    if (items.length === 0) return;

    e.preventDefault();
    e.stopPropagation();
    const currentIdx = items.indexOf(document.activeElement as HTMLButtonElement);
    let nextIdx = 0;
    if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = items.length - 1;
    } else if (e.key === 'ArrowDown') {
      nextIdx = currentIdx < 0 ? 0 : (currentIdx + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      nextIdx = currentIdx < 0 ? items.length - 1 : (currentIdx - 1 + items.length) % items.length;
    }
    items[nextIdx]?.focus();
  };

  const handleCaptionsDialogKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const dialogEl = popoverRef.current;
    if (!dialogEl) return;

    // Allow Tab / Shift+Tab naturally across track choices, sync steppers, and load button!
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;

    const items = Array.from(dialogEl.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'));
    if (items.length === 0) return;

    e.preventDefault();
    e.stopPropagation();
    const currentIdx = items.indexOf(document.activeElement as HTMLButtonElement);
    let nextIdx = 0;
    if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = items.length - 1;
    } else if (e.key === 'ArrowDown') {
      nextIdx = currentIdx < 0 ? 0 : (currentIdx + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      nextIdx = currentIdx < 0 ? items.length - 1 : (currentIdx - 1 + items.length) % items.length;
    }
    items[nextIdx]?.focus();
  };

  const handleTriggerKeyDown = (
    menu: 'speed' | 'subtitles',
    e: React.KeyboardEvent<HTMLButtonElement>,
  ) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      focusFirstOnOpenRef.current = true;
      setOpenMenu(menu);
    }
  };

  const hasMedia = activeTrack !== null;
  const shownTime = previewSecs !== null ? previewSecs : position;
  const rightTimeLabel =
    duration > 0
      ? showRemaining
        ? `−${formatTime(Math.max(0, duration - shownTime))}`
        : formatTime(duration)
      : '--:--';

  const activeSub =
    subtitlesEnabled && activeSubtitleId
      ? subtitleTracks.find((s) => s.id === activeSubtitleId) ?? null
      : null;

  const formattedOffset =
    subtitleOffset >= 0 ? `+${subtitleOffset.toFixed(1)}s` : `${subtitleOffset.toFixed(1)}s`;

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
            aria-label={showRemaining ? 'Showing remaining time, click for total duration' : 'Showing total duration, click for remaining time'}
          >
            <span>{formatTimePrecise(shownTime)}</span>
            <span className="ms-timecode-sep">/</span>
            <span className="ms-timecode-total">{rightTimeLabel}</span>
          </button>

          {!focusView && (
            <>
              <button
                type="button"
                className={`ms-btn ms-btn-compact ${abLoop.pointA !== null ? 'ms-btn-active' : ''}`}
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
                    ? 'Set A-B loop start ([)'
                    : abLoop.pointB === null
                      ? 'Set A-B loop end (])'
                      : 'Clear A-B loop (\)'
                }
              >
                {abLoop.pointA === null
                  ? 'A–B'
                  : abLoop.pointB === null
                    ? `A ${formatTimePrecise(abLoop.pointA)}`
                    : `${formatTimePrecise(abLoop.pointA)} – ${formatTimePrecise(abLoop.pointB)}`}
              </button>

              <button
                type="button"
                className="ms-btn ms-icon-btn"
                style={{ width: 28, minWidth: 28, height: 28, minHeight: 28 }}
                disabled={!hasMedia}
                onClick={onAddBookmark}
                title="Bookmark current timestamp (B)"
                aria-label="Add timecode bookmark"
              >
                <IconBookmark size={13} />
              </button>

              <span className="ms-status-text" role="status" aria-live="polite" aria-atomic="true">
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
            aria-pressed={repeat !== 'off'}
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
            <IconStepBack size={16} />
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
            <IconStepForward size={16} />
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
            title="Step forward 1 frame (. / , back)"
            aria-label="Next frame"
          >
            <IconFrameStep size={15} />
          </button>
        </div>

        {/* Right Zone: Volume, Speed, Captions, Canonical Focus Toggle */}
        <div className="ms-transport-right">
          <div className="ms-volume-cluster">
            <button
              type="button"
              className={`ms-btn ms-icon-btn ${muted ? 'ms-btn-active' : ''}`}
              onClick={onToggleMute}
              title={muted ? 'Unmute (M)' : 'Mute (M)'}
              aria-label={muted ? 'Unmute' : 'Mute'}
              aria-pressed={muted}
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
              ref={speedTriggerRef}
              type="button"
              className={`ms-btn ${Math.abs(speed - 1) > 0.01 ? 'ms-btn-active' : ''}`}
              onClick={(e) => {
                focusFirstOnOpenRef.current = e.detail === 0;
                setOpenMenu((cur) => (cur === 'speed' ? null : 'speed'));
              }}
              onKeyDown={(e) => handleTriggerKeyDown('speed', e)}
              onContextMenu={(e) => {
                e.preventDefault();
                onCycleSpeed();
              }}
              title="Playback speed (click for presets, right-click or S to cycle)"
              aria-haspopup="menu"
              aria-expanded={openMenu === 'speed'}
            >
              <span style={{ fontFamily: 'var(--ms-font-mono)', fontSize: 12 }}>
                {formatSpeedLabel(speed)}
              </span>
            </button>

            {openMenu === 'speed' && (
              <div
                ref={popoverRef}
                className="ms-popover"
                role="menu"
                aria-label="Playback speed presets"
                onKeyDown={handleSpeedMenuKeyDown}
              >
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
                        closeMenu(true);
                      }}
                    >
                      <span>{preset === 1 ? '1.0× (Normal)' : formatSpeedLabel(preset)}</span>
                      {selected && <IconCheck size={13} />}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Captions Popover Dialog (Fixed-width label + full Tab & Arrow keyboard navigation) */}
          <div className="ms-popover-anchor">
            <button
              ref={subtitlesTriggerRef}
              type="button"
              className={`ms-btn ms-captions-btn ${activeSub ? 'ms-btn-active' : ''}`}
              onClick={(e) => {
                focusFirstOnOpenRef.current = e.detail === 0;
                setOpenMenu((cur) => (cur === 'subtitles' ? null : 'subtitles'));
              }}
              onKeyDown={(e) => handleTriggerKeyDown('subtitles', e)}
              title={activeSub ? `Captions: ${activeSub.label} (C)` : 'Captions (C)'}
              aria-haspopup="dialog"
              aria-expanded={openMenu === 'subtitles'}
            >
              <IconSubtitles size={15} />
              <span>Captions</span>
              {activeSub && <span className="ms-caption-active-dot" aria-hidden="true" />}
            </button>

            {openMenu === 'subtitles' && (
              <div
                ref={popoverRef}
                className="ms-popover"
                role="dialog"
                aria-label="Caption tracks and sync"
                onKeyDown={handleCaptionsDialogKeyDown}
              >
                <div className="ms-popover-label" id="ms-captions-group-label">
                  Caption tracks
                </div>
                <div role="radiogroup" aria-labelledby="ms-captions-group-label">
                  <button
                    type="button"
                    role="radio"
                    aria-checked={!subtitlesEnabled || activeSubtitleId === null}
                    className={`ms-popover-item ${!subtitlesEnabled || activeSubtitleId === null ? 'ms-popover-item-selected' : ''}`}
                    onClick={() => {
                      onSelectSubtitle(null);
                      closeMenu(true);
                    }}
                  >
                    <span className="ms-popover-item-label">Off</span>
                    {(!subtitlesEnabled || activeSubtitleId === null) && <IconCheck size={13} />}
                  </button>

                  {subtitleTracks.map((track) => {
                    const selected = subtitlesEnabled && activeSubtitleId === track.id;
                    return (
                      <button
                        key={track.id}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        className={`ms-popover-item ${selected ? 'ms-popover-item-selected' : ''}`}
                        onClick={() => {
                          onSelectSubtitle(track.id);
                          closeMenu(true);
                        }}
                      >
                        <span className="ms-popover-item-label">{track.label}</span>
                        {selected && <IconCheck size={13} />}
                      </button>
                    );
                  })}
                </div>

                {embeddedTracks
                  .filter(
                    (emb) =>
                      !subtitleTracks.some((s) => s.id === `emb-${emb.streamIndex}`),
                  )
                  .map((emb) => (
                    <button
                      key={emb.streamIndex}
                      type="button"
                      disabled={extractingSubtitle}
                      className="ms-popover-item"
                      onClick={() => {
                        onSelectEmbeddedSubtitle(emb.streamIndex, emb.label);
                        closeMenu(true);
                      }}
                    >
                      <span className="ms-popover-item-label">
                        {extractingSubtitle ? `Extracting ${emb.label}…` : emb.label}
                      </span>
                    </button>
                  ))}

                <hr className="ms-popover-sep" aria-hidden="true" />
                <div className="ms-popover-sync">
                  <span>Sync {formattedOffset}</span>
                  <div className="ms-sync-buttons">
                    <button
                      type="button"
                      className="ms-btn ms-btn-compact"
                      style={{ height: 24, minHeight: 24, padding: '0 6px', fontSize: 11 }}
                      disabled={!activeSub}
                      aria-label="Shift captions 0.1 seconds earlier"
                      onClick={() => onAdjustSubtitleOffset(-0.1)}
                    >
                      −0.1s
                    </button>
                    <button
                      type="button"
                      className="ms-btn ms-btn-compact"
                      style={{ height: 24, minHeight: 24, padding: '0 6px', fontSize: 11 }}
                      disabled={!activeSub || Math.abs(subtitleOffset) < 0.01}
                      aria-label="Reset caption sync offset"
                      onClick={() => onAdjustSubtitleOffset(0, true)}
                    >
                      Reset
                    </button>
                    <button
                      type="button"
                      className="ms-btn ms-btn-compact"
                      style={{ height: 24, minHeight: 24, padding: '0 6px', fontSize: 11 }}
                      disabled={!activeSub}
                      aria-label="Shift captions 0.1 seconds later"
                      onClick={() => onAdjustSubtitleOffset(0.1)}
                    >
                      +0.1s
                    </button>
                  </div>
                </div>
                <hr className="ms-popover-sep" aria-hidden="true" />

                <button
                  type="button"
                  className="ms-popover-item"
                  disabled={!hasMedia}
                  onClick={() => {
                    closeMenu(false);
                    onLoadExternalSubtitle();
                  }}
                >
                  <span className="ms-popover-item-label">Load .srt or .vtt file…</span>
                </button>
              </div>
            )}
          </div>

          <button
            type="button"
            className={`ms-btn ${focusView ? 'ms-btn-active' : 'ms-icon-btn'}`}
            disabled={!hasMedia && !focusView}
            onClick={onToggleFocus}
            title={focusView ? 'Exit focus view (F11 / Esc)' : 'Focus theater view (F11)'}
            aria-label={focusView ? 'Exit focus view' : 'Focus theater view'}
            aria-pressed={focusView}
          >
            {focusView ? <IconMinimize size={15} /> : <IconFocus size={15} />}
            {focusView && <span>Exit focus</span>}
          </button>
        </div>
      </div>
    </footer>
  );
}
