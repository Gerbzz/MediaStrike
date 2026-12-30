import { useEffect, useState, type RefObject } from 'react';
import { fetchMediaContentLength } from './bridge';
import type { MediaTrackItem } from './playerCore';
import { aspectRatio, FREQUENCIES, isHls, videoFilter, type Equalizer, type VideoEffects } from './studioCore';

type VideoRef = RefObject<HTMLVideoElement | null>;

export function useHls(video: VideoRef, track: MediaTrackItem | null, fail: (message: string) => void) {
  const url = track?.mediaUrl;
  const playlist = url && isHls(url) ? url : null;
  useEffect(() => {
    const el = video.current;
    if (!el || !playlist) return;
    if (el.canPlayType('application/vnd.apple.mpegurl')) {
      el.src = playlist;
      return;
    }
    let cancelled = false;
    let client: import('hls.js').default | undefined;
    void import('hls.js/light').then(({ default: Hls }) => {
      if (cancelled) return;
      if (!Hls.isSupported()) {
        fail('HLS playback is unavailable in this WebView.');
        return;
      }
      client = new Hls({ enableWorker: false });
      client.on(Hls.Events.ERROR, (_, error) => {
        if (cancelled || !error.fatal) return;
        client?.destroy();
        client = undefined;
        fail('Could not play this HLS stream. Check the playlist, codecs and cross-origin access.');
      });
      client.loadSource(playlist);
      client.attachMedia(el);
    }).catch(() => {
      if (!cancelled) fail('Could not start the HLS player.');
    });
    return () => {
      cancelled = true;
      client?.destroy();
    };
  }, [playlist, track?.id, video, fail]);
  return playlist ? undefined : url;
}

function buildGraph(el: HTMLMediaElement) {
  const ctx = new AudioContext();
  try {
    const gain = ctx.createGain();
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 512;
    analyser.smoothingTimeConstant = 0.78;
    const filters = FREQUENCIES.map((frequency, i) => {
      const filter = ctx.createBiquadFilter();
      filter.type = i === 0 ? 'lowshelf' : i === FREQUENCIES.length - 1 ? 'highshelf' : 'peaking';
      filter.frequency.value = frequency;
      filter.Q.value = 1.4;
      return filter;
    });
    filters.reduce((prev: AudioNode, filter) => prev.connect(filter), gain)
      .connect(analyser).connect(ctx.destination);
    // Attach the media element last. Until then its native audio path is intact.
    ctx.createMediaElementSource(el).connect(gain);
    return { ctx, gain, filters, analyser, bins: new Uint8Array(analyser.frequencyBinCount) };
  } catch (error) {
    void ctx.close();
    throw error;
  }
}

export function useAudioGraph(
  ref: VideoRef, trackId: string | undefined, playing: boolean, eq: Equalizer,
  direct: boolean, onUnavailable: (unavailable: boolean) => void,
) {
  const [graph, setGraph] = useState<ReturnType<typeof buildGraph>>();
  // One graph per mounted media element, shared by the equalizer and spectrum.
  useEffect(() => {
    const el = ref.current;
    onUnavailable(direct);
    if (!el || direct) return;
    let attached: ReturnType<typeof buildGraph> | undefined;
    const start = () => {
      try {
        attached = buildGraph(el);
        setGraph(attached);
      } catch {
        onUnavailable(true);
      }
    };
    el.addEventListener('playing', start, { once: true });
    return () => {
      el.removeEventListener('playing', start);
      if (attached) void attached.ctx.close();
      setGraph(undefined);
    };
  }, [trackId, ref, direct, onUnavailable]);

  useEffect(() => {
    if (!graph || graph.ctx.state === 'closed') return;
    const { ctx, gain, filters } = graph;
    if (playing && ctx.state === 'suspended') void ctx.resume().catch(() => onUnavailable(true));
    gain.gain.setTargetAtTime(eq.enabled ? 10 ** (eq.preamp / 20) : 1, ctx.currentTime, 0.012);
    filters.forEach((filter, i) => {
      filter.gain.setTargetAtTime(eq.enabled ? eq.gains[i] : 0, ctx.currentTime, 0.012);
    });
  }, [eq, graph, playing, onUnavailable]);
  return graph;
}

