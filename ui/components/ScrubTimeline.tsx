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

  const tooltipFraction = dragging
    ? playedPct / 100
    : hoverFraction;

  return (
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
        if (!dragging) setHoverFraction(null);
      }}
      onKeyDown={(e) => {
        if (disabled || duration <= 0) return;
        if (e.key === 'ArrowLeft') {
          e.preventDefault();
          onSeekCommit(Math.max(0, position - 5));
        } else if (e.key === 'ArrowRight') {
          e.preventDefault();
          onSeekCommit(Math.min(duration, position + 5));
        }
      }}
    >
      {tooltipFraction !== null && duration > 0 && !disabled && (
        <div
          className="ms-scrub-tooltip"
          style={{
            left: `${Math.min(96, Math.max(4, tooltipFraction * 100))}%`,
          }}
        >
          {formatTimePrecise(tooltipFraction * duration)}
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
        {duration > 0 &&
          bookmarks.map((mark) => {
            const pct = Math.min(100, Math.max(0, (mark.timeSecs / duration) * 100));
            return (
              <div
                key={mark.id}
                className="ms-scrub-mark"
                style={{ left: `${pct}%` }}
                title={`${mark.label} (${formatTimePrecise(mark.timeSecs)})`}
              />
            );
          })}
        <div className="ms-scrub-thumb" style={{ left: `${playedPct}%` }} />
      </div>
    </div>
  );
}
