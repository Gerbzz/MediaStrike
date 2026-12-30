import React, { useEffect, useRef, useState } from 'react';
import { useAudioGraph, useHls } from '../core/media';
import { aspectRatio, isHls, videoFilter, type Equalizer, type VideoEffects } from '../core/studioCore';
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
  effects: VideoEffects;
  eq: Equalizer;
  fontSize: number;
  opacity: number;
  onAudioUnavailable: (unavailable: boolean) => void;
  onStreamError: (message: string) => void;
  muted: boolean;
  focusView: boolean;
  videoDimensions: { width: number; height: number } | null;
  activeCues: readonly string[];
  onTogglePlay: () => void;
  onToggleFocus: () => void;
  onOpenFiles: () => void;
  onBrowseFolder: () => void;
  onDurationChange: (duration: number) => void;
  onLoadedMetadata: () => void;
  onTimeUpdate: () => void;
  onProgress: () => void;
  onEnded: () => void;
  onMediaError: () => void;
  onPlayStateChange: (isPlaying: boolean) => void;
}

const SUPPORTED_BADGES = ['MP4', 'WebM', 'MKV', 'MOV', 'FLAC', 'WAV', 'MP3', 'OPUS', 'SRT / VTT'];
const SPECTRUM_BANDS = 24;
const IDLE_BARS: number[] = Array.from({ length: SPECTRUM_BANDS }, () => 4);

function sampleLogSpectrum(
  bins: Uint8Array,
  sampleRate: number,
  fftSize: number,
): { bars: number[]; energy: number; peakDb: number | null } {
  const binCount = bins.length;
  const binHz = sampleRate / fftSize;
  const minHz = 60;
  const maxHz = Math.min(14000, sampleRate * 0.45);
  const ratio = maxHz / minHz;

  const bars: number[] = new Array(SPECTRUM_BANDS);
  let energySum = 0;
  let maxVal = 0;

  for (let band = 0; band < SPECTRUM_BANDS; band++) {
    const fStart = minHz * Math.pow(ratio, band / SPECTRUM_BANDS);
    const fEnd = minHz * Math.pow(ratio, (band + 1) / SPECTRUM_BANDS);
    const startIdx = Math.max(1, Math.min(binCount - 1, Math.floor(fStart / binHz)));
    const endIdx = Math.max(startIdx + 1, Math.min(binCount, Math.ceil(fEnd / binHz)));

    let sum = 0;
    let peak = 0;
    for (let i = startIdx; i < endIdx; i++) {
      const v = bins[i];
      sum += v;
      if (v > peak) peak = v;
    }
    const avg = sum / Math.max(1, endIdx - startIdx);
    const level = Math.max(avg, peak * 0.8) / 255;
    if (level > maxVal) maxVal = level;
    energySum += level;
    bars[band] = Math.round(4 + level * 42);
  }

  const energy = Math.round((energySum / SPECTRUM_BANDS) * 100);
  const peakDb = maxVal > 0.004 ? Math.max(-60, Math.round(20 * Math.log10(maxVal))) : null;
  return { bars, energy, peakDb };
}

