import { useMemo, useRef, useState } from 'react';
import {
  fileLabel,
  formatBytes,
  formatSpeedLabel,
  formatTimePrecise,
  type AbLoopRange,
  type MediaTrackItem,
  type SubtitleSource,
  type TimeBookmark,
} from '../core/playerCore';
import type { ProbedMediaInfo } from '../core/bridge';
import { useVirtualWindow } from '../core/useVirtualWindow';
import {
  IconBookmark,
  IconChevronDown,
  IconChevronUp,
  IconClose,
  IconFolderOpen,
  IconSearch,
} from './Icons';

interface LeftStudioPanelProps {
  width: number;
  activeTab: 'browser' | 'inspector';
  folderLabel: string | null;
  folderItems: readonly MediaTrackItem[];
  recentFiles: readonly string[];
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
  onChooseFolder: () => void;
  onPlayFolderItem: (item: MediaTrackItem) => void;
  onOpenRecentPath: (path: string) => void;
  onAdjustSubtitleOffset: (delta: number, reset?: boolean) => void;
  onSetLoopA: () => void;
  onSetLoopB: () => void;
  onClearLoop: () => void;
  onAddBookmark: () => void;
  onJumpBookmark: (seconds: number) => void;
  onDeleteBookmark: (id: string) => void;
}

const FOLDER_ROW_HEIGHT = 48;

