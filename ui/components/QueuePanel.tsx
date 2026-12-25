import { useMemo, useState } from 'react';
import { MAX_QUEUE_ITEMS, type MediaTrackItem } from '../core/playerCore';
import {
  IconChevronDown,
  IconChevronUp,
  IconClose,
  IconFilePlus,
  IconSearch,
  IconTrash,
} from './Icons';

interface QueuePanelProps {
  width: number;
  items: readonly MediaTrackItem[];
  currentIndex: number | null;
  onSelectTrack: (index: number) => void;
  onAddFiles: () => void;
  onRemoveTrack: (index: number) => void;
  onMoveTrack: (from: number, to: number) => void;
  onClearQueue: () => void;
}

export function QueuePanel({
  width,
  items,
  currentIndex,
  onSelectTrack,
  onAddFiles,
  onRemoveTrack,
  onMoveTrack,
  onClearQueue,
}: QueuePanelProps) {
  const [filterText, setFilterText] = useState('');

  const filteredEntries = useMemo(() => {
    const query = filterText.trim().toLowerCase();
    return items
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => !query || item.name.toLowerCase().includes(query));
  }, [items, filterText]);

  return (
    <aside className="ms-side-panel" style={{ width }} aria-label="Session queue">
      <div className="ms-panel-header">
        <div className="ms-panel-title-group">
          <h2 className="ms-panel-title">Session queue</h2>
          <span className="ms-badge" title={`Capacity: ${MAX_QUEUE_ITEMS} tracks`}>
            {items.length}
          </span>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
          <button
            type="button"
            className="ms-btn"
            onClick={onAddFiles}
            title="Add local media files to session queue"
          >
            <IconFilePlus size={14} />
            <span>Add</span>
          </button>
          {items.length > 0 && (
            <button
              type="button"
              className="ms-btn ms-btn-ghost ms-icon-btn"
              onClick={onClearQueue}
              title="Clear session queue"
              aria-label="Clear session queue"
            >
              <IconTrash size={14} />
            </button>
          )}
        </div>
      </div>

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

      <div className="ms-panel-scroll">
        {items.length === 0 ? (
          <div className="ms-panel-empty">
            <span>The session queue is empty.</span>
            <span style={{ fontSize: 12, color: 'var(--ms-text-muted)' }}>
              Add multiple clips to review them back-to-back or drop files anywhere onto the stage.
            </span>
            <button type="button" className="ms-btn" onClick={onAddFiles}>
              <IconFilePlus size={14} />
              <span>Add files</span>
            </button>
          </div>
        ) : filteredEntries.length === 0 ? (
          <div className="ms-panel-empty">
            <span>No queued files match "{filterText}".</span>
            <button
              type="button"
              className="ms-btn"
              onClick={() => setFilterText('')}
            >
              Clear filter
            </button>
          </div>
        ) : (
          filteredEntries.map(({ item, index }) => {
            const isActive = currentIndex === index;
            return (
              <div
                key={item.id}
                role="button"
                tabIndex={0}
                className={`ms-track-row ${isActive ? 'ms-track-row-active' : ''}`}
                onClick={() => onSelectTrack(index)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    onSelectTrack(index);
                  }
                }}
                title={item.path}
              >
                <span className="ms-track-num">
                  {String(index + 1).padStart(2, '0')}
                </span>
                <span className="ms-ext-tag">{item.extension}</span>
                <div className="ms-track-info">
                  <span className="ms-track-name">{item.name}</span>
                </div>
                <div
                  className="ms-row-actions"
                  onClick={(e) => e.stopPropagation()}
                >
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
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
}