export async function snapshot(el: HTMLVideoElement, fx: VideoEffects, name: string) {
  if (el.readyState < 2 || !el.videoWidth) throw new Error('Wait for a video frame before taking a snapshot.');
  const canvas = document.createElement('canvas');
  const ratio = fx.aspect === 'Fill' && el.clientHeight > 0 ? el.clientWidth / el.clientHeight :
    aspectRatio(fx, el.videoWidth, el.videoHeight);
  canvas.width = el.videoWidth;
  canvas.height = Math.round(canvas.width / ratio);
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Frame capture is unavailable.');
  ctx.filter = videoFilter(fx);
  ctx.translate(canvas.width / 2, canvas.height / 2);
  const zoom = 1 + fx.crop / 100;
  ctx.scale(fx.flipH ? -zoom : zoom, fx.flipV ? -zoom : zoom);
  ctx.drawImage(el, -canvas.width / 2, -canvas.height / 2, canvas.width, canvas.height);
  const stamp = Math.round(el.currentTime * 1000);
  const png = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!png) throw new Error('Unable to encode this frame.');
  const link = document.createElement('a');
  link.href = URL.createObjectURL(png);
  link.download = `${name.replace(/\.[^.]+$/, '')}-${stamp}ms.png`;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

export function drawPreview(el: HTMLVideoElement, canvas: HTMLCanvasElement) {
  const ctx = canvas.getContext('2d');
  if (!ctx || !el.videoWidth || el.readyState < 2) return false;
  const scale = Math.max(canvas.width / el.videoWidth, canvas.height / el.videoHeight);
  const w = el.videoWidth * scale;
  const h = el.videoHeight * scale;
  ctx.drawImage(el, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
  return true;
}

export interface Preview { duration?: number; image?: string; size?: number }
export type Previews = ReadonlyMap<string, Preview>;

function readPreview(track: MediaTrackItem, signal: AbortSignal): Promise<Preview> {
  return new Promise((resolve) => {
    const el = document.createElement('video');
    const result: Preview = {};
    let paint = 0;
    const finish = () => {
      cancelAnimationFrame(paint);
      signal.removeEventListener('abort', finish);
      clearTimeout(timeout);
      el.onloadedmetadata = el.onseeked = el.onerror = null;
      el.removeAttribute('src');
      el.load();
      resolve(result);
    };
    const timeout = setTimeout(finish, 7000);
    signal.addEventListener('abort', finish, { once: true });
    el.muted = true;
    el.preload = 'metadata';
    el.crossOrigin = 'anonymous';
    el.onloadedmetadata = () => {
      if (Number.isFinite(el.duration)) result.duration = el.duration;
      if (!el.videoWidth || !result.duration) return finish();
      el.currentTime = Math.min(result.duration * 0.15, 12);
    };
    el.onseeked = () => {
      paint = requestAnimationFrame(() => { paint = requestAnimationFrame(capture); });
    };
    function capture() {
      try {
        const canvas = document.createElement('canvas');
        canvas.width = 400;
        canvas.height = 225;
        if (drawPreview(el, canvas)) result.image = canvas.toDataURL('image/jpeg', 0.84);
      } catch { /* Duration and format still work without canvas access. */ }
      finish();
    }
    el.onerror = finish;
    el.src = track.mediaUrl;
  });
}

// Limit simultaneous decoders, release them after a single frame, and forget removed items.
export function usePreviews(library: readonly MediaTrackItem[], visible: readonly MediaTrackItem[] | null) {
  const [previews, setPreviews] = useState<Previews>(new Map());
  useEffect(() => {
    const abort = new AbortController();
    const urls = new Set(library.map((track) => track.mediaUrl));
    setPreviews((prev) => new Map([...prev].filter(([url]) => urls.has(url))));
    if (!visible) return;
    const pending = [...new Map(visible.map((t) => [t.mediaUrl, t])).values()]
      .filter((item) => !previews.has(item.mediaUrl) && !isHls(item.mediaUrl));
    async function worker() {
      while (pending.length && !abort.signal.aborted) {
        const track = pending.shift()!;
        // The desktop file picker returns paths only. Read sizes without loading file bodies.
        const localAsset = /^(?:asset:|https?:\/\/asset\.localhost\/)/i.test(track.mediaUrl);
        const [result, size] = await Promise.all([
          readPreview(track, abort.signal),
          localAsset && track.sizeBytes === undefined
            ? fetchMediaContentLength(track.mediaUrl, abort.signal)
            : track.sizeBytes,
        ]);
        if (abort.signal.aborted) return;
        result.size = size;
        setPreviews((prev) => new Map(prev).set(track.mediaUrl, result));
      }
    }
    void worker();
    void worker();
    return () => abort.abort();
    // Consume the cached frames at the start of each batch, never restart on its own results.
  }, [library, visible]);
  return previews;
}