export function LeftStudioPanel({
  width,
  activeTab,
  folderLabel,
  folderItems,
  recentFiles,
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
  onChooseFolder,
  onPlayFolderItem,
  onOpenRecentPath,
  onAdjustSubtitleOffset,
  onSetLoopA,
  onSetLoopB,
  onClearLoop,
  onAddBookmark,
  onJumpBookmark,
  onDeleteBookmark,
}: LeftStudioPanelProps) {
  const [searchQuery, setSearchQuery] = useState('');
  const [ascending, setAscending] = useState(true);
  const [showRecents, setShowRecents] = useState(true);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  const filteredFolderItems = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    const list = folderItems.filter(
      (item) => !query || item.name.toLowerCase().includes(query),
    );
    const sorted = [...list].sort((a, b) =>
      a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }),
    );
    if (!ascending) sorted.reverse();
    return sorted;
  }, [folderItems, searchQuery, ascending]);

  const vWindow = useVirtualWindow(scrollRef, {
    count: filteredFolderItems.length,
    rowHeight: FOLDER_ROW_HEIGHT,
  });

  const visibleFolderItems = vWindow.virtualized
    ? filteredFolderItems.slice(vWindow.startIndex, vWindow.endIndex)
    : filteredFolderItems;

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
    return activeTrack.audioOnly
      ? `${activeTrack.extension} · ffprobe unavailable`
      : 'ffprobe unavailable';
  })();

  const formattedOffset =
    subtitleOffset >= 0 ? `+${subtitleOffset.toFixed(1)}s` : `${subtitleOffset.toFixed(1)}s`;

  return (
    <aside
      className="ms-side-panel"
      style={{ width }}
      aria-label={activeTab === 'browser' ? 'Local folder browser' : 'Stream inspector and marks'}
    >
      {activeTab === 'browser' ? (
        <>
          <div className="ms-panel-header">
            <div className="ms-panel-title-group">
              <h2 className="ms-panel-title" title={folderLabel ?? undefined}>
                {folderLabel ? fileLabel(folderLabel) : 'Folder browser'}
              </h2>
            </div>
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              onClick={onChooseFolder}
              title="Choose a local media folder"
            >
              <IconFolderOpen size={13} />
              <span>Choose folder</span>
            </button>
          </div>

          {folderItems.length > 0 && (
            <div className="ms-panel-toolbar">
              <div className="ms-search-wrap">
                <span className="ms-search-icon">
                  <IconSearch size={13} />
                </span>
                <input
                  type="text"
                  className="ms-search-input"
                  placeholder="Search folder…"
                  aria-label="Search folder"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Escape') {
                      e.stopPropagation();
                      setSearchQuery('');
                      e.currentTarget.blur();
                    }
                  }}
                />
                {searchQuery && (
                  <button
                    type="button"
                    className="ms-search-clear"
                    aria-label="Clear folder search"
                    onClick={() => setSearchQuery('')}
                  >
                    <IconClose size={12} />
                  </button>
                )}
              </div>

              <div className="ms-subbar">
                <span>
                  {filteredFolderItems.length} of {folderItems.length} files
                </span>
                <button
                  type="button"
                  className="ms-btn ms-btn-ghost ms-btn-compact"
                  onClick={() => setAscending((prev) => !prev)}
                >
                  {ascending ? 'Name A–Z' : 'Name Z–A'}
                </button>
              </div>
            </div>
          )}

          <div ref={scrollRef} className="ms-panel-scroll" onScroll={vWindow.onScroll}>
            {folderLabel === null && folderItems.length === 0 ? (
              <div className="ms-panel-empty">
                <span>
                  Select a local folder above to browse video and audio clips alongside playback.
                </span>
              </div>
            ) : folderItems.length === 0 ? (
              <div className="ms-panel-empty">
                <span>No supported video or audio files were found in this folder.</span>
              </div>
            ) : filteredFolderItems.length === 0 ? (
              <div className="ms-panel-empty">
                <span>No files match "{searchQuery}".</span>
                <button
                  type="button"
                  className="ms-btn ms-btn-compact"
                  onClick={() => setSearchQuery('')}
                >
                  Clear search
                </button>
              </div>
            ) : (
              <div
                style={
                  vWindow.virtualized
                    ? { height: vWindow.totalHeight, position: 'relative' }
                    : undefined
                }
              >
                <ul
                  className="ms-track-list"
                  aria-label="Folder media files"
                  style={
                    vWindow.virtualized
                      ? {
                          position: 'absolute',
                          top: vWindow.offsetTop,
                          left: 0,
                          right: 0,
                        }
                      : undefined
                  }
                >
                  {visibleFolderItems.map((item) => {
                    const isActive =
                      activeTrack !== null &&
                      (activeTrack.path === item.path || activeTrack.name === item.name);
                    return (
                      <li
                        key={item.id}
                        className={`ms-track-item ms-folder-row ${isActive ? 'ms-track-item-active' : ''}`}
                      >
                        <button
                          type="button"
                          className="ms-track-main"
                          aria-current={isActive ? 'true' : undefined}
                          onClick={() => onPlayFolderItem(item)}
                          title={item.path}
                        >
                          {isActive && <span className="ms-active-dot" aria-hidden="true" />}
                          <span className="ms-ext-tag">{item.extension}</span>
                          <div className="ms-track-info">
                            <span className="ms-track-name">{item.name}</span>
                            {item.sizeBytes !== undefined && (
                              <span className="ms-track-sub">{formatBytes(item.sizeBytes)}</span>
                            )}
                          </div>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}

            {recentFiles.length > 0 && (
              <div className="ms-recent-section">
                <button
                  type="button"
                  className="ms-recent-toggle"
                  aria-expanded={showRecents}
                  onClick={() => setShowRecents((v) => !v)}
                >
                  <span>Recent files ({recentFiles.length})</span>
                  {showRecents ? <IconChevronUp size={13} /> : <IconChevronDown size={13} />}
                </button>
                {showRecents && (
                  <ul className="ms-track-list" aria-label="Recent files">
                    {recentFiles.map((recentPath) => (
                      <li key={recentPath} className="ms-track-item">
                        <button
                          type="button"
                          className="ms-track-main"
                          onClick={() => onOpenRecentPath(recentPath)}
                          title={recentPath}
                        >
                          <span className="ms-track-name">{fileLabel(recentPath)}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>
        </>
      ) : (
        <>
          <div className="ms-panel-header">
            <div className="ms-panel-title-group">
              <h2 className="ms-panel-title">Stream inspector</h2>
            </div>
            {activeTrack && (
              <span className="ms-badge">
                <span className="ms-badge-dot" />
                {activeTrack.extension}
              </span>
            )}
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

                  {probedInfo?.bitrateKbps !== undefined && (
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
        </>
      )}
    </aside>
  );
}
