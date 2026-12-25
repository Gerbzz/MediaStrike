import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  SessionQueue,
  abLoopWrapTarget,
  activeCuesAt,
  createTrackFromBrowserFile,
  extractEmbeddedSubtitleDesktop,
  filterSupportedBrowserFiles,
  isTauriDesktop,
  loadInitialDesktopState,
  nextSpeed,
  parseBrowserSubtitleFile,
  persistSessionPrefs,
  pickAndScanLocalFolder,
  pickExternalSubtitleDesktop,
  pickLocalMediaFiles,
  probeTrackMetadata,
  setDesktopFullscreen,
  shouldSuppressPlayerShortcuts,
  createTrackFromPath,
  updateAbLoopA,
  updateAbLoopB,
  validateRate,
  DEFAULT_PREFS,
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
  IconFocus,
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

export function App() {
  const mediaRef = useRef<HTMLVideoElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const folderInputRef = useRef<HTMLInputElement | null>(null);
  const subtitleInputRef = useRef<HTMLInputElement | null>(null);
  const filePickerPlayNewRef = useRef<boolean>(true);

  const [queue, setQueue] = useState<SessionQueue>(() => new SessionQueue());
  const [prefs, setPrefs] = useState<StudioSessionPrefs>(DEFAULT_PREFS);
  const [configDir, setConfigDir] = useState<string>('%APPDATA%\\MediaStrike');

  const [playing, setPlaying] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [bufferedEnd, setBufferedEnd] = useState(0);
  const [videoDimensions, setVideoDimensions] = useState<{ width: number; height: number } | null>(
    null,
  );
  const [probedInfo, setProbedInfo] = useState<ProbedMediaInfo | null>(null);

  const [focusView, setFocusView] = useState(false);
  const [statusText, setStatusText] = useState('Ready for local media');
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

  // Bootstrap desktop or URL query demo/fixture state cleanly
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const init = await loadInitialDesktopState();
        if (cancelled) return;
        setPrefs(init.prefs);
        setConfigDir(init.configDir);

        const nextQ = new SessionQueue();
        nextQ.setRepeat(init.prefs.repeat);

        if (init.tracks.length > 0) {
          nextQ.enqueue(init.tracks);
          if (init.currentIndex !== null) {
            nextQ.select(init.currentIndex);
          } else {
            nextQ.select(0);
          }
          setQueue(nextQ);
          setFocusView(init.focusView);
          setStatusText(`Loaded ${init.tracks[init.currentIndex ?? 0]?.name ?? 'media'}`);
        } else {
          // Support URL query parameter `?src=...` for automated screenshot & preview tests
          const params = new URLSearchParams(window.location.search);
          const queryMedia = params.getAll('src');
          const queryFocus = params.get('focus') === '1';
          if (queryMedia.length > 0) {
            const items = await Promise.all(queryMedia.map((u) => createTrackFromPath(u)));
            nextQ.enqueue(items);
            nextQ.select(0);
            setQueue(nextQ);
            setFocusView(queryFocus);
            setStatusText(`Playing ${items[0].name}`);
          } else {
            setQueue(nextQ);
          }
        }

        if (init.initialSubtitle) {
          setSubtitleTracks([init.initialSubtitle]);
          setActiveSubtitleId(init.initialSubtitle.id);
          setSubtitlesEnabled(true);
        }
        if (init.initialSubtitleError) {
          setError(init.initialSubtitleError);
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
  }, []);

  // Persist user preferences cleanly
  const updatePrefs = useCallback((patch: Partial<StudioSessionPrefs>) => {
    setPrefs((prev) => {
      const next = { ...prev, ...patch };
      void persistSessionPrefs(next);
      return next;
    });
  }, []);

  // Probe stream metadata and reset per-clip markers when active track changes
  useEffect(() => {
    setPosition(0);
    setDuration(0);
    setBufferedEnd(0);
    setVideoDimensions(null);
    setProbedInfo(null);
    setAbLoop({ pointA: null, pointB: null });
    setBookmarks([]);

    if (!activeTrack) {
      setPlaying(false);
      setFocusView(false);
      return;
    }

    let cancelled = false;
    (async () => {
      const probed = await probeTrackMetadata(activeTrack);
      if (!cancelled && probed) {
        setProbedInfo(probed);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [activeTrack?.id]);

  // Synchronize HTMLMediaElement audio & rate settings across track transitions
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
      setError(`Playback continues at 1× because this media rejected ${prefs.speed}×`);
    }
  }, [activeTrack?.id, prefs.volume, prefs.muted, prefs.speed, updatePrefs]);

  // Drag-resize handlers for left & right studio panels
  useEffect(() => {
    if (!resizingSide) return;
    const onMove = (e: PointerEvent) => {
      if (resizingSide === 'left') {
        const clamped = Math.min(440, Math.max(220, e.clientX));
        setPrefs((prev) => ({ ...prev, leftWidth: clamped }));
      } else {
        const clamped = Math.min(440, Math.max(230, window.innerWidth - e.clientX));
        setPrefs((prev) => ({ ...prev, rightWidth: clamped }));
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
  }, [resizingSide]);

  const enqueueTracks = useCallback(
    (tracks: MediaTrackItem[], playNew: boolean) => {
      if (tracks.length === 0) {
        setError('No supported local media files were selected');
        return;
      }
      setQueue((prev) => {
        const next = prev.clone();
        const { firstAdded, truncated } = next.enqueue(tracks);
        if (firstAdded === null) {
          setError('The session queue is full (1,000 files)');
          return prev;
        }
        if (truncated) {
          setError('The session queue reached its 1,000-file limit');
        } else {
          setError(null);
        }
        if (playNew || next.current() === null) {
          next.select(firstAdded);
          const chosen = next.currentItem();
          if (chosen) {
            setStatusText(`Playing ${chosen.name}`);
            if (!chosen.path.startsWith('blob:')) {
              const recent = [
                chosen.path,
                ...prefs.recentFiles.filter((p) => p !== chosen.path),
              ].slice(0, 12);
              updatePrefs({ recentFiles: recent });
            }
          }
        } else {
          setStatusText(`Added ${tracks.length} file(s) to session queue`);
        }
        return next;
      });
    },
    [prefs.recentFiles, updatePrefs],
  );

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
      setStatusText(`Playing ${activeTrack.name}`);
    } else {
      el.pause();
      setStatusText('Paused');
    }
  }, [activeTrack]);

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

  const handleFrameStep = useCallback(() => {
    const el = mediaRef.current;
    if (!el || !activeTrack || activeTrack.audioOnly) return;
    if (!el.paused) el.pause();
    const fps = probedInfo?.fps && probedInfo.fps > 0 ? probedInfo.fps : 30;
    handleSeekCommit(el.currentTime + 1 / fps);
    setStatusText(`Stepped +1 frame (${fps} fps)`);
  }, [activeTrack, probedInfo?.fps, handleSeekCommit]);

  const handleSelectTrack = useCallback((index: number) => {
    setQueue((prev) => {
      const next = prev.clone();
      if (next.select(index)) {
        const item = next.currentItem();
        if (item) setStatusText(`Playing ${item.name}`);
        setError(null);
      }
      return next;
    });
  }, []);

  const handleNextTrack = useCallback(() => {
    setQueue((prev) => {
      const nextIdx = prev.nextIndex();
      if (nextIdx === null) return prev;
      const next = prev.clone();
      next.select(nextIdx);
      const item = next.currentItem();
      if (item) setStatusText(`Playing ${item.name}`);
      return next;
    });
  }, []);

  const handlePrevTrack = useCallback(() => {
    const el = mediaRef.current;
    if (el && el.currentTime > 3.0) {
      handleSeekCommit(0);
      return;
    }
    setQueue((prev) => {
      const prevIdx = prev.previousIndex();
      if (prevIdx === null) {
        if (el) el.currentTime = 0;
        return prev;
      }
      const next = prev.clone();
      next.select(prevIdx);
      const item = next.currentItem();
      if (item) setStatusText(`Playing ${item.name}`);
      return next;
    });
  }, [handleSeekCommit]);

  const handleEnded = useCallback(() => {
    const finishIdx = queue.finishedIndex();
    if (finishIdx !== null) {
      if (finishIdx === queue.current()) {
        const el = mediaRef.current;
        if (el) {
          el.currentTime = 0;
          void el.play();
          setStatusText(`Replaying ${activeTrack?.name ?? 'track'}`);
        }
      } else {
        handleSelectTrack(finishIdx);
      }
    } else {
      setPlaying(false);
      setStatusText('Finished');
    }
  }, [queue, activeTrack?.name, handleSelectTrack]);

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
    setQueue((prev) => {
      const next = prev.clone();
      const mode: RepeatMode = next.cycleRepeat();
      updatePrefs({ repeat: mode });
      return next;
    });
  }, [updatePrefs]);

  const handleToggleFocus = useCallback(() => {
    setFocusView((prev) => {
      const next = !prev;
      void setDesktopFullscreen(next);
      return next;
    });
  }, []);

  const handleLoadExternalSubtitle = useCallback(async () => {
    if (!activeTrack) {
      setError('Open a video before loading subtitles');
      return;
    }
    if (isTauriDesktop()) {
      try {
        const sub = await pickExternalSubtitleDesktop();
        if (sub) {
          setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
          setActiveSubtitleId(sub.id);
          setSubtitlesEnabled(true);
          setError(null);
          setStatusText(`Loaded subtitle file ${sub.label}`);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
        setStatusText('Kept the current playback');
      }
      return;
    }
    subtitleInputRef.current?.click();
  }, [activeTrack]);

  const handleSelectEmbeddedSubtitle = useCallback(
    async (streamIndex: number, label: string) => {
      if (!activeTrack) return;
      try {
        const loaded = await extractEmbeddedSubtitleDesktop(
          activeTrack.path,
          streamIndex,
          label,
        );
        setSubtitleTracks((prev) => [...prev.filter((s) => s.id !== loaded.id), loaded]);
        setActiveSubtitleId(loaded.id);
        setSubtitlesEnabled(true);
        setError(null);
        setStatusText(`Selected ${label}`);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    },
    [activeTrack],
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
    setStatusText('Added timecode mark');
  }, [activeTrack, position]);

  // Global studio keyboard shortcuts (strictly suppressed when typing in search/filter inputs)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const activeEl = document.activeElement as HTMLElement | null;
      if (
        shouldSuppressPlayerShortcuts(
          activeEl?.tagName ?? null,
          Boolean(activeEl?.isContentEditable),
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
        setShowShortcuts((v) => !v);
        return;
      }
      if (e.key === 'F11') {
        e.preventDefault();
        if (activeTrack || focusView) handleToggleFocus();
        return;
      }
      if (e.key === 'Escape' && focusView && !showShortcuts && !showAbout) {
        e.preventDefault();
        handleToggleFocus();
        return;
      }

      if (!activeTrack) return;

      if (e.key === ' ' || e.key.toLowerCase() === 'k') {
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
        handleFrameStep();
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
        } else if (subtitleTracks.length > 0) {
          setSubtitlesEnabled(true);
          setActiveSubtitleId(activeSubtitleId ?? subtitleTracks[0].id);
        }
      } else if (e.key === '[') {
        e.preventDefault();
        setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position));
      } else if (e.key === ']') {
        e.preventDefault();
        setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position));
      } else if (e.key === '\\') {
        e.preventDefault();
        setAbLoop({ pointA: null, pointB: null });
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

  // Support `?subText=...` or inline cues loaded via test hook for headless visual verification
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const srtUrl = params.get('srt');
    if (!srtUrl) return;
    let cancelled = false;
    (async () => {
      try {
        const resp = await fetch(srtUrl);
        if (!resp.ok) return;
        const text = await resp.text();
        const blob = new File([text], srtUrl.split('/').pop() || 'captions.srt');
        const sub = await parseBrowserSubtitleFile(blob);
        if (!cancelled) {
          setSubtitleTracks([sub]);
          setActiveSubtitleId(sub.id);
          setSubtitlesEnabled(true);
        }
      } catch {
        // Ignore missing test caption URL
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const resolvedWidth = probedInfo?.width ?? videoDimensions?.width;
  const resolvedHeight = probedInfo?.height ?? videoDimensions?.height;

  return (
    <div
      className="ms-app"
      onDragOver={(e) => {
        e.preventDefault();
        setDragActive(true);
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target) {
          setDragActive(false);
        }
      }}
      onDrop={async (e) => {
        e.preventDefault();
        setDragActive(false);
        if (!e.dataTransfer?.files?.length) return;
        const { mediaFiles, subtitleFile } = filterSupportedBrowserFiles(e.dataTransfer.files);
        if (mediaFiles.length > 0) {
          const items = mediaFiles.map(createTrackFromBrowserFile);
          enqueueTracks(items, true);
        }
        if (subtitleFile) {
          try {
            const sub = await parseBrowserSubtitleFile(subtitleFile);
            setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
            setActiveSubtitleId(sub.id);
            setSubtitlesEnabled(true);
            setError(null);
            setStatusText(`Loaded subtitle file ${sub.label}`);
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
        accept="video/*,audio/*,.mkv,.avi,.flac,.opus,.webm,.mov,.mp4,.mp3,.wav"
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
            setFolderLabel(folderName);
            setFolderItems(mediaFiles.map(createTrackFromBrowserFile));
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
          if (!file) return;
          try {
            const sub = await parseBrowserSubtitleFile(file);
            setSubtitleTracks((prev) => [...prev.filter((s) => s.label !== sub.label), sub]);
            setActiveSubtitleId(sub.id);
            setSubtitlesEnabled(true);
            setError(null);
            setStatusText(`Loaded subtitle file ${sub.label}`);
          } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
            setStatusText('Kept the current playback');
          }
        }}
      />

      {/* Top Studio Header Bar */}
      {!focusView && (
        <header className="ms-topbar">
          <div className="ms-topbar-left">
            <div className="ms-brand">
              <MediaStrikeBrandMark />
              <span className="ms-brand-name">MediaStrike</span>
            </div>

            <div className="ms-divider-v" />

            <div className="ms-now-meta">
              {activeTrack ? (
                <>
                  <span className="ms-now-title" title={activeTrack.path}>
                    {activeTrack.name}
                  </span>
                  <div className="ms-tech-badges">
                    <span className="ms-badge">
                      <span className="ms-badge-dot" />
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
                <span className="ms-now-idle">Local video & audio screening studio</span>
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

            <div className="ms-divider-v" />

            <button
              type="button"
              className={`ms-btn ${prefs.showLeftPanel && prefs.leftTab === 'browser' ? 'ms-btn-active' : ''}`}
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
              className={`ms-btn ${prefs.showLeftPanel && prefs.leftTab === 'inspector' ? 'ms-btn-active' : ''}`}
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
              className={`ms-btn ${prefs.showQueuePanel ? 'ms-btn-active' : ''}`}
              onClick={() => updatePrefs({ showQueuePanel: !prefs.showQueuePanel })}
              title="Toggle session queue (Ctrl+Q)"
            >
              <IconQueue size={14} />
              <span>Queue</span>
              <span className="ms-count-pill">{queue.items().length}</span>
            </button>

            <div className="ms-divider-v" />

            <button
              type="button"
              className="ms-btn ms-btn-ghost"
              disabled={!activeTrack}
              onClick={handleToggleFocus}
              title="Focus theater view (F11)"
            >
              <IconFocus size={14} />
              <span>Focus</span>
            </button>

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
        {!focusView && prefs.showLeftPanel && (
          <>
            <LeftStudioPanel
              width={prefs.leftWidth}
              activeTab={prefs.leftTab}
              onChangeTab={(tab) => updatePrefs({ leftTab: tab })}
              folderLabel={folderLabel}
              folderItems={folderItems}
              recentFiles={prefs.recentFiles}
              activeTrack={activeTrack}
              probedInfo={probedInfo}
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
                const existing = queue
                  .items()
                  .findIndex((q) => q.path === item.path && q.name === item.name);
                if (existing >= 0) {
                  handleSelectTrack(existing);
                } else {
                  enqueueTracks([item], true);
                }
              }}
              onOpenRecentPath={async (path) => {
                const track = await createTrackFromPath(path);
                enqueueTracks([track], true);
              }}
              onAdjustSubtitleOffset={(delta, reset) =>
                setSubtitleOffset((cur) =>
                  reset ? 0 : Math.round(Math.min(5, Math.max(-5, cur + delta)) * 10) / 10,
                )
              }
              onSetLoopA={() =>
                setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position))
              }
              onSetLoopB={() =>
                setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position))
              }
              onClearLoop={() => setAbLoop({ pointA: null, pointB: null })}
              onAddBookmark={handleAddBookmark}
              onJumpBookmark={handleSeekCommit}
              onDeleteBookmark={(id) =>
                setBookmarks((prev) => prev.filter((b) => b.id !== id))
              }
            />
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize left studio drawer"
              className={`ms-splitter ${resizingSide === 'left' ? 'ms-splitter-dragging' : ''}`}
              onPointerDown={() => setResizingSide('left')}
            />
          </>
        )}

        <ScreeningStage
          mediaRef={mediaRef}
          activeTrack={activeTrack}
          playing={playing}
          focusView={focusView}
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
              // Autoplay blocked in browser preview until user interaction; frame 0 still renders cleanly.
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
            setStatusText('Playback stopped');
          }}
          onPlayStateChange={setPlaying}
        />

        {!focusView && prefs.showQueuePanel && (
          <>
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize session queue drawer"
              className={`ms-splitter ${resizingSide === 'right' ? 'ms-splitter-dragging' : ''}`}
              onPointerDown={() => setResizingSide('right')}
            />
            <QueuePanel
              width={prefs.rightWidth}
              items={queue.items()}
              currentIndex={queue.current()}
              onSelectTrack={handleSelectTrack}
              onAddFiles={() => void handleOpenFiles(false)}
              onRemoveTrack={(idx) =>
                setQueue((prev) => {
                  const next = prev.clone();
                  next.remove(idx);
                  return next;
                })
              }
              onMoveTrack={(from, to) =>
                setQueue((prev) => {
                  const next = prev.clone();
                  next.move(from, to);
                  return next;
                })
              }
              onClearQueue={() =>
                setQueue((prev) => {
                  const next = prev.clone();
                  next.clear();
                  return next;
                })
              }
            />
          </>
        )}
      </div>

      {/* Bottom Precision Transport Deck */}
      <TransportDeck
        activeTrack={activeTrack}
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
        statusText={statusText}
        onTogglePlay={handleTogglePlay}
        onPrevTrack={handlePrevTrack}
        onNextTrack={handleNextTrack}
        onSkip={handleSkip}
        onFrameStep={handleFrameStep}
        onSeekCommit={handleSeekCommit}
        onVolumeChange={handleVolumeChange}
        onToggleMute={handleToggleMute}
        onSelectSpeed={handleSelectSpeed}
        onCycleSpeed={handleCycleSpeed}
        onCycleRepeat={handleCycleRepeat}
        onToggleFocus={handleToggleFocus}
        onSetLoopA={() =>
          setAbLoop((cur) => updateAbLoopA(cur, mediaRef.current?.currentTime ?? position))
        }
        onSetLoopB={() =>
          setAbLoop((cur) => updateAbLoopB(cur, mediaRef.current?.currentTime ?? position))
        }
        onClearLoop={() => setAbLoop({ pointA: null, pointB: null })}
        onAddBookmark={handleAddBookmark}
        onSelectSubtitle={(id) => {
          if (id === null) {
            setSubtitlesEnabled(false);
            setStatusText('Subtitles off');
          } else {
            setActiveSubtitleId(id);
            setSubtitlesEnabled(true);
            setStatusText('Switched subtitle track');
          }
        }}
        onSelectEmbeddedSubtitle={(idx, label) =>
          void handleSelectEmbeddedSubtitle(idx, label)
        }
        onLoadExternalSubtitle={() => void handleLoadExternalSubtitle()}
        onAdjustSubtitleOffset={(delta, reset) =>
          setSubtitleOffset((cur) =>
            reset ? 0 : Math.round(Math.min(5, Math.max(-5, cur + delta)) * 10) / 10,
          )
        }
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
