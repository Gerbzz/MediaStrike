import { EngineStatus } from './StudioModals';
import {
  formatBytes,
  formatSpeedLabel,
  formatTimePrecise,
  type AbLoopRange,
  type MediaTrackItem,
  type SubtitleSource,
  type TimeBookmark,
} from '../core/playerCore';
import type { EngineInfo, ProbedMediaInfo } from '../core/bridge';
import { IconBookmark, IconClose, IconFrameStep, IconStepBack, IconStepForward, ToolButton } from './Icons';

interface LeftStudioPanelProps {
  width: number;
  engine: EngineInfo | null;
  onClose: () => void;
  onSkip: (seconds: number) => void;
  onFrame: () => void;
  activeTrack: MediaTrackItem | null;
  probedInfo: ProbedMediaInfo | null;
  probingMedia: boolean;
  videoDimensions: { width: number; height: number } | null;
  duration: number;
  speed: number;
  volume: number;
  muted: boolean;
  activeSubtitle: SubtitleSource | null;
  subtitleOffset: number;
  abLoop: AbLoopRange;
  bookmarks: readonly TimeBookmark[];
  onAdjustSubtitleOffset: (delta: number, reset?: boolean) => void;
  onSetLoopA: () => void;
  onSetLoopB: () => void;
  onClearLoop: () => void;
  onAddBookmark: () => void;
  onJumpBookmark: (seconds: number) => void;
  onDeleteBookmark: (id: string) => void;
}

