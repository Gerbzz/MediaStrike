import { memo, useMemo, useState } from 'react';
import { fileLabel, formatBytes, type MediaTrackItem } from '../core/playerCore';
import type { Preview, Previews } from '../core/media';
import { clockLabel, watchKey, type WatchHistory } from '../core/studioCore';
import {
  IconAudio, IconFolderOpen, IconPlay, IconPlus, IconSearch, IconSort, IconStage, ToolButton,
} from './Icons';

export function Thumbnail({ item, preview }: { item: MediaTrackItem; preview?: Preview }) {
  if (preview?.image) return <img alt="" draggable={false} src={preview.image} />;
  return item.audioOnly ? <IconAudio size={38} /> : <IconStage size={28} />;
}

interface LibraryProps {
  items: readonly MediaTrackItem[];
  folder: string | null;
  folderItems: readonly MediaTrackItem[];
  previews: Previews;
  history: WatchHistory;
  onPlay: (item: MediaTrackItem) => void;
  onOpenFolder: () => void;
  onAdd: () => void;
}

const Card = memo(function Card({ item, preview, progress, onPlay }: {
  item: MediaTrackItem;
  preview?: Preview;
  progress?: WatchHistory[number];
  onPlay: LibraryProps['onPlay'];
}) {
  const duration = progress?.duration ?? preview?.duration;
  const size = formatBytes(item.sizeBytes ?? preview?.size);
  return (
    <button className="ms-media-card" onClick={() => onPlay(item)} aria-label={`Play ${item.name}`} title={item.name}>
      <span className="ms-thumbnail">
        <Thumbnail item={item} preview={preview} />
        <span className="ms-type-chip">{item.extension}</span>
        <span className="ms-duration">{duration ? clockLabel(duration) : '–:––'}</span>
        <span className="ms-card-play"><IconPlay size={23} /></span>
        {progress && <progress aria-label="Watched" value={progress.position} max={progress.duration} />}
      </span>
      <strong>{item.name.replace(/\.[a-z0-9]{2,5}$/i, '')}</strong>
      <small>{progress ? `${clockLabel(progress.duration - progress.position)} left` :
        [item.audioOnly ? 'Audio' : 'Video', size !== '—' && size].filter(Boolean).join(' · ')}</small>
    </button>
  );
});

export function MediaLibrary({ items, folder, folderItems, history, previews, onPlay, onOpenFolder, onAdd }: LibraryProps) {
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState('Name');
  const [ascending, setAscending] = useState(true);
  const [all, setAll] = useState(!folder);
  const source = all ? items : folderItems;
  const filtered = useMemo(() => {
    const result = source.filter((item) => item.name.toLowerCase().includes(query.trim().toLowerCase()));
    const order = (a: MediaTrackItem, b: MediaTrackItem) => {
      if (sort === 'Type') return a.extension.localeCompare(b.extension);
      if (sort === 'Size') return (a.sizeBytes ?? previews.get(a.mediaUrl)?.size ?? 0)
        - (b.sizeBytes ?? previews.get(b.mediaUrl)?.size ?? 0);
      if (sort === 'Duration') return (previews.get(a.mediaUrl)?.duration ?? 0) - (previews.get(b.mediaUrl)?.duration ?? 0);
      return 0;
    };
    return result.sort((a, b) => (order(a, b) || a.name.localeCompare(b.name, undefined, { numeric: true })) * (ascending ? 1 : -1));
  }, [source, sort, query, ascending, previews]);
  const byKey = useMemo(() => new Map(filtered.map((t) => [watchKey(t), t])), [filtered]);
  const recent = history.filter(({ key }) => byKey.has(key)).slice(0, 12);
  return (
    <main className="ms-library" aria-label="Media library">
      <div className="ms-library-toolbar">
        <nav aria-label="Folder breadcrumb">
          <button onClick={() => setAll(true)} aria-current={all ? 'page' : undefined}>Media library</button>
          {folder && <><span>›</span><button onClick={() => setAll(false)} title={folder}
            aria-current={!all ? 'page' : undefined}>{fileLabel(folder)}</button></>}
          <span className="ms-badge">{filtered.length}</span>
        </nav>
        <label className="ms-search-wrap"><IconSearch size={16} />
          <input type="search" placeholder="Search library" aria-label="Search library"
            value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <div className="ms-sort">
          <ToolButton label={ascending ? 'Sort descending' : 'Sort ascending'} onClick={() => setAscending(!ascending)}><IconSort /></ToolButton>
          <select value={sort} onChange={(e) => setSort(e.target.value)} aria-label="Sort by">
            {['Name', 'Type', 'Size', 'Duration'].map((key) => <option key={key}>{key}</option>)}
          </select>
        </div>
        <button className="ms-btn" onClick={onOpenFolder}><IconFolderOpen size={16} />Open folder</button>
        <button className="ms-btn ms-btn-primary" onClick={() => { setAll(true); onAdd(); }}><IconPlus />Add files</button>
      </div>
      {recent.length > 0 && !query && <section aria-label="Continue Watching">
        <h2>Continue Watching</h2>
        <div className="ms-shelf">
          {recent.map((progress) => {
            const item = byKey.get(progress.key)!;
            return <Card key={item.id} item={item} preview={previews.get(item.mediaUrl)} onPlay={onPlay} progress={progress} />;
          })}
        </div>
      </section>}
      <section aria-label="Media grid">
        <h2>{query ? 'Search results' : all ? 'All media' : 'In this folder'}</h2>
        <div className="ms-grid">
          {filtered.map((item) => <Card key={item.id} item={item} preview={previews.get(item.mediaUrl)} onPlay={onPlay} />)}
        </div>
        {!filtered.length && <div className="ms-panel-empty">{query ? 'No matching media.' : 'Open a folder or add video and audio files to your library.'}</div>}
      </section>
    </main>
  );
}
