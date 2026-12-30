import { useEffect, useMemo, useRef, useState } from 'react';
import { Thumbnail } from './MediaLibrary';
import type { Previews } from '../core/media';
import { clockLabel } from '../core/studioCore';
import { MAX_QUEUE_ITEMS, repeatModeLabel, type RepeatMode, type MediaTrackItem } from '../core/playerCore';
import { useVirtualWindow } from '../core/useVirtualWindow';
import {
  IconChevronDown,
  IconChevronUp,
  IconClose,
  IconPlus, IconShuffle, IconRepeat, IconRepeatOne, IconAudio, ToolButton,
  IconSearch,
  IconTrash,
} from './Icons';

interface QueuePanelProps {
  width: number;
  repeat: RepeatMode;
  shuffle: boolean;
  previews: Previews;
  duration: number;
  codec?: string;
  onRepeat: () => void;
  onShuffle: () => void;
  onClose: () => void;
  items: readonly MediaTrackItem[];
  currentIndex: number | null;
  onSelectTrack: (index: number) => void;
  onAddFiles: () => void;
  onRemoveTrack: (index: number) => void;
  onMoveTrack: (from: number, to: number) => void;
  onClearQueue: () => void;
}

const QUEUE_ROW_HEIGHT = 66;

export function QueuePanel({
  width, repeat, shuffle, previews, duration, codec, onRepeat, onShuffle, onClose,
  items,
  currentIndex,
  onSelectTrack,
  onAddFiles,
  onRemoveTrack,
  onMoveTrack,
  onClearQueue,
}: QueuePanelProps) {
  const [filterText, setFilterText] = useState('');
  const [confirmClear, setConfirmClear] = useState(false);
  const [dragFromIdx, setDragFromIdx] = useState<number | null>(null);
  const [dragOverIdx, setDragOverIdx] = useState<number | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (items.length === 0) {
      setConfirmClear(false);
    }
  }, [items.length]);

  useEffect(() => {
    if (!confirmClear) return;
    const timer = window.setTimeout(() => setConfirmClear(false), 6000);
    return () => window.clearTimeout(timer);
  }, [confirmClear]);

  const filteredEntries = useMemo(() => {
    const query = filterText.trim().toLowerCase();
    return items
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => !query || item.name.toLowerCase().includes(query));
  }, [items, filterText]);

  const vWindow = useVirtualWindow(scrollRef, {
    count: filteredEntries.length,
    rowHeight: QUEUE_ROW_HEIGHT,
  });

  const visibleEntries = vWindow.virtualized
    ? filteredEntries.slice(vWindow.startIndex, vWindow.endIndex)
    : filteredEntries;

  const canDragReorder = filterText.trim() === '' && items.length > 1;

  return (
    <aside className="ms-side-panel" style={{ width }} aria-label="Session queue">
      <div className="ms-panel-header">
        <div className="ms-panel-title-group">
          <h2 className="ms-panel-title">Playlist</h2>
          <span className="ms-badge" title={`Capacity: ${MAX_QUEUE_ITEMS} tracks`}>
            {items.length}
          </span>
        </div>

        <div className="ms-queue-options">
          <ToolButton label="Shuffle" active={shuffle} onClick={onShuffle}><IconShuffle /></ToolButton>
          <ToolButton label={repeatModeLabel(repeat)} tip={`${repeatModeLabel(repeat)} (R)`} active={repeat !== 'off'} onClick={onRepeat}>
            {repeat === 'one' ? <IconRepeatOne size={18} /> : <IconRepeat size={18} />}
          </ToolButton>
          <ToolButton label="Close playlist" onClick={onClose}><IconClose size={18} /></ToolButton>
        </div>
      </div>

      {confirmClear && items.length > 0 && (
        <div
          className="ms-confirm-bar"
          role="region"
          aria-label="Confirm clearing session queue"
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.stopPropagation();
              setConfirmClear(false);
            }
          }}
        >
          <span>
            Clear {items.length === 1 ? '1 track' : `all ${items.length} tracks`}?
          </span>
          <div className="ms-confirm-actions">
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              onClick={() => setConfirmClear(false)}
            >
              Cancel
            </button>
            <button
              type="button"
              className="ms-btn ms-btn-danger ms-btn-compact"
              onClick={() => {
                setConfirmClear(false);
                onClearQueue();
              }}
            >
              Clear queue
            </button>
          </div>
        </div>
      )}

      {items.length > 0 && (
        <div className="ms-panel-toolbar">
          <div className="ms-search-wrap">
            <span className="ms-search-icon">
              <IconSearch size={13} />
            </span>
            <input
              type="text"
              className="ms-search-input"
              placeholder="Filter queue…"
              aria-label="Filter queue"
              value={filterText}
              onChange={(e) => setFilterText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Escape') {
                  e.stopPropagation();
                  setFilterText('');
                  e.currentTarget.blur();
                }
              }}
            />
            {filterText && (
              <button
                type="button"
                className="ms-search-clear"
                aria-label="Clear queue filter"
                onClick={() => setFilterText('')}
              >
                <IconClose size={12} />
              </button>
            )}
          </div>

          {filterText.trim() !== '' && (
            <div className="ms-subbar">
              <span>
                {filteredEntries.length} of {items.length} queued
              </span>
            </div>
          )}
        </div>
      )}

      <div ref={scrollRef} className="ms-panel-scroll" onScroll={vWindow.onScroll}>
        {items.length === 0 ? (
          <div className="ms-panel-empty">
            <span>The session queue is empty.</span>
            <span style={{ fontSize: 12, color: 'var(--ms-text-muted)' }}>
              Add files or drop media onto the stage.
            </span>
          </div>
        ) : filteredEntries.length === 0 ? (
          <div className="ms-panel-empty">
            <span>No queued files match "{filterText}".</span>
            <button
              type="button"
              className="ms-btn ms-btn-compact"
              onClick={() => setFilterText('')}
            >
              Clear filter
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
              aria-label="Queued media tracks"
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
              {visibleEntries.map(({ item, index }) => {
                const isActive = currentIndex === index;
                const preview = previews.get(item.mediaUrl);
                const seconds = (isActive && duration) || preview?.duration;
                const isDragOver = dragOverIdx === index && dragFromIdx !== index;
                return (
                  <li
                    key={item.id}
                    className={`ms-track-item ms-queue-row ${isActive ? 'ms-track-item-active' : ''} ${isDragOver ? 'ms-track-item-dragover' : ''}`}
                    draggable={canDragReorder}
                    onDragStart={(e) => {
                      if (!canDragReorder) return;
                      setDragFromIdx(index);
                      e.dataTransfer.effectAllowed = 'move';
                      e.dataTransfer.setData('text/plain', String(index));
                    }}
                    onDragOver={(e) => {
                      if (!canDragReorder || dragFromIdx === null) return;
                      e.preventDefault();
                      e.dataTransfer.dropEffect = 'move';
                      if (dragOverIdx !== index) setDragOverIdx(index);
                    }}
                    onDrop={(e) => {
                      if (!canDragReorder || dragFromIdx === null) return;
                      e.preventDefault();
                      e.stopPropagation();
                      const from = dragFromIdx;
                      setDragFromIdx(null);
                      setDragOverIdx(null);
                      if (from !== index) {
                        onMoveTrack(from, index);
                      }
                    }}
                    onDragEnd={() => {
                      setDragFromIdx(null);
                      setDragOverIdx(null);
                    }}
                  >
                    <button
                      type="button"
                      className="ms-track-main"
                      aria-current={isActive ? 'true' : undefined}
                      onClick={() => onSelectTrack(index)}
                      title={canDragReorder ? `${item.path} (drag row to reorder)` : item.path}
                    >
                      <span className="ms-track-art">
                        <Thumbnail item={item} preview={preview} />
                        {isActive && <span className="ms-now-icon"><IconAudio size={19} /></span>}
                      </span>
                      <span className="ms-track-info">
                        <span className="ms-track-name">{item.name}</span>
                        <span className="ms-track-meta">
                          <span className="ms-ext-tag">{isActive && codec ? codec : item.extension}</span>
                          <span>{seconds ? clockLabel(seconds) : '–:––'}</span>
                        </span>
                      </span>
                    </button>

                    <div className="ms-row-actions">
                      <button
                        type="button"
                        className="ms-mini-btn"
                        disabled={index === 0}
                        aria-label={`Move ${item.name} up`}
                        title="Move up"
                        onClick={() => onMoveTrack(index, index - 1)}
                      >
                        <IconChevronUp size={13} />
                      </button>
                      <button
                        type="button"
                        className="ms-mini-btn"
                        disabled={index === items.length - 1}
                        aria-label={`Move ${item.name} down`}
                        title="Move down"
                        onClick={() => onMoveTrack(index, index + 1)}
                      >
                        <IconChevronDown size={13} />
                      </button>
                      <button
                        type="button"
                        className="ms-mini-btn ms-mini-btn-danger"
                        aria-label={`Remove ${item.name} from queue`}
                        title="Remove from queue"
                        onClick={() => onRemoveTrack(index)}
                      >
                        <IconClose size={13} />
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          </div>
        )}
      </div>
      <div className="ms-panel-footer">
        <button className="ms-btn" onClick={onAddFiles}><IconPlus />Add files</button>
        <button className="ms-btn ms-btn-ghost" aria-label="Clear session queue" disabled={!items.length}
          aria-expanded={confirmClear} onClick={() => setConfirmClear(!confirmClear)}><IconTrash />Clear</button>
      </div>
    </aside>
  );
}
