import type { CSSProperties } from 'react';
import type { ProbedMediaInfo } from '../core/bridge';
import type { SubtitleSource } from '../core/playerCore';
import {
  ASPECT_RATIOS, EQ_PRESETS, FLAT_EQ, FREQUENCIES, ORIGINAL_VIDEO, applyPreset, clockLabel,
  type Equalizer, type VideoEffects,
} from '../core/studioCore';
import { IconClose, IconFilePlus, IconSnapshot, ToolButton } from './Icons';

const tabs = { audio: 'Audio EQ', video: 'Video effects', subtitles: 'Subtitles' };
export type EffectsTab = keyof typeof tabs;

interface Props {
  tab: EffectsTab;
  onTab: (tab: EffectsTab) => void;
  onClose: () => void;
  width: number;
  eq: Equalizer;
  onEQ: (settings: Equalizer) => void;
  audioUnavailable: boolean;
  video: VideoEffects;
  onVideo: (effects: VideoEffects) => void;
  onSnapshot: () => void;
  canCapture: boolean;
  hasMedia: boolean;
  active: SubtitleSource | null;
  tracks: SubtitleSource[];
  embedded: ProbedMediaInfo['embeddedSubtitles'];
  extracting: boolean;
  onLoad: () => void;
  onSelect: (id: string | null) => void;
  onExtract: (index: number, label: string) => void;
  offset: number;
  onOffset: (seconds: number) => void;
  fontSize: number;
  onFont: (size: number) => void;
  opacity: number;
  onOpacity: (opacity: number) => void;
  position: number;
  onSeek: (seconds: number) => void;
}

function db(value: number) {
  return (value > 0 ? '+' : '') + value;
}

function Slider({ label, min, max, step = 1, value, onChange, suffix, disabled }: {
  label: string; min: number; max: number; step?: number; value: number;
  onChange: (value: number) => void; suffix: string; disabled?: boolean;
}) {
  return (
    <label className="ms-adjust">
      <span>{label}<output>{step < 1 ? value.toFixed(2) : value}{suffix}</output></span>
      <input type="range" aria-label={label} min={min} max={max} step={step} value={value} disabled={disabled}
        style={{ '--amount': `${100 * (value - min) / (max - min)}%` } as CSSProperties}
        onChange={(e) => onChange(e.target.valueAsNumber)} />
    </label>
  );
}

function AudioEqualizer({ eq, onEQ, audioUnavailable }: Pick<Props, 'eq' | 'onEQ' | 'audioUnavailable'>) {
  const preset = Object.entries(EQ_PRESETS).find(([, values]) => values.every((g, i) => g === eq.gains[i]))?.[0];
  return (
    <>
      <div className="ms-section-header">
        <h3>Equalizer</h3>
        <button className="ms-switch" role="switch" aria-label="Enable equalizer" aria-checked={eq.enabled}
          onClick={() => onEQ({ ...eq, enabled: !eq.enabled })}>{eq.enabled ? 'On' : 'Bypassed'}<i /></button>
      </div>
      {audioUnavailable && <p role="status">Direct playback is active. Web Audio effects are unavailable for this source.</p>}
      <label className="ms-select-row">Preset
        <select aria-label="Equalizer preset" value={preset ?? 'Custom'}
          onChange={(e) => onEQ(applyPreset(e.target.value as keyof typeof EQ_PRESETS))}>
          {!preset && <option disabled>Custom</option>}
          {Object.keys(EQ_PRESETS).map((name) => <option key={name}>{name}</option>)}
        </select>
      </label>
      <Slider label="Preamp" min={-12} max={12} value={eq.preamp} suffix=" dB"
        onChange={(preamp) => onEQ({ ...eq, enabled: true, preamp })} />
      <div className="ms-bands" role="group" aria-label="Ten frequency bands in decibels">
        <div className="ms-db-scale"><span>+12</span><span>0</span><span>−12</span></div>
        {FREQUENCIES.map((hz, i) => (
          <label key={hz}>
            <output>{db(eq.gains[i])}</output>
            <input type="range" aria-label={`${hz} Hz`} aria-orientation="vertical"
              min={-12} max={12} step={1} value={eq.gains[i]} aria-valuetext={`${db(eq.gains[i])} dB`}
              style={{ '--amount': `${(eq.gains[i] + 12) / 24 * 100}%` } as CSSProperties}
              onChange={(e) => {
                const gains = [...eq.gains];
                gains[i] = e.target.valueAsNumber;
                onEQ({ ...eq, enabled: true, gains });
              }} />
            {hz < 1000 ? hz : hz / 1000 + 'k'}
          </label>
        ))}
      </div>
      <div className="ms-section-header">
        <span>Frequency (Hz)</span>
        <button className="ms-btn" onClick={() => onEQ({ ...FLAT_EQ, enabled: eq.enabled })}>Reset EQ</button>
      </div>
    </>
  );
}

const adjustments = [
  ['brightness', 'Brightness', 50, 150, '%'], ['contrast', 'Contrast', 50, 150, '%'],
  ['saturation', 'Saturation', 0, 200, '%'], ['hue', 'Hue', -180, 180, '°'],
  ['crop', 'Crop zoom', 0, 100, '%'],
] as const;

