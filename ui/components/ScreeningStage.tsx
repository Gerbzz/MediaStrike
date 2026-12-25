import React, { useEffect, useState } from 'react';
import type { MediaTrackItem } from '../core/playerCore';
import {
  IconAlert,
  IconClose,
  IconFilePlus,
  IconFolderOpen,
  MediaStrikeBrandMark,
} from './Icons';

interface ScreeningStageProps {
  mediaRef: React.RefObject<HTMLVideoElement | null>;
  activeTrack: MediaTrackItem | null;
  playing: boolean;
  focusView: boolean;
  activeCues: readonly string[];
  error: string | null;
  dragActive: boolean;
  onDismissError: () => void;
  onTogglePlay: () => void;
  onToggleFocus: () => void;
  onOpenFiles: () => void;
  onBrowseFolder: () => void;
  onLoadedMetadata: () => void;
  onTimeUpdate: () => void;
  onProgress: () => void;
  onEnded: () => void;
  onMediaError: () => void;
  onPlayStateChange: (isPlaying: boolean) => void;
}

const SUPPORTED_BADGES = ['MP4', 'MKV', 'WebM', 'AVI', 'MOV', 'FLAC', 'WAV', 'MP3', 'SRT / VTT'];

export function ScreeningStage({
  mediaRef,
  activeTrack,
  playing,
  focusView,
  activeCues,
  error,
  dragActive,
  onDismissError,
  onTogglePlay,
  onToggleFocus,
  onOpenFiles,
  onBrowseFolder,
  onLoadedMetadata,
  onTimeUpdate,
  onProgress,
  onEnded,
  onMediaError,
  onPlayStateChange,
}: ScreeningStageProps) {
  const [audioBars, setAudioBars] = useState<number[]>(() =>
    Array.from({ length: 24 }, (_, i) => 14 + ((i * 7) % 18)),
  );

  useEffect(() => {
    if (!activeTrack?.audioOnly || !playing) return;
    const timer = window.setInterval(() => {
      const t = performance.now() / 160;
      setAudioBars(
        Array.from({ length: 24 }, (_, idx) => {
          const wave =
            Math.sin(t + idx * 0.45) * 0.5 +
            Math.cos(t * 1.35 - idx * 0.3) * 0.35 +
            0.55;
          return Math.round(10 + Math.min(1, Math.max(0.12, wave)) * 38);
        }),
      );
    }, 85);
    return () => window.clearInterval(timer);
  }, [activeTrack?.audioOnly, playing]);

  return (
    <main
      className={`ms-stage ${focusView ? 'ms-stage-focus' : ''}`}
      aria-label="Media screening stage"
      onDoubleClick={() => {
        if (activeTrack) onToggleFocus();
      }}
    >
      {error && (
        <div className="ms-error-banner" role="alert">
          <IconAlert size={16} />
          <span style={{ flex: 1 }}>{error}</span>
          <button
            type="button"
            className="ms-mini-btn"
            aria-label="Dismiss message"
            onClick={onDismissError}
          >
            <IconClose size={14} />
          </button>
        </div>
      )}

      {dragActive && (
        <div className="ms-drop-overlay">
          <MediaStrikeBrandMark className="ms-empty-logo" />
          <strong style={{ fontSize: 16 }}>Drop media or subtitle files to load</strong>
          <span style={{ color: 'var(--ms-text-secondary)', fontSize: 12.5 }}>
            Video and audio files join the session queue · .srt and .vtt attach to the current clip
          </span>
        </div>
      )}

      {activeTrack ? (
        <div
          className="ms-video-frame-wrap"
          onClick={(e) => {
            if ((e.target as HTMLElement).closest('button')) return;
            onTogglePlay();
          }}
        >
          <video
            ref={mediaRef}
            src={activeTrack.mediaUrl}
            className="ms-video-el"
            style={{
              display: activeTrack.audioOnly ? 'none' : 'block',
            }}
            playsInline
            onLoadedMetadata={onLoadedMetadata}
            onTimeUpdate={onTimeUpdate}
            onProgress={onProgress}
            onEnded={onEnded}
            onError={onMediaError}
            onPlay={() => onPlayStateChange(true)}
            onPause={() => onPlayStateChange(false)}
          />

          {activeTrack.audioOnly && (
            <div className="ms-audio-stage">
              <MediaStrikeBrandMark className="ms-empty-logo" />
              <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxWidth: '100%' }}>
                <span className="ms-badge" style={{ alignSelf: 'center', marginBottom: 4 }}>
                  <span className="ms-badge-dot" />
                  Audio screening · {activeTrack.extension}
                </span>
                <strong
                  style={{
                    fontSize: 16,
                    overflow: 'hidden',
                    textOverflow: 'ellipsis',
                    whiteSpace: 'nowrap',
                  }}
                >
                  {activeTrack.name}
                </strong>
              </div>
              <div className="ms-spectrum-bars" aria-hidden="true">
                {audioBars.map((h, i) => (
                  <div
                    key={i}
                    className="ms-spectrum-bar"
                    style={{
                      height: `${playing ? h : 10}px`,
                      opacity: playing ? 0.92 : 0.35,
                    }}
                  />
                ))}
              </div>
            </div>
          )}

          {activeCues.length > 0 && (
            <div className="ms-subtitle-overlay" aria-live="polite">
              {activeCues.join('\n')}
            </div>
          )}
        </div>
      ) : (
        <div className="ms-empty-card">
          <MediaStrikeBrandMark className="ms-empty-logo" />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, alignItems: 'center' }}>
            <h1 className="ms-empty-title">MediaStrike</h1>
            <p className="ms-empty-desc">
              Open local video or audio files, drop clips onto the stage, or browse a folder for back-to-back review.
            </p>
          </div>

          <div className="ms-empty-actions">
            <button
              type="button"
              className="ms-btn ms-btn-primary"
              style={{ height: 34, padding: '0 16px' }}
              onClick={onOpenFiles}
            >
              <IconFilePlus size={15} />
              <span>Open files</span>
            </button>
            <button
              type="button"
              className="ms-btn"
              style={{ height: 34, padding: '0 14px' }}
              onClick={onBrowseFolder}
            >
              <IconFolderOpen size={15} />
              <span>Browse folder</span>
            </button>
          </div>

          <div className="ms-format-strip" aria-label="Supported formats">
            {SUPPORTED_BADGES.map((fmt) => (
              <span key={fmt} className="ms-badge">
                {fmt}
              </span>
            ))}
          </div>

          <div className="ms-shortcut-hints">
            <div>
              <kbd className="ms-kbd">Ctrl+O</kbd>
              <span>Open media</span>
            </div>
            <div>
              <kbd className="ms-kbd">Space</kbd>
              <span>Play / Pause</span>
            </div>
            <div>
              <kbd className="ms-kbd">← / →</kbd>
              <span>Seek 5s</span>
            </div>
            <div>
              <kbd className="ms-kbd">F11</kbd>
              <span>Focus view</span>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}