export function LeftStudioPanel({
  width,
  engine, onClose, onSkip, onFrame,
  activeTrack,
  probedInfo,
  probingMedia,
  videoDimensions,
  duration,
  speed,
  volume,
  muted,
  activeSubtitle,
  subtitleOffset,
  abLoop,
  bookmarks,
  onAdjustSubtitleOffset,
  onSetLoopA,
  onSetLoopB,
  onClearLoop,
  onAddBookmark,
  onJumpBookmark,
  onDeleteBookmark,
}: LeftStudioPanelProps) {
  const resolvedWidth = probedInfo?.width ?? videoDimensions?.width;
  const resolvedHeight = probedInfo?.height ?? videoDimensions?.height;
  const resolvedSize = probedInfo?.fileSizeBytes ?? activeTrack?.sizeBytes;

  const videoStreamSummary = (() => {
    if (!activeTrack || activeTrack.audioOnly) return null;
    if (probedInfo?.videoCodec) {
      return `${probedInfo.videoCodec}${probedInfo.fps ? ` · ${probedInfo.fps} fps` : ''}`;
    }
    if (probingMedia) return 'Probing stream…';
    return `${activeTrack.extension} · ffprobe unavailable`;
  })();

  const audioStreamSummary = (() => {
    if (!activeTrack) return null;
    if (probedInfo?.audioCodec) {
      const parts = [probedInfo.audioCodec];
      if (probedInfo.sampleRateHz) {
        const khz = (probedInfo.sampleRateHz / 1000).toFixed(1).replace(/\.0$/, '');
        parts.push(`${khz} kHz`);
      }
      if (probedInfo.channels) {
        parts.push(probedInfo.channels === 2 ? 'Stereo' : probedInfo.channels === 1 ? 'Mono' : `${probedInfo.channels}ch`);
      }
      return parts.join(' · ');
    }
    if (probingMedia) return 'Probing stream…';
    if (probedInfo?.videoCodec) return 'No audio track';
    return activeTrack.audioOnly
      ? `${activeTrack.extension} · ffprobe unavailable`
      : 'ffprobe unavailable';
  })();

  const formattedOffset = (subtitleOffset >= 0 ? '+' : '') + subtitleOffset.toFixed(2) + 's';

  return (
    <aside className="ms-side-panel" style={{ width }} aria-label="Stream inspector and marks">
      <div className="ms-panel-header">
        <h2>Media inspector</h2>
        <ToolButton label="Close inspector" onClick={onClose}><IconClose size={18} /></ToolButton>
      </div>
      <div className="ms-inspector-wrap">
        <section className="ms-inspector-section" aria-label="Stream telemetry">
          <div className="ms-section-header">
            <h3 className="ms-section-title">Telemetry</h3>
            {probingMedia && <span className="ms-badge">Probing…</span>}
          </div>

          {!activeTrack ? (
            <span style={{ color: 'var(--ms-text-secondary)', fontSize: 12.5 }}>
              Open a video or audio file to inspect container, codec, resolution, and stream details.
            </span>
          ) : (
            <dl className="ms-kv-grid">
              <dt className="ms-kv-key">File</dt>
              <dd className="ms-kv-val" title={activeTrack.path}>
                {activeTrack.name}
              </dd>

              <dt className="ms-kv-key">Size</dt>
              <dd className="ms-kv-val">{formatBytes(resolvedSize)}</dd>

              <dt className="ms-kv-key">Duration</dt>
              <dd className="ms-kv-val">
                {duration > 0
                  ? formatTimePrecise(duration)
                  : probingMedia
                    ? 'Probing…'
                    : '—'}
              </dd>

              {!activeTrack.audioOnly && (
                <>
                  <dt className="ms-kv-key">Resolution</dt>
                  <dd className="ms-kv-val">
                    {resolvedWidth && resolvedHeight
                      ? `${resolvedWidth} × ${resolvedHeight}`
                      : probingMedia
                        ? 'Probing…'
                        : 'Detecting…'}
                  </dd>

                  <dt className="ms-kv-key">Video</dt>
                  <dd className="ms-kv-val">{videoStreamSummary}</dd>
                </>
              )}

              <dt className="ms-kv-key">Audio</dt>
              <dd className="ms-kv-val">{audioStreamSummary}</dd>

              {probedInfo?.bitrateKbps != null && (
                <>
                  <dt className="ms-kv-key">Bitrate</dt>
                  <dd className="ms-kv-val">{probedInfo.bitrateKbps} kbps</dd>
                </>
              )}

              <dt className="ms-kv-key">Output</dt>
              <dd className="ms-kv-val">
                {muted ? `Muted (${Math.round(volume * 100)}%)` : `${Math.round(volume * 100)}%`}
              </dd>

              <dt className="ms-kv-key">Speed</dt>
              <dd className="ms-kv-val">{formatSpeedLabel(speed)}</dd>

              <dt className="ms-kv-key">Captions</dt>
              <dd className="ms-kv-val">{activeSubtitle ? activeSubtitle.label : 'Off'}</dd>
            </dl>
          )}
        </section>

        <dl className="ms-kv-grid"><EngineStatus engine={engine} /></dl>
        <section className="ms-inspector-section" aria-label="Caption sync offset">
          <div className="ms-section-header">
            <h3 className="ms-section-title">Caption sync</h3>
            <span className="ms-badge">{formattedOffset}</span>
          </div>
          <div className="ms-sync-buttons">
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              style={{ flex: 1 }}
              disabled={!activeSubtitle}
              onClick={() => onAdjustSubtitleOffset(-0.1)}
            >
              −0.1s
            </button>
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              disabled={!activeSubtitle || Math.abs(subtitleOffset) < 0.01}
              onClick={() => onAdjustSubtitleOffset(0, true)}
            >
              Reset
            </button>
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              style={{ flex: 1 }}
              disabled={!activeSubtitle}
              onClick={() => onAdjustSubtitleOffset(0.1)}
            >
              +0.1s
            </button>
          </div>
        </section>

        <section className="ms-inspector-section" aria-label="A-B loop and timecode marks">
          <div className="ms-section-header">
            <h3 className="ms-section-title">A–B loop &amp; marks</h3>
            {abLoop.pointA !== null && (
              <span className="ms-badge ms-badge-accent">
                {formatTimePrecise(abLoop.pointA)} –{' '}
                {abLoop.pointB !== null ? formatTimePrecise(abLoop.pointB) : '…'}
              </span>
            )}
          </div>

          <div className="ms-sync-buttons">
            <button
              type="button"
              className={`ms-btn ms-btn-compact ${abLoop.pointA !== null ? 'ms-btn-active' : ''}`}
              style={{ flex: 1 }}
              disabled={!activeTrack}
              onClick={onSetLoopA}
              title="Set loop start ([)"
            >
              Set A
            </button>
            <button
              type="button"
              className={`ms-btn ms-btn-compact ${abLoop.pointB !== null ? 'ms-btn-active' : ''}`}
              style={{ flex: 1 }}
              disabled={!activeTrack}
              onClick={onSetLoopB}
              title="Set loop end (])"
            >
              Set B
            </button>
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              disabled={abLoop.pointA === null && abLoop.pointB === null}
              onClick={onClearLoop}
              title="Clear A-B loop (\)"
            >
              Clear
            </button>
          </div>

          <div className="ms-sync-buttons">
            <ToolButton disabled={!duration} label="Step back 5 seconds" onClick={() => onSkip(-5)}><IconStepBack /></ToolButton>
            <ToolButton disabled={!duration || activeTrack?.audioOnly} label="Next frame" onClick={onFrame}><IconFrameStep /></ToolButton>
            <ToolButton disabled={!duration} label="Step forward 5 seconds" onClick={() => onSkip(5)}><IconStepForward /></ToolButton>
          </div>
          <button
            type="button"
            className="ms-btn"
            disabled={!activeTrack}
            onClick={onAddBookmark}
            title="Bookmark current timestamp (B)"
          >
            <IconBookmark size={13} />
            <span>Add mark at playhead</span>
          </button>

          {bookmarks.length > 0 && (
            <ul className="ms-track-list" aria-label="Timecode bookmarks">
              {bookmarks.map((bm) => (
                <li key={bm.id} className="ms-track-item" style={{ minHeight: 32 }}>
                  <button
                    type="button"
                    className="ms-track-main"
                    style={{ minHeight: 28 }}
                    onClick={() => onJumpBookmark(bm.timeSecs)}
                    aria-label={`Jump to ${bm.label} at ${formatTimePrecise(bm.timeSecs)}`}
                  >
                    <span
                      className="ms-track-num"
                      style={{ width: 'auto', color: 'var(--ms-accent-hover)' }}
                    >
                      {formatTimePrecise(bm.timeSecs)}
                    </span>
                    <span className="ms-track-name" style={{ flex: 1 }}>
                      {bm.label}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="ms-mini-btn ms-mini-btn-danger"
                    aria-label={`Remove ${bm.label}`}
                    title={`Remove ${bm.label}`}
                    onClick={() => onDeleteBookmark(bm.id)}
                  >
                    <IconClose size={12} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
    </aside>
  );
}
