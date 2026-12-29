import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  DEFAULT_PREFS,
  SUPPORTED_AUDIO_EXTENSIONS,
  SUPPORTED_VIDEO_EXTENSIONS,
  SessionQueue,
  abLoopWrapTarget,
  activeCuesAt,
  createTrackFromBrowserFile,
  createTrackFromPath,
  extractEmbeddedSubtitleDesktop,
  fetchMediaContentLength,
  filterSupportedBrowserFiles,
  isTauriDesktop,
  loadInitialDesktopState,
  loadSubtitleFromPathDesktop,
  nextSpeed,
  parseBrowserSubtitleFile,
  partitionDroppedPaths,
  persistSessionPrefs,
  pickAndScanLocalFolder,
  pickExternalSubtitleDesktop,
  pickLocalMediaFiles,
  probeTrackMetadata,
  scanLocalFolderPath,
  setDesktopFullscreen,
  setWindowTitle,
  shouldSuppressPlayerShortcuts,
  subscribeDesktopDragDrop,
  syncEnqueuePathsDesktop,
  syncOpenOrSelectPathDesktop,
  syncQueueClearDesktop,
  syncQueueCycleRepeatDesktop,
  syncQueueMoveDesktop,
  syncQueueRemoveDesktop,
  syncQueueSelectDesktop,
  syncQueueStepDesktop,
  updateAbLoopA,
  updateAbLoopB,
  validateRate,
  type AbLoopRange,
  type MediaTrackItem,
  type ProbedMediaInfo,
  type RepeatMode,
  type StudioSessionPrefs,
  type SubtitleSource,
  type TimeBookmark,
} from './core/appRuntime';
import {
  IconFilePlus,
  IconFolderOpen,
  IconInfo,
  IconInspector,
  IconKeyboard,
  IconQueue,
  MediaStrikeBrandMark,
} from './components/Icons';
import { LeftStudioPanel } from './components/LeftStudioPanel';
import { QueuePanel } from './components/QueuePanel';
import { ScreeningStage } from './components/ScreeningStage';
import { AboutModal, ShortcutsModal } from './components/StudioModals';
import { TransportDeck } from './components/TransportDeck';

const MIN_STAGE_WIDTH = 360;
const MIN_LEFT_DRAWER = 220;
const MIN_RIGHT_DRAWER = 230;
const MAX_DRAWER_WIDTH = 440;
const SPLITTER_WIDTH = 5;

const BROWSER_MEDIA_ACCEPT = [
  ...SUPPORTED_VIDEO_EXTENSIONS.map((ext) => `.${ext}`),
  ...SUPPORTED_AUDIO_EXTENSIONS.map((ext) => `.${ext}`),
].join(',');

