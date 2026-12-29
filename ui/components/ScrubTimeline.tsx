import React, { useCallback, useRef, useState } from 'react';
import {
  formatTimePrecise,
  type AbLoopRange,
  type TimeBookmark,
} from '../core/playerCore';

interface ScrubTimelineProps {
  position: number;
  duration: number;
  bufferedEnd: number;
  disabled: boolean;
  abLoop: AbLoopRange;
  bookmarks: readonly TimeBookmark[];
  onSeekCommit: (seconds: number) => void;
  onSeekPreview?: (seconds: number | null) => void;
}

export function ScrubTimeline({
  position,
  duration,
  bufferedEnd,
  disabled,
  abLoop,
  bookmarks,
  onSeekCommit,
  onSeekPreview,
}: ScrubTimelineProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [dragValue, setDragValue] = useState<number | null>(null);
  const [hoverFraction, setHoverFraction] = useState<number | null>(null);
  const [hoveredMark, setHoveredMark] = useState<TimeBookmark | null>(null);

  const computeSeconds = useCallback(
    (clientX: number): { fraction: number; seconds: number } => {
      const rect = containerRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || duration <= 0) {
        return { fraction: 0, seconds: 0 };
      }
      const fraction = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
      return { fraction, seconds: fraction * duration };
    },
    [duration],
  );

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled || duration <= 0) return;
    if ((e.target as HTMLElement).closest('button')) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const { fraction, seconds } = computeSeconds(e.clientX);
    setDragging(true);
    setDragValue(seconds);
    setHoverFraction(fraction);
    onSeekPreview?.(seconds);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled || duration <= 0) return;
    const { fraction, seconds } = computeSeconds(e.clientX);
    setHoverFraction(fraction);
    if (dragging) {
      setDragValue(seconds);
      onSeekPreview?.(seconds);
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const { seconds } = computeSeconds(e.clientX);
    setDragging(false);
    setDragValue(null);
    onSeekPreview?.(null);
    onSeekCommit(seconds);
  };

  const handlePointerCancel = () => {
    if (!dragging) return;
    setDragging(false);
    setDragValue(null);
    onSeekPreview?.(null);
  };

  const effectivePosition = dragValue !== null ? dragValue : position;
  const playedPct =
    duration > 0 ? Math.min(100, Math.max(0, (effectivePosition / duration) * 100)) : 0;
  const bufferedPct =
    duration > 0 ? Math.min(100, Math.max(0, (bufferedEnd / duration) * 100)) : 0;

  const loopSpan =
    duration > 0 && abLoop.pointA !== null
      ? {
          leftPct: Math.min(100, Math.max(0, (abLoop.pointA / duration) * 100)),
          widthPct:
            abLoop.pointB !== null && abLoop.pointB > abLoop.pointA
              ? Math.min(
                  100,
                  Math.max(0.5, ((abLoop.pointB - abLoop.pointA) / duration) * 100),
                )
              : 0.4,
        }
      : null;

  const tooltipFraction = hoveredMark && duration > 0
    ? Math.min(1, Math.max(0, hoveredMark.timeSecs / duration))
    : dragging
      ? playedPct / 100
      : hoverFraction;

  const tooltipText = hoveredMark
    ? `${hoveredMark.label} · ${formatTimePrecise(hoveredMark.timeSecs)}`
    : tooltipFraction !== null
      ? formatTimePrecise(tooltipFraction * duration)
      : null;

  return (
    <div className="ms-scrub-shell">
      <div
        ref={containerRef}
        role="slider"
        aria-label="Playback timeline"
        aria-valuemin={0}
        aria-valuemax={Math.round(duration)}
        aria-valuenow={Math.round(effectivePosition)}
        aria-valuetext={formatTimePrecise(effectivePosition)}
        tabIndex={disabled ? -1 : 0}
        className={`ms-scrub-container ${disabled || duration <= 0 ? 'ms-scrub-container-disabled' : ''} ${dragging ? 'ms-scrub-dragging' : ''}`}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        onPointerLeave={() => {
          if (!dragging) {
            setHoverFraction(null);
            setHoveredMark(null);
          }
        }}
        onKeyDown={(e) => {
          if (disabled || duration <= 0) return;
          if (e.key === 'ArrowLeft') {
            e.preventDefault();
            e.stopPropagation();
            onSeekCommit(Math.max(0, position - 5));
          } else if (e.key === 'ArrowRight') {
            e.preventDefault();
            e.stopPropagation();
            onSeekCommit(Math.min(duration, position + 5));
          } else if (e.key === 'Home') {
            e.preventDefault();
            e.stopPropagation();
            onSeekCommit(0);
          } else if (e.key === 'End') {
            e.preventDefault();
            e.stopPropagation();
            onSeekCommit(duration);
          }
        }}
      >
        {tooltipFraction !== null && tooltipText && duration > 0 && !disabled && (
          <div
            className="ms-scrub-tooltip"
            style={{
              left: `${Math.min(95, Math.max(5, tooltipFraction * 100))}%`,
            }}
          >
            {tooltipText}
          </div>
        )}

        <div className="ms-scrub-rail">
          <div className="ms-scrub-buffered" style={{ width: `${bufferedPct}%` }} />
          {loopSpan && (
            <div
              className="ms-scrub-loop-span"
              style={{
                left: `${loopSpan.leftPct}%`,
                width: `${loopSpan.widthPct}%`,
              }}
            />
          )}
          <div className="ms-scrub-played" style={{ width: `${playedPct}%` }} />
          <div className="ms-scrub-thumb" style={{ left: `${playedPct}%` }} />
        </div>
      </div>

      {/* Sibling overlay keeps interactive bookmark buttons outside role="slider" per ARIA rules */}
      {duration > 0 && bookmarks.length > 0 && (
        <div className="ms-scrub-marks-layer" aria-label="Timeline bookmarks">
          {bookmarks.map((mark) => {
            const pct = Math.min(100, Math.max(0, (mark.timeSecs / duration) * 100));
            return (
              <button
                key={mark.id}
                type="button"
                className="ms-scrub-mark"
                style={{ left: `${pct}%` }}
                aria-label={`Jump to ${mark.label} (${formatTimePrecise(mark.timeSecs)})`}
                title={`${mark.label} (${formatTimePrecise(mark.timeSecs)})`}
                onPointerDown={(e) => e.stopPropagation()}
                onMouseEnter={() => setHoveredMark(mark)}
                onMouseLeave={() => setHoveredMark((cur) => (cur?.id === mark.id ? null : cur))}
                onFocus={() => setHoveredMark(mark)}
                onBlur={() => setHoveredMark((cur) => (cur?.id === mark.id ? null : cur))}
                onClick={(e) => {
                  e.stopPropagation();
                  onSeekCommit(mark.timeSecs);
                }}
              >
                <span className="ms-scrub-mark-diamond" aria-hidden="true" />
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
