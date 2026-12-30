import { useCallback, useEffect, useRef } from 'react';
import { readWatchHistory, saveWatchHistory, updateWatchHistory, watchKey } from './studioCore';
import type { MediaTrackItem } from './playerCore';

export function usePlaybackHistory() {
  const history = useRef<ReturnType<typeof readWatchHistory> | null>(null);
  if (history.current === null) history.current = readWatchHistory();
  const lastWrite = useRef(0);

  const flush = useCallback(() => {
    saveWatchHistory(history.current!);
    lastWrite.current = Date.now();
  }, []);

  useEffect(() => {
    window.addEventListener('pagehide', flush);
    return () => {
      window.removeEventListener('pagehide', flush);
      flush();
    };
  }, [flush]);

  const record = useCallback((item: MediaTrackItem, seconds: number, duration: number, force = false) => {
    if (!Number.isFinite(duration) || duration <= 0) return;
    history.current = updateWatchHistory(history.current!, watchKey(item), seconds, duration);
    if (force || Date.now() - lastWrite.current > 1500) flush();
  }, [flush]);

  return { history: history.current, record, flush };
}