export function App() {
  const appRootRef = useRef<HTMLDivElement | null>(null);
  const mediaRef = useRef<HTMLVideoElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const folderInputRef = useRef<HTMLInputElement | null>(null);
  const subtitleInputRef = useRef<HTMLInputElement | null>(null);
  const filePickerPlayNewRef = useRef<boolean>(true);
  const subtitleOwnerTrackIdRef = useRef<string | null>(null);
  const ownedBlobUrlsRef = useRef<Set<string>>(new Set());
  const statusTimerRef = useRef<number | null>(null);
  const lastOpenedDrawerRef = useRef<'left' | 'right'>('right');

  const [queue, setQueue] = useState<SessionQueue>(() => new SessionQueue());
  const queueRef = useRef<SessionQueue>(queue);
  queueRef.current = queue;
  const [prefs, setPrefs] = useState<StudioSessionPrefs>(DEFAULT_PREFS);
  const prefsRef = useRef<StudioSessionPrefs>(prefs);
  prefsRef.current = prefs;
  const [configDir, setConfigDir] = useState<string>('%APPDATA%\\MediaStrike');
  const [viewportWidth, setViewportWidth] = useState<number>(() =>
    typeof window !== 'undefined' ? window.innerWidth : 1340,
  );

  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [bufferedEnd, setBufferedEnd] = useState(0);
  const [videoDimensions, setVideoDimensions] = useState<{ width: number; height: number } | null>(
    null,
  );
  const [probedInfo, setProbedInfo] = useState<ProbedMediaInfo | null>(null);
  const [probingMedia, setProbingMedia] = useState(false);
  const [extractingSubtitle, setExtractingSubtitle] = useState(false);
  const [resolvedUrlSize, setResolvedUrlSize] = useState<number | undefined>(undefined);

  const [focusView, setFocusView] = useState(false);
  const focusViewRef = useRef<boolean>(focusView);
  focusViewRef.current = focusView;
  const [statusText, setStatusText] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [dragActive, setDragActive] = useState(false);

  const [folderLabel, setFolderLabel] = useState<string | null>(null);
  const [folderItems, setFolderItems] = useState<MediaTrackItem[]>([]);

  const [subtitleTracks, setSubtitleTracks] = useState<SubtitleSource[]>([]);
  const [activeSubtitleId, setActiveSubtitleId] = useState<string | null>(null);
  const [subtitlesEnabled, setSubtitlesEnabled] = useState(true);
  const [subtitleOffset, setSubtitleOffset] = useState(0);

  const [abLoop, setAbLoop] = useState<AbLoopRange>({ pointA: null, pointB: null });
  const [bookmarks, setBookmarks] = useState<TimeBookmark[]>([]);

  const [showShortcuts, setShowShortcuts] = useState(false);
  const [showAbout, setShowAbout] = useState(false);
  const [resizingSide, setResizingSide] = useState<'left' | 'right' | null>(null);

  const activeTrack = queue.currentItem();

  const flashStatus = useCallback((message: string, autoClearMs = 4000) => {
    if (statusTimerRef.current !== null) {
      window.clearTimeout(statusTimerRef.current);
      statusTimerRef.current = null;
    }
    setStatusText(message);
    if (message && autoClearMs > 0) {
      statusTimerRef.current = window.setTimeout(() => {
        statusTimerRef.current = null;
        setStatusText('');
      }, autoClearMs);
    }
  }, []);

  const registerBlobTracks = useCallback((tracks: readonly MediaTrackItem[]) => {
    for (const track of tracks) {
      if (track.mediaUrl.startsWith('blob:')) {
        ownedBlobUrlsRef.current.add(track.mediaUrl);
      }
    }
  }, []);

  const revokeUnusedBlobs = useCallback(
    (nextQueueItems: readonly MediaTrackItem[], nextFolderItems: readonly MediaTrackItem[]) => {
      if (ownedBlobUrlsRef.current.size === 0) return;
      const retained = new Set<string>();
      for (const t of nextQueueItems) retained.add(t.mediaUrl);
      for (const t of nextFolderItems) retained.add(t.mediaUrl);
      for (const url of Array.from(ownedBlobUrlsRef.current)) {
        if (!retained.has(url)) {
          URL.revokeObjectURL(url);
          ownedBlobUrlsRef.current.delete(url);
        }
      }
    },
    [],
  );

  // Clean up transient status timer and all owned Blob URLs on unmount
  useEffect(() => {
    return () => {
      if (statusTimerRef.current !== null) {
        window.clearTimeout(statusTimerRef.current);
      }
      for (const url of ownedBlobUrlsRef.current) {
        URL.revokeObjectURL(url);
      }
      ownedBlobUrlsRef.current.clear();
    };
  }, []);

  // Track container width via ResizeObserver + window resize so clamping is always exact
  useEffect(() => {
    const syncWidth = () => {
      const w = appRootRef.current?.clientWidth || window.innerWidth;
      setViewportWidth(w);
    };
    syncWidth();
    window.addEventListener('resize', syncWidth);
    const el = appRootRef.current;
    if (el && typeof ResizeObserver !== 'undefined') {
      const ro = new ResizeObserver(syncWidth);
      ro.observe(el);
      return () => {
        ro.disconnect();
        window.removeEventListener('resize', syncWidth);
      };
    }
    return () => window.removeEventListener('resize', syncWidth);
  }, []);

  // Sync active filename to browser tab title AND native Tauri window titlebar
  useEffect(() => {
    const title = activeTrack ? `${activeTrack.name} — MediaStrike` : 'MediaStrike';
    void setWindowTitle(title);
  }, [activeTrack?.name]);

  // Persist user preferences cleanly outside state updaters (React 19 StrictMode pure)
  const updatePrefs = useCallback((patch: Partial<StudioSessionPrefs>) => {
    if (patch.showLeftPanel === true) lastOpenedDrawerRef.current = 'left';
    if (patch.showQueuePanel === true) lastOpenedDrawerRef.current = 'right';
    const next = { ...prefsRef.current, ...patch };
    prefsRef.current = next;
    setPrefs(next);
    void persistSessionPrefs(next);
  }, []);

  // Bootstrap desktop launch state, restore lastFolder, or load URL query fixtures
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const init = await loadInitialDesktopState();
        if (cancelled) return;
        prefsRef.current = init.prefs;
        setPrefs(init.prefs);
        setConfigDir(init.configDir);

        const nextQ = new SessionQueue();
        nextQ.setRepeat(init.prefs.repeat);
        let initialTrackId: string | null = null;

        if (init.tracks.length > 0) {
          nextQ.enqueue(init.tracks);
          nextQ.select(init.currentIndex ?? 0);
          initialTrackId = nextQ.currentItem()?.id ?? null;
          queueRef.current = nextQ;
          setQueue(nextQ);
          focusViewRef.current = init.focusView;
          setFocusView(init.focusView);
          flashStatus(`Loaded ${nextQ.currentItem()?.name ?? 'media'}`);
        } else {
          // Support URL query parameters (`?src=...&srt=...&focus=1`) for preview & E2E verification
          const params = new URLSearchParams(window.location.search);
          const queryMedia = params.getAll('src');
          const queryFocus = params.get('focus') === '1';
          if (queryMedia.length > 0) {
            const items = await Promise.all(queryMedia.map((u) => createTrackFromPath(u)));
            if (cancelled) return;
            nextQ.enqueue(items);
            nextQ.select(0);
            initialTrackId = items[0]?.id ?? null;
            queueRef.current = nextQ;
            setQueue(nextQ);
            focusViewRef.current = queryFocus;
            setFocusView(queryFocus);
            flashStatus(`Loaded ${items[0].name}`);
          } else {
            queueRef.current = nextQ;
            setQueue(nextQ);
          }
        }

        if (init.initialSubtitle && initialTrackId) {
          subtitleOwnerTrackIdRef.current = initialTrackId;
          setSubtitleTracks([init.initialSubtitle]);
          setActiveSubtitleId(init.initialSubtitle.id);
          setSubtitlesEnabled(true);
          setSubtitleOffset(0);
        }
        if (init.initialSubtitleError) {
          setError(init.initialSubtitleError);
        }

        // Restore persisted lastFolder automatically on desktop startup
        if (isTauriDesktop() && init.prefs.lastFolder) {
          try {
            const restored = await scanLocalFolderPath(init.prefs.lastFolder);
            if (!cancelled && restored) {
              setFolderLabel(restored.folderLabel);
              setFolderItems(restored.items);
            }
          } catch {
            // Folder may have been moved/deleted since last run; ignore quietly.
          }
        }

        // Support `?srt=...` query hook for preview & automated E2E tests
        const params = new URLSearchParams(window.location.search);
        const srtUrl = params.get('srt');
        if (srtUrl && initialTrackId) {
          try {
            const resp = await fetch(srtUrl);
            if (resp.ok && !cancelled) {
              const text = await resp.text();
              const file = new File([text], srtUrl.split('/').pop() || 'captions.srt');
              const sub = await parseBrowserSubtitleFile(file);
              if (!cancelled) {
                subtitleOwnerTrackIdRef.current = initialTrackId;
                setSubtitleTracks([sub]);
                setActiveSubtitleId(sub.id);
                setSubtitlesEnabled(true);
                setSubtitleOffset(0);
              }
            }
          } catch {
            // Ignore unreachable preview caption URL
          }
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [flashStatus]);

  // Probe stream metadata and isolate per-clip markers & subtitles on track switch
  useEffect(() => {
    setPosition(0);
    setDuration(0);
    setBufferedEnd(0);
    setVideoDimensions(null);
    setProbedInfo(null);
    setProbingMedia(false);
    setResolvedUrlSize(undefined);
    setAbLoop({ pointA: null, pointB: null });
    setBookmarks([]);

    const nextId = activeTrack?.id ?? null;
    if (subtitleOwnerTrackIdRef.current !== nextId) {
      subtitleOwnerTrackIdRef.current = nextId;
      setSubtitleTracks([]);
      setActiveSubtitleId(null);
      setSubtitlesEnabled(true);
      setSubtitleOffset(0);
    }

    if (!activeTrack) {
      setPlaying(false);
      setFocusView(false);
      return;
    }

    let cancelled = false;

    // Fetch byte size for HTTP preview streams when not already known
    if (activeTrack.sizeBytes === undefined && !isTauriDesktop()) {
      void fetchMediaContentLength(activeTrack.mediaUrl).then((len) => {
        if (!cancelled && len !== undefined) {
          setResolvedUrlSize(len);
        }
      });
    }

    if (isTauriDesktop() && !activeTrack.path.startsWith('blob:')) {
      setProbingMedia(true);
      void probeTrackMetadata(activeTrack).then((probed) => {
        if (!cancelled) {
          setProbingMedia(false);
          if (probed) setProbedInfo(probed);
        }
      });
    }

    return () => {
      cancelled = true;
    };
  }, [activeTrack?.id]);

  // Synchronize HTMLMediaElement audio & playback rate settings across track transitions
  useEffect(() => {
    const el = mediaRef.current;
    if (!el) return;
    el.volume = Math.min(1, Math.max(0, prefs.volume));
    el.muted = prefs.muted;
    try {
      el.playbackRate = prefs.speed;
    } catch {
      el.playbackRate = 1.0;
      updatePrefs({ speed: 1.0 });
      setError(`Playback continues at 1.0× because this media rejected ${prefs.speed}×`);
    }
  }, [activeTrack?.id, prefs.volume, prefs.muted, prefs.speed, updatePrefs]);

  // Compute responsive drawer layout so center stage ALWAYS keeps >= MIN_STAGE_WIDTH
  const layout = useMemo(() => {
    const wantLeft = !focusView && prefs.showLeftPanel;
    const wantRight = !focusView && prefs.showQueuePanel;

    if (!wantLeft && !wantRight) {
      return { showLeft: false, showRight: false, leftWidth: 0, rightWidth: 0 };
    }

    if (wantLeft && wantRight) {
      const minNeeded = MIN_LEFT_DRAWER + MIN_RIGHT_DRAWER + MIN_STAGE_WIDTH + SPLITTER_WIDTH * 2;
      if (viewportWidth < minNeeded) {
        // Below ~820px, keep the most recently opened drawer so the stage stays usable
        const keepLeft = lastOpenedDrawerRef.current === 'left';
        const avail = Math.max(MIN_LEFT_DRAWER, viewportWidth - MIN_STAGE_WIDTH - SPLITTER_WIDTH);
        return keepLeft
          ? {
              showLeft: true,
              showRight: false,
              leftWidth: Math.min(prefs.leftWidth, avail, MAX_DRAWER_WIDTH),
              rightWidth: 0,
            }
          : {
              showLeft: false,
              showRight: true,
              leftWidth: 0,
              rightWidth: Math.min(prefs.rightWidth, avail, MAX_DRAWER_WIDTH),
            };
      }

      const maxCombined = viewportWidth - MIN_STAGE_WIDTH - SPLITTER_WIDTH * 2;
      let leftW = Math.min(MAX_DRAWER_WIDTH, Math.max(MIN_LEFT_DRAWER, prefs.leftWidth));
      let rightW = Math.min(MAX_DRAWER_WIDTH, Math.max(MIN_RIGHT_DRAWER, prefs.rightWidth));
      if (leftW + rightW > maxCombined) {
        const excess = leftW + rightW - maxCombined;
        const leftSlack = leftW - MIN_LEFT_DRAWER;
        const rightSlack = rightW - MIN_RIGHT_DRAWER;
        const totalSlack = leftSlack + rightSlack;
        if (totalSlack > 0) {
          leftW = Math.round(leftW - (excess * leftSlack) / totalSlack);
          rightW = Math.round(rightW - (excess * rightSlack) / totalSlack);
        } else {
          leftW = MIN_LEFT_DRAWER;
          rightW = MIN_RIGHT_DRAWER;
        }
      }
      return { showLeft: true, showRight: true, leftWidth: leftW, rightWidth: rightW };
    }

    const avail = Math.max(MIN_LEFT_DRAWER, viewportWidth - MIN_STAGE_WIDTH - SPLITTER_WIDTH);
    if (wantLeft) {
      return {
        showLeft: true,
        showRight: false,
        leftWidth: Math.min(MAX_DRAWER_WIDTH, Math.max(MIN_LEFT_DRAWER, Math.min(prefs.leftWidth, avail))),
        rightWidth: 0,
      };
    }
    return {
      showLeft: false,
      showRight: true,
      leftWidth: 0,
      rightWidth: Math.min(MAX_DRAWER_WIDTH, Math.max(MIN_RIGHT_DRAWER, Math.min(prefs.rightWidth, avail))),
    };
  }, [focusView, prefs.showLeftPanel, prefs.showQueuePanel, prefs.leftWidth, prefs.rightWidth, viewportWidth]);

  // Drag-resize handlers for left & right studio panels (clamped against MIN_STAGE_WIDTH)
  useEffect(() => {
    if (!resizingSide) return;
    const onMove = (e: PointerEvent) => {
      if (resizingSide === 'left') {
        const otherUsed = layout.showRight ? layout.rightWidth + SPLITTER_WIDTH : 0;
        const maxAllowed = Math.min(
          MAX_DRAWER_WIDTH,
          Math.max(MIN_LEFT_DRAWER, window.innerWidth - otherUsed - MIN_STAGE_WIDTH - SPLITTER_WIDTH),
        );
        const clamped = Math.min(maxAllowed, Math.max(MIN_LEFT_DRAWER, e.clientX));
        setPrefs((prev) => ({ ...prev, leftWidth: Math.round(clamped) }));
      } else {
        const otherUsed = layout.showLeft ? layout.leftWidth + SPLITTER_WIDTH : 0;
        const maxAllowed = Math.min(
          MAX_DRAWER_WIDTH,
          Math.max(MIN_RIGHT_DRAWER, window.innerWidth - otherUsed - MIN_STAGE_WIDTH - SPLITTER_WIDTH),
        );
        const clamped = Math.min(maxAllowed, Math.max(MIN_RIGHT_DRAWER, window.innerWidth - e.clientX));
        setPrefs((prev) => ({ ...prev, rightWidth: Math.round(clamped) }));
      }
    };
    const onUp = () => {
      setResizingSide(null);
      setPrefs((curr) => {
        void persistSessionPrefs(curr);
        return curr;
      });
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
  }, [resizingSide, layout.showLeft, layout.showRight, layout.leftWidth, layout.rightWidth]);

  const hydrateSizesFromSnapshot = useCallback(
    (snapshot: Awaited<ReturnType<typeof syncEnqueuePathsDesktop>>) => {
      if (!snapshot || snapshot.items.length === 0) return;
      const sizeByPath = new Map<string, number>();
      for (const entry of snapshot.items) {
        if (typeof entry.sizeBytes === 'number' && entry.sizeBytes >= 0) {
          sizeByPath.set(entry.path, entry.sizeBytes);
        }
      }
      if (sizeByPath.size === 0) return;
      const cur = queueRef.current;
      let changed = false;
      const next = cur.clone();
      const updatedItems = next.items().map((item) => {
        if (item.sizeBytes === undefined) {
          const sz = sizeByPath.get(item.path);
          if (sz !== undefined) {
            changed = true;
            return { ...item, sizeBytes: sz };
          }
        }
        return item;
      });
      if (changed) {
        const rebuilt = new SessionQueue();
        rebuilt.setRepeat(next.repeat());
        rebuilt.enqueue(updatedItems);
        const currIdx = next.current();
        if (currIdx !== null) rebuilt.select(currIdx);
        queueRef.current = rebuilt;
        setQueue(rebuilt);
      }
    },
    [],
  );

  const enqueueTracks = useCallback(
    (tracks: MediaTrackItem[], playNew: boolean, syncDesktop = true): MediaTrackItem | null => {
      if (tracks.length === 0) {
        setError('No supported local media files were selected');
        return null;
      }

      const next = queueRef.current.clone();
      const { firstAdded, truncated } = next.enqueue(tracks);
      if (firstAdded === null) {
        setError('The session queue is full (1,000 files)');
        return null;
      }

      registerBlobTracks(tracks);

      if (truncated) {
        setError('The session queue reached its 1,000-file limit');
      } else {
        setError(null);
      }

      let activatedTrack: MediaTrackItem | null = null;
      if (playNew || next.current() === null) {
        next.select(firstAdded);
        const chosen = next.currentItem();
        if (chosen) {
          activatedTrack = chosen;
          flashStatus(`Playing ${chosen.name}`);
          if (!chosen.path.startsWith('blob:')) {
            const recent = [
              chosen.path,
              ...prefsRef.current.recentFiles.filter((p) => p !== chosen.path),
            ].slice(0, 12);
            updatePrefs({ recentFiles: recent });
          }
        }
      } else {
        flashStatus(`Added ${tracks.length} file${tracks.length === 1 ? '' : 's'} to queue`);
      }

      queueRef.current = next;
      setQueue(next);

      if (syncDesktop) {
        void syncEnqueuePathsDesktop(
          tracks.map((t) => t.path),
          playNew,
        ).then((snapshot) => hydrateSizesFromSnapshot(snapshot));
      }

      return activatedTrack ?? tracks[0] ?? null;
    },
    [updatePrefs, flashStatus, registerBlobTracks, hydrateSizesFromSnapshot],
  );

  // Subscribe to Tauri 2 native OS drag-and-drop events (fixes broken Windows Explorer file drops)
  useEffect(() => {
    if (!isTauriDesktop()) return;
    let active = true;
    let unlistenFn: (() => void) | null = null;

    void subscribeDesktopDragDrop({
      onEnter: () => {
        if (active) setDragActive(true);
      },
      onLeave: () => {
        if (active) setDragActive(false);
      },
      onDrop: (paths) => {
        if (!active || paths.length === 0) return;
        void (async () => {
          const { mediaPaths, subtitlePath } = partitionDroppedPaths(paths);
          let targetTrackId = activeTrack?.id ?? null;

          if (mediaPaths.length > 0) {
            const items = await Promise.all(mediaPaths.map((p) => createTrackFromPath(p)));
            const started = enqueueTracks(items, true);
            if (started) targetTrackId = started.id;
          }

          if (subtitlePath) {
            if (!targetTrackId) {
              setError('Open a video or audio clip before dropping a subtitle file');
              return;
            }
            try {
              const sub = await loadSubtitleFromPathDesktop(subtitlePath);
              subtitleOwnerTrackIdRef.current = targetTrackId;
              setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
              setActiveSubtitleId(sub.id);
              setSubtitlesEnabled(true);
              setSubtitleOffset(0);
              setError(null);
              flashStatus(`Loaded captions: ${sub.label}`);
            } catch (err) {
              setError(err instanceof Error ? err.message : String(err));
            }
          }

          if (mediaPaths.length === 0 && !subtitlePath) {
            setError('Unsupported file format dropped onto MediaStrike');
          }
        })();
      },
    }).then((unlisten) => {
      if (active) {
        unlistenFn = unlisten;
      } else {
        unlisten();
      }
    });

    return () => {
      active = false;
      unlistenFn?.();
    };
  }, [activeTrack?.id, enqueueTracks, flashStatus]);

  const handleOpenFiles = useCallback(
    async (playNew = true) => {
      if (isTauriDesktop()) {
        const picked = await pickLocalMediaFiles();
        if (picked && picked.length > 0) {
          enqueueTracks(picked, playNew);
        }
        return;
      }
      filePickerPlayNewRef.current = playNew;
      fileInputRef.current?.click();
    },
    [enqueueTracks],
  );

  const handleChooseFolder = useCallback(async () => {
    if (isTauriDesktop()) {
      try {
        const res = await pickAndScanLocalFolder();
        if (res) {
          setFolderLabel(res.folderLabel);
          setFolderItems(res.items);
          updatePrefs({
            showLeftPanel: true,
            leftTab: 'browser',
            lastFolder: res.folderLabel,
          });
          setError(null);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
      return;
    }
    folderInputRef.current?.click();
  }, [updatePrefs]);

  const handleTogglePlay = useCallback(() => {
    const el = mediaRef.current;
    if (!el || !activeTrack) return;
    if (el.paused) {
      void el.play().catch((err) => {
        setError(`Playback could not start: ${err instanceof Error ? err.message : String(err)}`);
      });
      flashStatus(`Playing ${activeTrack.name}`);
    } else {
      el.pause();
      flashStatus('Paused');
    }
  }, [activeTrack, flashStatus]);

  const handleSeekCommit = useCallback(
    (seconds: number) => {
      const el = mediaRef.current;
      if (!el || !activeTrack) return;
      const clamped = Math.min(duration > 0 ? duration : seconds, Math.max(0, seconds));
      el.currentTime = clamped;
      setPosition(clamped);
    },
    [activeTrack, duration],
  );

  const handleSkip = useCallback(
    (delta: number) => {
      const el = mediaRef.current;
      if (!el || !activeTrack || duration <= 0) return;
      handleSeekCommit(el.currentTime + delta);
    },
    [activeTrack, duration, handleSeekCommit],
  );

  const handleFrameStep = useCallback(
    (direction: 1 | -1 = 1) => {
      const el = mediaRef.current;
      if (!el || !activeTrack || activeTrack.audioOnly) return;
      if (!el.paused) el.pause();
      const fps = probedInfo?.fps && probedInfo.fps > 0 ? probedInfo.fps : 30;
      handleSeekCommit(el.currentTime + (direction * 1) / fps);
      flashStatus(`Stepped ${direction > 0 ? '+1' : '−1'} frame (${fps} fps)`);
    },
    [activeTrack, probedInfo?.fps, handleSeekCommit, flashStatus],
  );

  const handleSelectTrack = useCallback(
    (index: number, syncDesktop = true) => {
      const next = queueRef.current.clone();
      if (!next.select(index)) return;
      queueRef.current = next;
      setQueue(next);
      if (syncDesktop) {
        void syncQueueSelectDesktop(index);
      }
      const item = next.currentItem();
      if (item) flashStatus(`Playing ${item.name}`);
      setError(null);
    },
    [flashStatus],
  );

  const handleNextTrack = useCallback(() => {
    const nextIdx = queueRef.current.nextIndex();
    if (nextIdx === null) return;
    const next = queueRef.current.clone();
    next.select(nextIdx);
    queueRef.current = next;
    setQueue(next);
    void syncQueueStepDesktop('next');
    const item = next.currentItem();
    if (item) flashStatus(`Playing ${item.name}`);
  }, [flashStatus]);

  const handlePrevTrack = useCallback(() => {
    const el = mediaRef.current;
    if (el && el.currentTime > 3.0) {
      handleSeekCommit(0);
      return;
    }
    const prevIdx = queueRef.current.previousIndex();
    if (prevIdx === null) {
      if (el) el.currentTime = 0;
      return;
    }
    const next = queueRef.current.clone();
    next.select(prevIdx);
    queueRef.current = next;
    setQueue(next);
    void syncQueueStepDesktop('prev');
    const item = next.currentItem();
    if (item) flashStatus(`Playing ${item.name}`);
  }, [handleSeekCommit, flashStatus]);

  const handleEnded = useCallback(() => {
    void syncQueueStepDesktop('finished');
    const curQ = queueRef.current;
    const finishIdx = curQ.finishedIndex();
    if (finishIdx !== null) {
      if (finishIdx === curQ.current()) {
        const el = mediaRef.current;
        if (el) {
          el.currentTime = 0;
          void el.play().catch(() => {});
          flashStatus(`Replaying ${activeTrack?.name ?? 'track'}`);
        }
      } else {
        handleSelectTrack(finishIdx, false);
      }
    } else {
      setPlaying(false);
      flashStatus('Finished');
    }
  }, [activeTrack?.name, handleSelectTrack, flashStatus]);

  const handleToggleMute = useCallback(() => {
    updatePrefs({ muted: !prefs.muted });
  }, [prefs.muted, updatePrefs]);

  const handleVolumeChange = useCallback(
    (vol: number) => {
      const clamped = Math.min(1, Math.max(0, vol));
      updatePrefs({ volume: clamped, muted: false });
    },
    [updatePrefs],
  );

  const handleSelectSpeed = useCallback(
    (rate: number) => {
      try {
        validateRate(rate);
        updatePrefs({ speed: rate });
        setError(null);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    },
    [updatePrefs],
  );

  const handleCycleSpeed = useCallback(() => {
    handleSelectSpeed(nextSpeed(prefs.speed));
  }, [prefs.speed, handleSelectSpeed]);

  const handleCycleRepeat = useCallback(() => {
    const next = queueRef.current.clone();
    const mode: RepeatMode = next.cycleRepeat();
    queueRef.current = next;
    setQueue(next);
    void syncQueueCycleRepeatDesktop();
    updatePrefs({ repeat: mode });
  }, [updatePrefs]);

  const handleToggleFocus = useCallback(() => {
    const next = !focusViewRef.current;
    focusViewRef.current = next;
    setFocusView(next);
    void setDesktopFullscreen(next);
  }, []);

  const handleLoadExternalSubtitle = useCallback(async () => {
    if (!activeTrack) {
      setError('Open a video or audio clip before loading captions');
      return;
    }
    if (isTauriDesktop()) {
      try {
        const sub = await pickExternalSubtitleDesktop();
        if (sub) {
          subtitleOwnerTrackIdRef.current = activeTrack.id;
          setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
          setActiveSubtitleId(sub.id);
          setSubtitlesEnabled(true);
          setSubtitleOffset(0);
          setError(null);
          flashStatus(`Loaded captions: ${sub.label}`);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
        flashStatus('Kept current playback');
      }
      return;
    }
    subtitleInputRef.current?.click();
  }, [activeTrack, flashStatus]);

  const handleSelectEmbeddedSubtitle = useCallback(
    async (streamIndex: number, label: string) => {
      if (!activeTrack) return;
      setExtractingSubtitle(true);
      try {
        const loaded = await extractEmbeddedSubtitleDesktop(
          activeTrack.path,
          streamIndex,
          label,
        );
        subtitleOwnerTrackIdRef.current = activeTrack.id;
        setSubtitleTracks((prev) => [...prev.filter((s) => s.id !== loaded.id), loaded]);
        setActiveSubtitleId(loaded.id);
        setSubtitlesEnabled(true);
        setSubtitleOffset(0);
        setError(null);
        flashStatus(`Selected ${label}`);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setExtractingSubtitle(false);
      }
    },
    [activeTrack, flashStatus],
  );

  const handleAddBookmark = useCallback(() => {
    if (!activeTrack) return;
    const t = mediaRef.current?.currentTime ?? position;
    setBookmarks((prev) =>
      [
        ...prev,
        {
          id: `bm-${Date.now()}-${prev.length + 1}`,
          timeSecs: t,
          label: `Mark ${prev.length + 1}`,
        },
      ].sort((a, b) => a.timeSecs - b.timeSecs),
    );
    flashStatus('Added timecode mark');
  }, [activeTrack, position, flashStatus]);

  // Global studio keyboard shortcuts (strictly suppressed behind open modals and inside text inputs)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (showShortcuts || showAbout || document.querySelector('dialog[open]')) {
        return;
      }

      const activeEl = document.activeElement as HTMLElement | null;
      const inputType = activeEl instanceof HTMLInputElement ? activeEl.type : null;
      if (
        shouldSuppressPlayerShortcuts(
          activeEl?.tagName ?? null,
          Boolean(activeEl?.isContentEditable),
          inputType,
          e.key,
        )
      ) {
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        void handleOpenFiles(true);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'b') {
        e.preventDefault();
        updatePrefs({
          showLeftPanel: !(prefs.showLeftPanel && prefs.leftTab === 'browser'),
          leftTab: 'browser',
        });
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'i') {
        e.preventDefault();
        updatePrefs({
          showLeftPanel: !(prefs.showLeftPanel && prefs.leftTab === 'inspector'),
          leftTab: 'inspector',
        });
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'q') {
        e.preventDefault();
        updatePrefs({ showQueuePanel: !prefs.showQueuePanel });
        return;
      }
      if (e.key === '?' || (e.key === '/' && e.shiftKey)) {
        e.preventDefault();
        setShowShortcuts(true);
        return;
      }
      if (e.key === 'F11') {
        e.preventDefault();
        if (activeTrack || focusView) handleToggleFocus();
        return;
      }
      if (e.key === 'Escape' && focusView) {
        e.preventDefault();
        handleToggleFocus();
        return;
      }

      if (!activeTrack) return;

      if (e.key === ' ' || e.key.toLowerCase() === 'k') {
        if (e.key === ' ' && activeEl?.tagName === 'BUTTON') return;
        e.preventDefault();
        handleTogglePlay();
      } else if (e.altKey && e.key === 'ArrowLeft') {
        e.preventDefault();
        handlePrevTrack();
      } else if (e.altKey && e.key === 'ArrowRight') {
        e.preventDefault();
        handleNextTrack();
      } else if (!e.altKey && (e.key === 'ArrowLeft' || e.key.toLowerCase() === 'j')) {
        e.preventDefault();
        handleSkip(-5);
      } else if (!e.altKey && (e.key === 'ArrowRight' || e.key.toLowerCase() === 'l')) {
        e.preventDefault();
        handleSkip(5);
      } else if (e.key === '.') {
        e.preventDefault();
        handleFrameStep(1);
      } else if (e.key === ',') {
        e.preventDefault();
        handleFrameStep(-1);
      } else if (e.key.toLowerCase() === 'm') {
        e.preventDefault();
        handleToggleMute();
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        handleVolumeChange(prefs.volume + 0.05);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        handleVolumeChange(prefs.volume - 0.05);
      } else if (e.key.toLowerCase() === 's') {
        e.preventDefault();
        handleCycleSpeed();
      } else if (e.key.toLowerCase() === 'r') {
        e.preventDefault();
        handleCycleRepeat();
      } else if (e.key.toLowerCase() === 'c') {
        e.preventDefault();
        if (subtitlesEnabled && activeSubtitleId) {
          setSubtitlesEnabled(false);
          flashStatus('Captions off');
        } else if (subtitleTracks.length > 0) {
          setSubtitlesEnabled(true);
          setActiveSubtitleId(activeSubtitleId ?? subtitleTracks[0].id);
          flashStatus('Captions on');
        }
      } else if (e.key === '[') {
        e.preventDefault();
        setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position));
        flashStatus('Set loop point A');
      } else if (e.key === ']') {
        e.preventDefault();
        setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position));
        flashStatus('Set loop point B');
      } else if (e.key === '\\') {
        e.preventDefault();
        setAbLoop({ pointA: null, pointB: null });
        flashStatus('Cleared A–B loop');
      } else if (e.key.toLowerCase() === 'b') {
        e.preventDefault();
        handleAddBookmark();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    activeTrack,
    focusView,
    showShortcuts,
    showAbout,
    prefs,
    position,
    subtitlesEnabled,
    activeSubtitleId,
    subtitleTracks,
    handleOpenFiles,
    updatePrefs,
    handleToggleFocus,
    handleTogglePlay,
    handlePrevTrack,
    handleNextTrack,
    handleSkip,
    handleFrameStep,
    handleToggleMute,
    handleVolumeChange,
    handleCycleSpeed,
    handleCycleRepeat,
    handleAddBookmark,
    flashStatus,
  ]);

  const activeSubtitle = useMemo(
    () =>
      subtitlesEnabled && activeSubtitleId
        ? subtitleTracks.find((s) => s.id === activeSubtitleId) ?? null
        : null,
    [subtitlesEnabled, activeSubtitleId, subtitleTracks],
  );

  const activeCues = useMemo(
    () =>
      activeSubtitle ? activeCuesAt(activeSubtitle.cues, position, subtitleOffset) : [],
    [activeSubtitle, position, subtitleOffset],
  );

  const activeTrackWithSize = useMemo(
    () =>
      activeTrack
        ? {
            ...activeTrack,
            sizeBytes: activeTrack.sizeBytes ?? resolvedUrlSize,
          }
        : null,
    [activeTrack, resolvedUrlSize],
  );

  const resolvedWidth = probedInfo?.width ?? videoDimensions?.width;
  const resolvedHeight = probedInfo?.height ?? videoDimensions?.height;

  const adjustSubtitleOffset = useCallback(
    (delta: number, reset?: boolean) => {
      if (!activeSubtitle) return;
      setSubtitleOffset((cur) =>
        reset ? 0 : Math.round(Math.min(5, Math.max(-5, cur + delta)) * 10) / 10,
      );
    },
    [activeSubtitle],
  );

  const handleSplitterKeyDown = (side: 'left' | 'right', e: React.KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 40 : 16;
    if (e.key === 'Home') {
      e.preventDefault();
      updatePrefs(
        side === 'left'
          ? { leftWidth: DEFAULT_PREFS.leftWidth }
          : { rightWidth: DEFAULT_PREFS.rightWidth },
      );
      return;
    }
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    e.stopPropagation();

    const currentW = appRootRef.current?.clientWidth || window.innerWidth;
    const delta = side === 'left'
      ? (e.key === 'ArrowRight' ? step : -step)
      : (e.key === 'ArrowLeft' ? step : -step);

    if (side === 'left') {
      const otherUsed = layout.showRight ? layout.rightWidth + SPLITTER_WIDTH : 0;
      const maxAllowed = Math.min(
        MAX_DRAWER_WIDTH,
        Math.max(MIN_LEFT_DRAWER, currentW - otherUsed - MIN_STAGE_WIDTH - SPLITTER_WIDTH),
      );
      updatePrefs({
        leftWidth: Math.min(maxAllowed, Math.max(MIN_LEFT_DRAWER, layout.leftWidth + delta)),
      });
    } else {
      const otherUsed = layout.showLeft ? layout.leftWidth + SPLITTER_WIDTH : 0;
      const maxAllowed = Math.min(
        MAX_DRAWER_WIDTH,
        Math.max(MIN_RIGHT_DRAWER, currentW - otherUsed - MIN_STAGE_WIDTH - SPLITTER_WIDTH),
      );
      updatePrefs({
        rightWidth: Math.min(maxAllowed, Math.max(MIN_RIGHT_DRAWER, layout.rightWidth + delta)),
      });
    }
  };

  return (
    <div
      ref={appRootRef}
      className="ms-app"
      onDragOver={(e) => {
        if (e.dataTransfer?.types?.includes('Files')) {
          e.preventDefault();
          setDragActive(true);
        }
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target) {
          setDragActive(false);
        }
      }}
      onDrop={async (e) => {
        if (!e.dataTransfer?.files?.length) return;
        e.preventDefault();
        setDragActive(false);
        const { mediaFiles, subtitleFile } = filterSupportedBrowserFiles(e.dataTransfer.files);
        let targetTrackId = activeTrack?.id ?? null;

        if (mediaFiles.length > 0) {
          const items = mediaFiles.map(createTrackFromBrowserFile);
          const started = enqueueTracks(items, true);
          if (started) targetTrackId = started.id;
        }
        if (subtitleFile) {
          if (!targetTrackId) {
            setError('Open a video or audio clip before dropping a subtitle file');
            return;
          }
          try {
            const sub = await parseBrowserSubtitleFile(subtitleFile);
            subtitleOwnerTrackIdRef.current = targetTrackId;
            setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
            setActiveSubtitleId(sub.id);
            setSubtitlesEnabled(true);
            setSubtitleOffset(0);
            setError(null);
            flashStatus(`Loaded captions: ${sub.label}`);
          } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
          }
        }
        if (mediaFiles.length === 0 && !subtitleFile) {
          setError('Unsupported file format dropped onto MediaStrike');
        }
      }}
    >
      {/* Hidden browser fallback inputs */}
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept={BROWSER_MEDIA_ACCEPT}
        style={{ display: 'none' }}
        onChange={(e) => {
          const files = e.target.files;
          if (files && files.length > 0) {
            const { mediaFiles } = filterSupportedBrowserFiles(files);
            enqueueTracks(
              mediaFiles.map(createTrackFromBrowserFile),
              filePickerPlayNewRef.current,
            );
          }
          e.target.value = '';
        }}
      />
      <input
        ref={folderInputRef}
        type="file"
        multiple
        webkitdirectory="true"
        style={{ display: 'none' }}
        onChange={(e) => {
          const files = e.target.files;
          if (files && files.length > 0) {
            const { mediaFiles } = filterSupportedBrowserFiles(files);
            const firstRel = files[0].webkitRelativePath;
            const folderName = firstRel ? firstRel.split('/')[0] : 'Selected folder';
            const nextFolderTracks = mediaFiles.map(createTrackFromBrowserFile);
            registerBlobTracks(nextFolderTracks);
            setFolderLabel(folderName);
            setFolderItems(nextFolderTracks);
            revokeUnusedBlobs(queue.items(), nextFolderTracks);
            updatePrefs({ showLeftPanel: true, leftTab: 'browser' });
          }
          e.target.value = '';
        }}
      />
      <input
        ref={subtitleInputRef}
        type="file"
        accept=".srt,.vtt"
        style={{ display: 'none' }}
        onChange={async (e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (!file || !activeTrack) return;
          try {
            const sub = await parseBrowserSubtitleFile(file);
            subtitleOwnerTrackIdRef.current = activeTrack.id;
            setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
            setActiveSubtitleId(sub.id);
            setSubtitlesEnabled(true);
            setSubtitleOffset(0);
            setError(null);
            flashStatus(`Loaded captions: ${sub.label}`);
          } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
            flashStatus('Kept current playback');
          }
        }}
      />

      {/* Top Studio Header Bar (Single canonical rail switcher; zero duplicate Focus button) */}
      {!focusView && (
        <header className="ms-topbar">
          <div className="ms-topbar-left">
            <div className="ms-brand">
              <MediaStrikeBrandMark />
              <span className="ms-brand-name">MediaStrike</span>
            </div>

            <div className="ms-divider-v" aria-hidden="true" />

            <div className="ms-now-meta">
              {activeTrack ? (
                <>
                  <span className="ms-now-title" title={activeTrack.path}>
                    {activeTrack.name}
                  </span>
                  <div className="ms-tech-badges">
                    <span className="ms-badge">
                      <span className="ms-badge-dot" aria-hidden="true" />
                      {probedInfo?.videoCodec ?? activeTrack.extension}
                    </span>
                    {!activeTrack.audioOnly && resolvedWidth && resolvedHeight && (
                      <span className="ms-badge">
                        {resolvedWidth}×{resolvedHeight}
                        {probedInfo?.fps ? ` · ${probedInfo.fps} fps` : ''}
                      </span>
                    )}
                    {activeSubtitle && (
                      <span className="ms-badge ms-badge-accent">
                        CC · {activeSubtitle.label}
                      </span>
                    )}
                  </div>
                </>
              ) : (
                <span className="ms-now-idle">Local video &amp; audio screening deck</span>
              )}
            </div>
          </div>

          <div className="ms-topbar-right">
            <button
              type="button"
              className="ms-btn"
              onClick={() => void handleOpenFiles(true)}
              title="Open local media files (Ctrl+O)"
            >
              <IconFilePlus size={14} />
              <span>Open files</span>
            </button>

            <div className="ms-divider-v" aria-hidden="true" />

            <button
              type="button"
              className={`ms-btn ${layout.showLeft && prefs.leftTab === 'browser' ? 'ms-btn-active' : ''}`}
              aria-pressed={layout.showLeft && prefs.leftTab === 'browser'}
              onClick={() =>
                updatePrefs({
                  showLeftPanel: !(prefs.showLeftPanel && prefs.leftTab === 'browser'),
                  leftTab: 'browser',
                })
              }
              title="Toggle folder browser (Ctrl+B)"
            >
              <IconFolderOpen size={14} />
              <span>Browser</span>
            </button>

            <button
              type="button"
              className={`ms-btn ${layout.showLeft && prefs.leftTab === 'inspector' ? 'ms-btn-active' : ''}`}
              aria-pressed={layout.showLeft && prefs.leftTab === 'inspector'}
              onClick={() =>
                updatePrefs({
                  showLeftPanel: !(prefs.showLeftPanel && prefs.leftTab === 'inspector'),
                  leftTab: 'inspector',
                })
              }
              title="Toggle stream inspector & marks (Ctrl+I)"
            >
              <IconInspector size={14} />
              <span>Inspector</span>
            </button>

            <button
              type="button"
              className={`ms-btn ${layout.showRight ? 'ms-btn-active' : ''}`}
              aria-pressed={layout.showRight}
              onClick={() => updatePrefs({ showQueuePanel: !prefs.showQueuePanel })}
              title="Toggle session queue (Ctrl+Q)"
            >
              <IconQueue size={14} />
              <span>Queue</span>
              <span className="ms-count-pill">{queue.items().length}</span>
            </button>

            <div className="ms-divider-v" aria-hidden="true" />

            <button
              type="button"
              className="ms-btn ms-btn-ghost ms-icon-btn"
              onClick={() => setShowShortcuts(true)}
              title="Keyboard shortcuts (?)"
              aria-label="Keyboard shortcuts"
            >
              <IconKeyboard size={15} />
            </button>

            <button
              type="button"
              className="ms-btn ms-btn-ghost ms-icon-btn"
              onClick={() => setShowAbout(true)}
              title="About MediaStrike"
              aria-label="About MediaStrike"
            >
              <IconInfo size={15} />
            </button>
          </div>
        </header>
      )}

      {/* Main Resizable 3-Pane Studio Workspace */}
      <div className="ms-workspace">
        {layout.showLeft && (
          <>
            <LeftStudioPanel
              width={layout.leftWidth}
              activeTab={prefs.leftTab}
              folderLabel={folderLabel}
              folderItems={folderItems}
              recentFiles={prefs.recentFiles}
              activeTrack={activeTrackWithSize}
              probedInfo={probedInfo}
              probingMedia={probingMedia}
              videoDimensions={videoDimensions}
              duration={duration}
              speed={prefs.speed}
              volume={prefs.volume}
              muted={prefs.muted}
              activeSubtitle={activeSubtitle}
              subtitleOffset={subtitleOffset}
              abLoop={abLoop}
              bookmarks={bookmarks}
              onChooseFolder={() => void handleChooseFolder()}
              onPlayFolderItem={(item) => {
                const desktopSync = syncOpenOrSelectPathDesktop(item.path);
                const existing = queueRef.current
                  .items()
                  .findIndex((q) => q.path === item.path && q.name === item.name);
                if (existing >= 0) {
                  handleSelectTrack(existing, false);
                } else {
                  enqueueTracks([item], true, false);
                }
                void desktopSync.then((snapshot) => hydrateSizesFromSnapshot(snapshot));
              }}
              onOpenRecentPath={async (path) => {
                const snapshot = await syncOpenOrSelectPathDesktop(path);
                const existing = queueRef.current
                  .items()
                  .findIndex((q) => q.path === path);
                if (existing >= 0) {
                  handleSelectTrack(existing, false);
                  hydrateSizesFromSnapshot(snapshot);
                  return;
                }
                const matchedSize =
                  snapshot?.items.find((entry) => entry.path === path)?.sizeBytes ?? undefined;
                const track = await createTrackFromPath(path, matchedSize);
                enqueueTracks([track], true, false);
              }}
              onAdjustSubtitleOffset={adjustSubtitleOffset}
              onSetLoopA={() => {
                setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position));
                flashStatus('Set loop point A');
              }}
              onSetLoopB={() => {
                setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position));
                flashStatus('Set loop point B');
              }}
              onClearLoop={() => {
                setAbLoop({ pointA: null, pointB: null });
                flashStatus('Cleared A–B loop');
              }}
              onAddBookmark={handleAddBookmark}
              onJumpBookmark={handleSeekCommit}
              onDeleteBookmark={(id) =>
                setBookmarks((prev) => prev.filter((b) => b.id !== id))
              }
            />
            <div
              role="separator"
              tabIndex={0}
              aria-orientation="vertical"
              aria-label="Resize left studio drawer"
              aria-valuemin={MIN_LEFT_DRAWER}
              aria-valuemax={MAX_DRAWER_WIDTH}
              aria-valuenow={layout.leftWidth}
              className={`ms-splitter ${resizingSide === 'left' ? 'ms-splitter-dragging' : ''}`}
              onPointerDown={() => setResizingSide('left')}
              onKeyDown={(e) => handleSplitterKeyDown('left', e)}
            />
          </>
        )}

        <ScreeningStage
          mediaRef={mediaRef}
          activeTrack={activeTrackWithSize}
          playing={playing}
          muted={prefs.muted}
          focusView={focusView}
          videoDimensions={
            resolvedWidth && resolvedHeight
              ? { width: resolvedWidth, height: resolvedHeight }
              : videoDimensions
          }
          activeCues={activeCues}
          error={error}
          dragActive={dragActive}
          onDismissError={() => setError(null)}
          onTogglePlay={handleTogglePlay}
          onToggleFocus={handleToggleFocus}
          onOpenFiles={() => void handleOpenFiles(true)}
          onBrowseFolder={() => void handleChooseFolder()}
          onLoadedMetadata={() => {
            const el = mediaRef.current;
            if (!el) return;
            if (Number.isFinite(el.duration) && el.duration > 0) {
              setDuration(el.duration);
            }
            if (el.videoWidth > 0 && el.videoHeight > 0) {
              setVideoDimensions({ width: el.videoWidth, height: el.videoHeight });
            }
            el.volume = prefs.volume;
            el.muted = prefs.muted;
            el.playbackRate = prefs.speed;
            void el.play().catch(() => {
              // Autoplay may require gesture in browser preview; frame 0 still renders cleanly.
            });
          }}
          onTimeUpdate={() => {
            const el = mediaRef.current;
            if (!el) return;
            const cur = el.currentTime;
            const wrapTo = abLoopWrapTarget(abLoop, cur);
            if (wrapTo !== null) {
              el.currentTime = wrapTo;
              setPosition(wrapTo);
            } else {
              setPosition(cur);
            }
          }}
          onProgress={() => {
            const el = mediaRef.current;
            if (!el || el.buffered.length === 0) return;
            setBufferedEnd(el.buffered.end(el.buffered.length - 1));
          }}
          onEnded={handleEnded}
          onMediaError={() => {
            setPlaying(false);
            setError(
              `Could not decode "${activeTrack?.name ?? 'media file'}". Check that the file exists and uses a supported codec.`,
            );
            flashStatus('Playback stopped', 0);
          }}
          onPlayStateChange={setPlaying}
        />

        {layout.showRight && (
          <>
            <div
              role="separator"
              tabIndex={0}
              aria-orientation="vertical"
              aria-label="Resize session queue drawer"
              aria-valuemin={MIN_RIGHT_DRAWER}
              aria-valuemax={MAX_DRAWER_WIDTH}
              aria-valuenow={layout.rightWidth}
              className={`ms-splitter ${resizingSide === 'right' ? 'ms-splitter-dragging' : ''}`}
              onPointerDown={() => setResizingSide('right')}
              onKeyDown={(e) => handleSplitterKeyDown('right', e)}
            />
            <QueuePanel
              width={layout.rightWidth}
              items={queue.items()}
              currentIndex={queue.current()}
              onSelectTrack={handleSelectTrack}
              onAddFiles={() => void handleOpenFiles(false)}
              onRemoveTrack={(idx) => {
                const next = queueRef.current.clone();
                next.remove(idx);
                queueRef.current = next;
                setQueue(next);
                void syncQueueRemoveDesktop(idx);
                revokeUnusedBlobs(next.items(), folderItems);
              }}
              onMoveTrack={(from, to) => {
                const next = queueRef.current.clone();
                next.move(from, to);
                queueRef.current = next;
                setQueue(next);
                void syncQueueMoveDesktop(from, to);
              }}
              onClearQueue={() => {
                const next = queueRef.current.clone();
                next.clear();
                queueRef.current = next;
                setQueue(next);
                void syncQueueClearDesktop();
                revokeUnusedBlobs(next.items(), folderItems);
                setError(null);
                flashStatus('Cleared session queue');
              }}
            />
          </>
        )}
      </div>

      {/* Bottom Precision Transport Deck */}
      <TransportDeck
        activeTrack={activeTrackWithSize}
        playing={playing}
        position={position}
        duration={duration}
        bufferedEnd={bufferedEnd}
        volume={prefs.volume}
        muted={prefs.muted}
        speed={prefs.speed}
        repeat={queue.repeat()}
        focusView={focusView}
        abLoop={abLoop}
        bookmarks={bookmarks}
        subtitlesEnabled={subtitlesEnabled}
        activeSubtitleId={activeSubtitleId}
        subtitleTracks={subtitleTracks}
        embeddedTracks={probedInfo?.embeddedSubtitles ?? []}
        subtitleOffset={subtitleOffset}
        extractingSubtitle={extractingSubtitle}
        statusText={statusText}
        onTogglePlay={handleTogglePlay}
        onPrevTrack={handlePrevTrack}
        onNextTrack={handleNextTrack}
        onSkip={handleSkip}
        onFrameStep={() => handleFrameStep(1)}
        onSeekCommit={handleSeekCommit}
        onVolumeChange={handleVolumeChange}
        onToggleMute={handleToggleMute}
        onSelectSpeed={handleSelectSpeed}
        onCycleSpeed={handleCycleSpeed}
        onCycleRepeat={handleCycleRepeat}
        onToggleFocus={handleToggleFocus}
        onSetLoopA={() => {
          setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position));
          flashStatus('Set loop point A');
        }}
        onSetLoopB={() => {
          setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position));
          flashStatus('Set loop point B');
        }}
        onClearLoop={() => {
          setAbLoop({ pointA: null, pointB: null });
          flashStatus('Cleared A–B loop');
        }}
        onAddBookmark={handleAddBookmark}
        onSelectSubtitle={(id) => {
          if (id === null) {
            setSubtitlesEnabled(false);
            flashStatus('Captions off');
          } else {
            setActiveSubtitleId(id);
            setSubtitlesEnabled(true);
            flashStatus('Switched caption track');
          }
        }}
        onSelectEmbeddedSubtitle={(idx, label) =>
          void handleSelectEmbeddedSubtitle(idx, label)
        }
        onLoadExternalSubtitle={() => void handleLoadExternalSubtitle()}
        onAdjustSubtitleOffset={adjustSubtitleOffset}
      />

      <ShortcutsModal open={showShortcuts} onClose={() => setShowShortcuts(false)} />
      <AboutModal
        open={showAbout}
        configDir={configDir}
        onClose={() => setShowAbout(false)}
      />
    </div>
  );
}