function PictureControls({ video, onVideo, onSnapshot, canCapture }: Pick<Props, 'video' | 'onVideo' | 'onSnapshot' | 'canCapture'>) {
  return (
    <>
      <div className="ms-section-header"><h3>Picture</h3>
        <button className="ms-btn" onClick={() => onVideo(ORIGINAL_VIDEO)}>Reset video</button>
      </div>
      {adjustments.map(([key, label, min, max, suffix]) => (
        <Slider key={key} {...{ label, min, max, suffix }} value={video[key]}
          onChange={(value) => onVideo({ ...video, [key]: value })} />
      ))}
      <label className="ms-select-row">Aspect ratio
        <select value={video.aspect} onChange={(e) => onVideo({ ...video, aspect: e.target.value as VideoEffects['aspect'] })}>
          {ASPECT_RATIOS.map((aspect) => <option key={aspect}>{aspect}</option>)}
        </select>
      </label>
      <div className="ms-sync-buttons">
        <button className="ms-btn" aria-pressed={video.flipH} onClick={() => onVideo({ ...video, flipH: !video.flipH })}>Flip horizontal</button>
        <button className="ms-btn" aria-pressed={video.flipV} onClick={() => onVideo({ ...video, flipV: !video.flipV })}>Flip vertical</button>
      </div>
      <button className="ms-btn" disabled={!canCapture} onClick={onSnapshot}><IconSnapshot />Frame snapshot (PNG)</button>
    </>
  );
}

function Captions({ active, hasMedia, tracks, embedded, extracting, onSelect, onExtract, onLoad,
  offset, onOffset, fontSize, onFont, opacity, onOpacity, position, onSeek }: Props) {
  const shifted = position - offset;
  const cues = active?.cues ?? [];
  const idx = cues.findIndex((cue) => cue.endSecs >= shifted);
  const start = Math.max(0, (idx < 0 ? cues.length : idx) - 2);
  return (
    <>
      <h3>Subtitles &amp; sync</h3>
      <button className="ms-btn" disabled={!hasMedia} onClick={onLoad}><IconFilePlus />Load SRT or VTT</button>
      <label className="ms-select-row">Track
        <select disabled={extracting || !hasMedia} value={active?.id ?? ''} onChange={(e) => {
          const value = e.target.value;
          const stream = embedded.find((t) => value === `extract-${t.streamIndex}`);
          if (stream) onExtract(stream.streamIndex, stream.label);
          else onSelect(value || null);
        }}>
          <option value="">Off</option>
          {tracks.map((t) => <option value={t.id} key={t.id}>{t.label}</option>)}
          {embedded.filter((t) => !tracks.some((s) => s.id === `emb-${t.streamIndex}`)).map((t) =>
            <option key={t.streamIndex} value={`extract-${t.streamIndex}`}>{t.label}</option>)}
        </select>
      </label>
      <Slider label="Subtitle delay" min={-5} max={5} step={0.05} suffix=" s" value={offset} disabled={!active} onChange={onOffset} />
      <div className="ms-sync-buttons">
        <button className="ms-btn" disabled={!active || offset <= -5} onClick={() => onOffset(offset - 0.05)}>−50 ms</button>
        <button className="ms-btn" disabled={!active || !offset} onClick={() => onOffset(0)}>Reset</button>
        <button className="ms-btn" disabled={!active || offset >= 5} onClick={() => onOffset(offset + 0.05)}>+50 ms</button>
      </div>
      <Slider label="Font size" min={14} max={52} suffix=" px" value={fontSize} onChange={onFont} />
      <Slider label="Background opacity" min={0} max={100} suffix="%" value={opacity} onChange={onOpacity} />
      <section aria-label="Live cue preview">
        <h3>Cue preview</h3>
        {!active && <p>Select a subtitle track to preview timed cues.</p>}
        {cues.slice(start, start + 8).map((cue, i) =>
          <button className="ms-cue" key={start + i} aria-current={shifted >= cue.startSecs && shifted <= cue.endSecs}
            onClick={() => onSeek(cue.startSecs + offset)}>
            <time>{clockLabel(cue.startSecs + offset)}</time><span>{cue.text}</span>
          </button>)}
      </section>
    </>
  );
}

export function EffectsDrawer(props: Props) {
  return (
    <aside className="ms-side-panel ms-effects" style={{ width: props.width }} aria-label="Studio effects">
      <div className="ms-panel-header">
        <h2>Studio effects</h2>
        <ToolButton label="Close effects" onClick={props.onClose}><IconClose size={18} /></ToolButton>
      </div>
      <div className="ms-tabs" role="group" aria-label="Studio tools">
        {(Object.keys(tabs) as EffectsTab[]).map((key) =>
          <button key={key} aria-pressed={props.tab === key} onClick={() => props.onTab(key)}>{tabs[key]}</button>)}
      </div>
      <div key={props.tab} className="ms-effects-body">
        {props.tab === 'audio' ? <AudioEqualizer {...props} /> :
          props.tab === 'video' ? <PictureControls {...props} /> : <Captions {...props} />}
      </div>
    </aside>
  );
}