export function ScreeningStage({
  mediaRef,
  activeTrack,
  playing,
  effects, eq, fontSize, opacity, onAudioUnavailable, onStreamError,
  muted,
  focusView,
  videoDimensions,
  activeCues,
  onTogglePlay,
  onToggleFocus,
  onOpenFiles,
  onBrowseFolder,
  onLoadedMetadata, onDurationChange,
  onTimeUpdate,
  onProgress,
  onEnded,
  onMediaError,
  onPlayStateChange,
}: ScreeningStageProps) {
  const frameWrapRef = useRef<HTMLDivElement | null>(null);
  const clickTimerRef = useRef<number | null>(null);

  const [audioBars, setAudioBars] = useState<number[]>(IDLE_BARS);
  const [spectrumEnergy, setSpectrumEnergy] = useState<number>(0);
  const [peakDb, setPeakDb] = useState<number | null>(null);
  const [directId, setDirectId] = useState<string | null>(null);
  const direct = directId === activeTrack?.id;
  const src = useHls(mediaRef, activeTrack, onStreamError);
  const graph = useAudioGraph(mediaRef, activeTrack?.id, playing, eq, direct, onAudioUnavailable);
  const analyserAvailable = !playing || Boolean(graph);
  const [wrapSize, setWrapSize] = useState<{ width: number; height: number } | null>(null);

  // Measure screening stage wrap so picture box hugs the rendered video frame exactly
  useEffect(() => {
    const el = frameWrapRef.current;
    if (!el) return;
    const update = () => {
      const style = window.getComputedStyle(el);
      const padX = (parseFloat(style.paddingLeft) || 0) + (parseFloat(style.paddingRight) || 0);
      const padY = (parseFloat(style.paddingTop) || 0) + (parseFloat(style.paddingBottom) || 0);
      setWrapSize({
        width: Math.max(0, el.clientWidth - padX),
        height: Math.max(0, el.clientHeight - padY),
      });
    };
    update();
    if (typeof ResizeObserver !== 'undefined') {
      const ro = new ResizeObserver(update);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener('resize', update);
    return () => window.removeEventListener('resize', update);
  }, [activeTrack?.id, focusView]);

  // Real Web Audio AnalyserNode FFT sampling for audio-only screening stage
  useEffect(() => {
    const el = mediaRef.current;
    if (!activeTrack?.audioOnly || !el) {
      setAudioBars(IDLE_BARS);
      setSpectrumEnergy(0);
      setPeakDb(null);
      return;
    }

    if (!playing || muted) {
      setAudioBars(IDLE_BARS);
      setSpectrumEnergy(0);
      setPeakDb(null);
      return;
    }

    if (!graph) return;

    const reducedMotion =
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    let rafId = 0;
    let lastSampleTime = 0;
    const sampleIntervalMs = reducedMotion ? 260 : 32;

    const tick = (now: number) => {
      if (now - lastSampleTime >= sampleIntervalMs) {
        lastSampleTime = now;
        if (graph.ctx.state === 'running' && !el.paused && !el.muted) {
          graph.analyser.getByteFrequencyData(graph.bins);
          const { bars, energy, peakDb: db } = sampleLogSpectrum(
            graph.bins,
            graph.ctx.sampleRate,
            graph.analyser.fftSize,
          );
          setAudioBars(bars);
          setSpectrumEnergy(energy);
          setPeakDb(db);
        } else {
          setAudioBars(IDLE_BARS);
          setSpectrumEnergy(0);
          setPeakDb(null);
        }
      }
      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => {
      window.cancelAnimationFrame(rafId);
    };
  }, [activeTrack?.audioOnly, activeTrack?.id, mediaRef, playing, muted, graph]);

  // Clear pending single-click play timer on unmount
  useEffect(() => {
    return () => {
      if (clickTimerRef.current !== null) {
        window.clearTimeout(clickTimerRef.current);
      }
    };
  }, []);

  // Compute exact fitted video picture dimensions for video-anchored subtitles
  let pictureStyle: React.CSSProperties | undefined;
  if (
    activeTrack &&
    !activeTrack.audioOnly &&
    videoDimensions &&
    videoDimensions.width > 0 &&
    videoDimensions.height > 0 &&
    wrapSize &&
    wrapSize.width > 0 &&
    wrapSize.height > 0
  ) {
    const ratio = effects.aspect === 'Fill' ? wrapSize.width / wrapSize.height
      : aspectRatio(effects, videoDimensions.width, videoDimensions.height);
    pictureStyle = {
      width: Math.min(wrapSize.width, wrapSize.height * ratio),
      height: Math.min(wrapSize.height, wrapSize.width / ratio),
    };
  }

  return (
    <main
      className={`ms-stage ${focusView ? 'ms-stage-focus' : ''}`}
      aria-label="Media screening stage"
      style={{ '--caption-size': `${fontSize}px`, '--caption-bg': `rgb(0 0 0 / ${opacity}%)` } as React.CSSProperties}
      onDoubleClick={(e) => {
        if (clickTimerRef.current !== null) {
          window.clearTimeout(clickTimerRef.current);
          clickTimerRef.current = null;
        }
        if (
          (e.target as HTMLElement).closest(
            'button, .ms-subtitle-overlay, .ms-audio-title, .ms-spectrum-meta',
          )
        ) {
          return;
        }
        if (activeTrack) onToggleFocus();
      }}
    >
      {activeTrack ? (
        <div
          ref={frameWrapRef}
          className="ms-video-frame-wrap"
          onClick={(e) => {
            if (
              (e.target as HTMLElement).closest(
                'button, .ms-subtitle-overlay, .ms-audio-title, .ms-spectrum-meta',
              )
            ) {
              return;
            }
            if (e.detail >= 2) {
              if (clickTimerRef.current !== null) {
                window.clearTimeout(clickTimerRef.current);
                clickTimerRef.current = null;
              }
              return;
            }
            if (clickTimerRef.current !== null) {
              window.clearTimeout(clickTimerRef.current);
            }
            clickTimerRef.current = window.setTimeout(() => {
              clickTimerRef.current = null;
              onTogglePlay();
            }, 190);
          }}
        >
          <div
            className="ms-video-picture-box"
            style={activeTrack.audioOnly ? { display: 'none' } : pictureStyle}
          >
            <video
              key={activeTrack.id + (direct ? '-direct' : '')}
              ref={mediaRef}
              crossOrigin={direct ? undefined : 'anonymous'}
              src={src}
              className="ms-video-el"
              style={{
                filter: videoFilter(effects),
                transform: `scale(${effects.flipH ? -1 : 1}, ${effects.flipV ? -1 : 1}) scale(${1 + effects.crop / 100})`,
              }}
              playsInline
              onLoadedMetadata={onLoadedMetadata}
              onTimeUpdate={onTimeUpdate}
              onProgress={onProgress}
              onEnded={onEnded}
              onDurationChange={(e) => {
                if (isHls(activeTrack.mediaUrl) && e.currentTarget.readyState >= 1) {
                  onDurationChange(e.currentTarget.duration);
                }
              }}
              onError={() => {
                // A server may allow direct playback but deny Web Audio / canvas access.
                if (!direct && /^https?:/i.test(activeTrack.path) && !isHls(activeTrack.path)) {
                  setDirectId(activeTrack.id);
                } else onMediaError();
              }}
              onPlay={() => onPlayStateChange(true)}
              onPause={() => onPlayStateChange(false)}
            />

            {!activeTrack.audioOnly && activeCues.length > 0 && (
              <div className="ms-subtitle-overlay" aria-live="polite">
                {activeCues.join('\n')}
              </div>
            )}
          </div>

          {activeTrack.audioOnly && (
            <div className="ms-audio-stage">
              <MediaStrikeBrandMark className="ms-empty-logo" />
              <h2 className="ms-audio-title" title={activeTrack.name}>
                {activeTrack.name}
              </h2>

              <div className="ms-spectrum-frame">
                <div
                  className="ms-spectrum-bars"
                  role="img"
                  aria-label={
                    !analyserAvailable
                      ? 'Audio spectrum unavailable'
                      : playing && !muted
                        ? `Live 24-band audio spectrum, signal energy ${spectrumEnergy} percent`
                        : muted
                          ? 'Audio spectrum muted'
                          : 'Audio spectrum paused'
                  }
                  data-spectrum-energy={String(spectrumEnergy)}
                  data-spectrum-state={
                    !analyserAvailable
                      ? 'unavailable'
                      : muted
                        ? 'muted'
                        : playing
                          ? spectrumEnergy > 0
                            ? 'signal'
                            : 'silent'
                          : 'paused'
                  }
                >
                  {audioBars.map((h, i) => (
                    <div
                      key={i}
                      className="ms-spectrum-bar"
                      style={{
                        height: `${h}px`,
                        opacity: playing && !muted && spectrumEnergy > 0 ? 0.94 : 0.34,
                      }}
                    />
                  ))}
                </div>
                <div className="ms-spectrum-meta">
                  <span>
                    {activeTrack.extension} ·{' '}
                    {!analyserAvailable
                      ? 'Spectrum unavailable'
                      : muted
                        ? 'Output muted'
                        : playing
                          ? spectrumEnergy > 0
                            ? 'Live 24-band FFT'
                            : 'Silent signal'
                          : 'Paused'}
                  </span>
                  <span>{peakDb !== null ? `Peak ${peakDb} dB` : 'Quiet'}</span>
                </div>
              </div>

              {activeCues.length > 0 && (
                <div
                  className="ms-subtitle-overlay"
                  style={{ position: 'static', transform: 'none', maxWidth: '100%' }}
                  aria-live="polite"
                >
                  {activeCues.join('\n')}
                </div>
              )}
            </div>
          )}
        </div>
      ) : (
        <div className="ms-empty-card">
          <MediaStrikeBrandMark className="ms-empty-logo" />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, alignItems: 'center' }}>
            <h1 className="ms-empty-title">MediaStrike</h1>
            <p className="ms-empty-desc">Drop a video or audio file here to start playing.</p>
          </div>

          <div className="ms-empty-actions">
            <button
              type="button"
              className="ms-btn ms-btn-primary ms-btn-hero"
              onClick={onOpenFiles}
            >
              <IconFilePlus size={15} />
              <span>Open files</span>
            </button>
            <button
              type="button"
              className="ms-btn ms-btn-hero"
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
            <div className="ms-shortcut-hint-item">
              <kbd className="ms-kbd">Ctrl+O</kbd>
              <span>Open media</span>
            </div>
            <div className="ms-shortcut-hint-item">
              <kbd className="ms-kbd">Space</kbd>
              <span>Play / Pause</span>
            </div>
            <div className="ms-shortcut-hint-item">
              <kbd className="ms-kbd">J / L</kbd>
              <span>Seek 5s</span>
            </div>
            <div className="ms-shortcut-hint-item">
              <kbd className="ms-kbd">F11</kbd>
              <span>Focus view</span>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}

export function StudioNotices({ error, dragActive, onDismissError }: {
  error: string | null; dragActive: boolean; onDismissError: () => void;
}) {
  return (
    <>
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
    </>
  );
}
