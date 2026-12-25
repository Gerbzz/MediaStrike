import { useMemo, useState } from 'react';
import {
  fileLabel,
  formatBytes,
  formatTimePrecise,
  type AbLoopRange,
  type MediaTrackItem,
  type SubtitleSource,
  type TimeBookmark,
} from '../core/playerCore';
import type { ProbedMediaInfo } from '../core/bridge';
import {
  IconBookmark,
  IconClose,
  IconFolderOpen,
  IconInspector,
  IconSearch,
} from './Icons';

interface LeftStudioPanelProps {
  width: number;
  activeTab: 'browser' | 'inspector';
  onChangeTab: (tab: 'browser' | 'inspector') => void;
  folderLabel: string | null;
  folderItems: readonly MediaTrackItem[];
  recentFiles: readonly string[];
  activeTrack: MediaTrackItem | null;
  probedInfo: ProbedMediaInfo | null;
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

export function LeftStudioPanel({
  width,
  activeTab,
  onChangeTab,
  folderLabel,
  folderItems,
  recentFiles,
  activeTrack,
  probedInfo,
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

  const resolvedWidth = probedInfo?.width ?? videoDimensions?.width;
  const resolvedHeight = probedInfo?.height ?? videoDimensions?.height;

  return (
    <aside
      className="ms-side-panel"
      style={{ width }}
      aria-label="Media browser and stream inspector"
    >
      <div className="ms-panel-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'browser'}
          aria-label="Folder browser"
          className={`ms-tab-btn ${activeTab === 'browser' ? 'ms-tab-btn-active' : ''}`}
          onClick={() => onChangeTab('browser')}
        >
          <IconFolderOpen size={14} />
          <span>Browser</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'inspector'}
          aria-label="Inspector and marks"
          className={`ms-tab-btn ${activeTab === 'inspector' ? 'ms-tab-btn-active' : ''}`}
          onClick={() => onChangeTab('inspector')}
        >
          <IconInspector size={14} />
          <span>Inspector</span>
        </button>
      </div>

      {activeTab === 'browser' ? (
        <>
          <div className="ms-panel-header">
            <div className="ms-panel-title-group">
              <h2 className="ms-panel-title" title={folderLabel ?? undefined}>
                {folderLabel ? fileLabel(folderLabel) : 'Local folder'}
              </h2>
            </div>
            <button
              type="button"
              className="ms-btn"
              onClick={onChooseFolder}
              title="Choose a local media folder"
            >
              <IconFolderOpen size={14} />
              <span>Choose folder</span>
            </button>
          </div>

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

            {folderItems.length > 0 && (
              <div className="ms-subbar">
                <span>
                  {filteredFolderItems.length} of {folderItems.length} files
                </span>
                <button
                  type="button"
                  className="ms-btn ms-btn-ghost"
                  style={{ height: 22, padding: '0 7px', fontSize: 11.5 }}
                  onClick={() => setAscending((prev) => !prev)}
                >
                  {ascending ? 'Name A–Z' : 'Name Z–A'}
                </button>
              </div>
            )}
          </div>

          <div className="ms-panel-scroll">
            {folderLabel === null && folderItems.length === 0 ? (
              <div className="ms-panel-empty">
                <span>
                  Choose a folder to browse local video and audio clips without leaving playback.
                </span>
                <button type="button" className="ms-btn" onClick={onChooseFolder}>
                  <IconFolderOpen size={14} />
                  <span>Browse local folder</span>
                </button>

                {recentFiles.length > 0 && (
                  <div style={{ width: '100%', marginTop: 12 }}>
                    <div
                      style={{
                        fontSize: 11.5,
                        fontWeight: 600,
                        color: 'var(--ms-text-primary)',
                        marginBottom: 6,
                      }}
                    >
                      Recent files
                    </div>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 3 }}>
                      {recentFiles.map((recentPath) => (
                        <button
                          key={recentPath}
                          type="button"
                          className="ms-track-row"
                          onClick={() => onOpenRecentPath(recentPath)}
                          title={recentPath}
                        >
                          <span className="ms-track-name">{fileLabel(recentPath)}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}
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
                  className="ms-btn"
                  onClick={() => setSearchQuery('')}
                >
                  Clear search
                </button>
              </div>
            ) : (
              filteredFolderItems.map((item) => {
                const isActive =
                  activeTrack !== null &&
                  (activeTrack.path === item.path || activeTrack.name === item.name);
                return (
                  <div
                    key={item.id}
                    role="button"
                    tabIndex={0}
                    className={`ms-track-row ${isActive ? 'ms-track-row-active' : ''}`}
                    onClick={() => onPlayFolderItem(item)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        onPlayFolderItem(item);
                      }
                    }}
                    title={item.path}
                  >
                    <span className="ms-ext-tag">{item.extension}</span>
                    <div className="ms-track-info">
                      <span className="ms-track-name">{item.name}</span>
                      {item.sizeBytes !== undefined && (
                        <span className="ms-track-sub">{formatBytes(item.sizeBytes)}</span>
                      )}
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </>
      ) : (
        <div className="ms-inspector-wrap">
          <section className="ms-card" aria-label="Stream telemetry">
            <div className="ms-card-header">
              <h3 className="ms-card-title">Stream telemetry</h3>
              {activeTrack && (
                <span className="ms-badge">
                  <span className="ms-badge-dot" />
                  {activeTrack.extension}
                </span>
              )}
            </div>

            {!activeTrack ? (
              <span style={{ color: 'var(--ms-text-secondary)', fontSize: 12 }}>
                Open a video or audio file to inspect container, codec, resolution, and stream properties.
              </span>
            ) : (
              <div className="ms-kv-grid">
                <span className="ms-kv-key">File</span>
                <span className="ms-kv-val" title={activeTrack.name}>
                  {activeTrack.name}
                </span>

                <span className="ms-kv-key">Size</span>
                <span className="ms-kv-val">
                  {formatBytes(probedInfo?.fileSizeBytes ?? activeTrack.sizeBytes)}
                </span>

                <span className="ms-kv-key">Duration</span>
                <span className="ms-kv-val">
                  {duration > 0 ? formatTimePrecise(duration) : 'Probing…'}
                </span>

                {!activeTrack.audioOnly && (
                  <>
                    <span className="ms-kv-key">Resolution</span>
                    <span className="ms-kv-val">
                      {resolvedWidth && resolvedHeight
                        ? `${resolvedWidth} × ${resolvedHeight}`
                        : 'Detecting…'}
                    </span>

                    <span className="ms-kv-key">Video stream</span>
                    <span className="ms-kv-val">
                      {probedInfo?.videoCodec
                        ? `${probedInfo.videoCodec}${probedInfo.fps ? ` · ${probedInfo.fps} fps` : ''}`
                        : 'Hardware GPU decode'}
                    </span>
                  </>
                )}

                <span className="ms-kv-key">Audio output</span>
                <span className="ms-kv-val">
                  {muted
                    ? `Muted (${Math.round(volume * 100)}%)`
                    : `${probedInfo?.audioCodec ? `${probedInfo.audioCodec} · ` : ''}${Math.round(volume * 100)}%`}
                </span>

                <span className="ms-kv-key">Speed</span>
                <span className="ms-kv-val">{speed.toFixed(2).replace(/\.00$/, '.0')}×</span>

                <span className="ms-kv-key">Subtitles</span>
                <span className="ms-kv-val">
                  {activeSubtitle ? activeSubtitle.label : 'Off'}
                </span>
              </div>
            )}
          </section>

          <section className="ms-card" aria-label="Subtitle sync offset">
            <div className="ms-card-header">
              <h3 className="ms-card-title">Caption sync offset</h3>
              <span className="ms-badge">
                {subtitleOffset >= 0 ? `+${subtitleOffset.toFixed(1)}s` : `${subtitleOffset.toFixed(1)}s`}
              </span>
            </div>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className="ms-btn"
                style={{ flex: 1 }}
                disabled={!activeSubtitle}
                onClick={() => onAdjustSubtitleOffset(-0.1)}
              >
                −0.1s
              </button>
              <button
                type="button"
                className="ms-btn"
                disabled={!activeSubtitle || Math.abs(subtitleOffset) < 0.01}
                onClick={() => onAdjustSubtitleOffset(0, true)}
              >
                Reset
              </button>
              <button
                type="button"
                className="ms-btn"
                style={{ flex: 1 }}
                disabled={!activeSubtitle}
                onClick={() => onAdjustSubtitleOffset(0.1)}
              >
                +0.1s
              </button>
            </div>
          </section>

          <section className="ms-card" aria-label="A-B loop and timecode marks">
            <div className="ms-card-header">
              <h3 className="ms-card-title">A–B loop & marks</h3>
              {abLoop.pointA !== null && (
                <span className="ms-badge ms-badge-accent">
                  {formatTimePrecise(abLoop.pointA)} →{' '}
                  {abLoop.pointB !== null ? formatTimePrecise(abLoop.pointB) : '…'}
                </span>
              )}
            </div>

            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className={`ms-btn ${abLoop.pointA !== null ? 'ms-btn-active' : ''}`}
                style={{ flex: 1 }}
                disabled={!activeTrack}
                onClick={onSetLoopA}
                title="Set loop start [ "
              >
                Set A
              </button>
              <button
                type="button"
                className={`ms-btn ${abLoop.pointB !== null ? 'ms-btn-active' : ''}`}
                style={{ flex: 1 }}
                disabled={!activeTrack}
                onClick={onSetLoopB}
                title="Set loop end ]"
              >
                Set B
              </button>
              <button
                type="button"
                className="ms-btn"
                disabled={abLoop.pointA === null && abLoop.pointB === null}
                onClick={onClearLoop}
                title="Clear A-B loop \"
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
              <div style={{ display: 'flex', flexDirection: 'column', gap: 4, marginTop: 2 }}>
                {bookmarks.map((bm) => (
                  <div
                    key={bm.id}
                    className="ms-track-row"
                    style={{ minHeight: 30, padding: '3px 8px' }}
                    onClick={() => onJumpBookmark(bm.timeSecs)}
                  >
                    <span className="ms-track-num" style={{ width: 'auto', color: 'var(--ms-accent-hover)' }}>
                      {formatTimePrecise(bm.timeSecs)}
                    </span>
                    <span className="ms-track-name" style={{ flex: 1 }}>
                      {bm.label}
                    </span>
                    <button
                      type="button"
                      className="ms-mini-btn ms-mini-btn-danger"
                      aria-label={`Remove ${bm.label}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteBookmark(bm.id);
                      }}
                    >
                      <IconClose size={12} />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>
      )}
    </aside>
  );
}
