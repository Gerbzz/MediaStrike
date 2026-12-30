//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioTableViewDelegate.m`.
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN (GPL-2.0-or-later)
//! - Core VLC primitive mappings preserve LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! Provides the macOS audio-library `NSTableView` delegate logic:
//! - Defaults `cell_view_identifier` to `VLCAudioLibraryCellIdentifier`.
//! - Resolves column cell views and formatted text (title, duration, cached
//!   album artist / album title / genre, play count, calendar year from Unix
//!   epoch timestamp, or playing-indicator cell) when displaying
//!   `VLCLibrarySongsTableViewIdentifier`.
//! - Falls back to the base `VLCLibraryTableViewDelegate` item-cell path for
//!   other audio library groupings (artists, albums, genres).
//! - Forwards `tableViewSelectionDidChange:` row indices to
//!   `VLCLibraryAudioDataSource`.

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// Default cell view identifier set in `-[VLCLibraryAudioTableViewDelegate init]`.
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Default cell view identifier of the parent `VLCLibraryTableViewDelegate`.
pub const VLC_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

/// Table view identifier for the flat songs list in the audio library.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER: &str = "VLCLibrarySongsTableViewIdentifier";

// Column identifiers defined in `VLCLibraryAudioDataSource.m`.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewTitleColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewDurationColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewArtistColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewAlbumColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewGenreColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewPlayCountColumnIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewYearColumnIdentifier";

// Cell view identifiers used in `VLCLibraryAudioTableViewDelegate.m`.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewTitleTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewDurationTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewArtistTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewAlbumTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewGenreTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewPlayCountTableCellViewIdentifier";
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewYearTableCellViewIdentifier";

/// Parent grouping context (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryParentType {
    #[default]
    Unknown,
    AudioRoot,
    VideoRoot,
    Album,
    Artist,
    Genre,
    Playlist,
    Show,
}

/// Known columns of the audio library songs `NSTableView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SongsTableColumn {
    SongPlaying,
    Title,
    Duration,
    Artist,
    Album,
    Genre,
    PlayCount,
    Year,
}

impl SongsTableColumn {
    /// Parses an upstream `NSTableColumn.identifier` string.
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER => Some(Self::SongPlaying),
            VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER => Some(Self::Title),
            VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER => Some(Self::Duration),
            VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER => Some(Self::Artist),
            VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER => Some(Self::Album),
            VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER => Some(Self::Genre),
            VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER => Some(Self::PlayCount),
            VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER => Some(Self::Year),
            _ => None,
        }
    }

    /// Returns the column's upstream `NSTableColumn.identifier` string.
    pub const fn column_identifier(self) -> &'static str {
        match self {
            Self::SongPlaying => VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER,
            Self::Title => VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
            Self::Duration => VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER,
            Self::Artist => VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER,
            Self::Album => VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER,
            Self::Genre => VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER,
            Self::PlayCount => VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER,
            Self::Year => VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER,
        }
    }

    /// Returns the corresponding `NSTableCellView` nib/reuse identifier.
    pub const fn cell_identifier(self) -> &'static str {
        match self {
            Self::SongPlaying => VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER,
            Self::Title => VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_CELL_IDENTIFIER,
            Self::Duration => VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_CELL_IDENTIFIER,
            Self::Artist => VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_CELL_IDENTIFIER,
            Self::Album => VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_CELL_IDENTIFIER,
            Self::Genre => VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_CELL_IDENTIFIER,
            Self::PlayCount => VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_CELL_IDENTIFIER,
            Self::Year => VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_CELL_IDENTIFIER,
        }
    }
}

/// Representation of `VLCMediaLibraryMediaItem` fields used by the audio table delegate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub title: String,
    pub duration_string: String,
    pub duration_ticks: VlcTick,
    pub play_count: u32,
    /// Release date stored by libvlc medialibrary as a Unix timestamp in seconds (0 when unset).
    pub year: i64,
}

/// Polymorphic media library item (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItem {
    MediaItem(MediaLibraryMediaItem),
    Album { library_id: i64, title: String },
    Artist { library_id: i64, name: String },
    Genre { library_id: i64, name: String },
    Group { library_id: i64, title: String },
}

impl LibraryItem {
    pub fn as_media_item(&self) -> Option<&MediaLibraryMediaItem> {
        match self {
            Self::MediaItem(item) => Some(item),
            _ => None,
        }
    }

    pub fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem(item) => item.library_id,
            Self::Album { library_id, .. }
            | Self::Artist { library_id, .. }
            | Self::Genre { library_id, .. }
            | Self::Group { library_id, .. } => *library_id,
        }
    }
}

/// Pairing of a library item and its parent container (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub item: LibraryItem,
    pub parent_type: LibraryParentType,
}

impl LibraryRepresentedItem {
    pub fn new(item: LibraryItem, parent_type: LibraryParentType) -> Self {
        Self { item, parent_type }
    }
}

/// Lookup cache mirroring `VLCLibraryNameCache`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryNameCache {
    album_artists: HashMap<i64, String>,
    album_titles: HashMap<i64, String>,
    genre_names: HashMap<i64, String>,
}

impl LibraryNameCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_album_metadata(
        &mut self,
        album_id: i64,
        artist: impl Into<String>,
        title: impl Into<String>,
    ) {
        self.album_artists.insert(album_id, artist.into());
        self.album_titles.insert(album_id, title.into());
    }

    pub fn set_genre_name(&mut self, genre_id: i64, name: impl Into<String>) {
        self.genre_names.insert(genre_id, name.into());
    }

    pub fn album_artist_for_id(&self, album_id: i64) -> Option<&str> {
        self.album_artists.get(&album_id).map(String::as_str)
    }

    pub fn album_title_for_id(&self, album_id: i64) -> Option<&str> {
        self.album_titles.get(&album_id).map(String::as_str)
    }

    pub fn genre_name_for_id(&self, genre_id: i64) -> Option<&str> {
        self.genre_names.get(&genre_id).map(String::as_str)
    }
}

/// Configured cell view produced by `VlcLibraryAudioTableViewDelegate::view_for_table_column`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryTableCellView {
    /// `VLCLibrarySongsTableViewSongPlayingTableCellView` with its bound media item.
    SongPlaying {
        identifier: String,
        represented_media_item: MediaLibraryMediaItem,
    },
    /// Standard `NSTableCellView` with `textField.stringValue`.
    TextField {
        identifier: String,
        text: String,
    },
    /// Generic `VLCLibraryTableCellView` produced by superclass `VLCLibraryTableViewDelegate`.
    LibraryItem {
        identifier: String,
        shows_mark_unplayed_button: bool,
        represented_item: Option<LibraryRepresentedItem>,
    },
}

/// Minimal `NSTableView` descriptor passed to delegate callbacks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableViewDescriptor {
    pub identifier: String,
    pub selected_row_indices: BTreeSet<usize>,
}

impl TableViewDescriptor {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            selected_row_indices: BTreeSet::new(),
        }
    }
}

/// Protocol mirroring `VLCLibraryTableViewDataSource`.
pub trait LibraryTableViewDataSource {
    fn current_parent_type(&self) -> LibraryParentType;

    fn library_item_at_row(&self, row: isize, table_view: &TableViewDescriptor)
    -> Option<LibraryItem>;

    fn represented_item_at_row(
        &self,
        _row: isize,
        _table_view: &TableViewDescriptor,
    ) -> Option<LibraryRepresentedItem> {
        None
    }

    /// Returns `Some(self)` when the concrete data source is a `VLCLibraryAudioDataSource`.
    fn as_audio_data_source_mut(&mut self) -> Option<&mut dyn LibraryAudioDataSource> {
        None
    }
}

/// Audio-specific selection handling (`VLCLibraryAudioDataSource`).
pub trait LibraryAudioDataSource {
    fn table_view_select_row_indices(
        &mut self,
        table_view: &TableViewDescriptor,
        indices: &BTreeSet<usize>,
    );
}

/// Notification payload mirroring `NSNotification *` with `notification.object == tableView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableViewSelectionNotification<'a> {
    pub table_view: &'a TableViewDescriptor,
}

/// Pure-Rust port of `VLCLibraryAudioTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAudioTableViewDelegate {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
}

impl Default for VlcLibraryAudioTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryAudioTableViewDelegate {
    /// Mirrors `-[VLCLibraryAudioTableViewDelegate init]`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Computes the UTC calendar year for a Unix timestamp in seconds, matching
    /// `[NSDate dateWithTimeIntervalSince1970:]` calendar year extraction without
    /// external date dependencies.
    ///
    /// Uses Howard Hinnant's civil-from-days algorithm over `days = sec.div_euclid(86_400)`.
    pub fn year_from_unix_timestamp(timestamp_secs: i64) -> i64 {
        let days = timestamp_secs.div_euclid(86_400);
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097; // [0, 146096]
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
        let mp = (5 * doy + 2) / 153; // [0, 11]
        let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
        if m <= 2 { y + 1 } else { y }
    }

    /// Mirrors `-[VLCLibraryAudioTableViewDelegate tableView:viewForTableColumn:row:]`.
    ///
    /// Returns `Ok(None)` when:
    /// - `data_source` is `None` (does not conform to `VLCLibraryTableViewDataSource`),
    /// - `table_view` is the songs table view and the row item is missing or not a
    ///   `MediaLibraryMediaItem`.
    pub fn view_for_table_column(
        &self,
        table_view: &TableViewDescriptor,
        data_source: Option<&dyn LibraryTableViewDataSource>,
        column_identifier: &str,
        row: isize,
        name_cache: &LibraryNameCache,
    ) -> VlcResult<Option<LibraryTableCellView>> {
        let Some(vlc_data_source) = data_source else {
            return Ok(None);
        };

        let library_item = vlc_data_source.library_item_at_row(row, table_view);

        // The table view for songs in the list view mode of the audio library is
        // different from the other audio groupings and uses a vanilla NSTableView.
        if table_view.identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER {
            let Some(LibraryItem::MediaItem(media_item)) = library_item else {
                return Ok(None);
            };

            let album_artist = name_cache
                .album_artist_for_id(media_item.album_id)
                .unwrap_or("");
            let album_title = name_cache
                .album_title_for_id(media_item.album_id)
                .unwrap_or("");
            let genre_name = name_cache
                .genre_name_for_id(media_item.genre_id)
                .unwrap_or("");

            let Some(column) = SongsTableColumn::from_identifier(column_identifier) else {
                return Err(VlcError::InvalidArg(format!(
                    "unknown songs table column identifier: {column_identifier}"
                )));
            };

            if column == SongsTableColumn::SongPlaying {
                return Ok(Some(LibraryTableCellView::SongPlaying {
                    identifier: column.cell_identifier().to_string(),
                    represented_media_item: media_item,
                }));
            }

            let cell_text = match column {
                SongsTableColumn::SongPlaying => unreachable!(),
                SongsTableColumn::Title => media_item.title.clone(),
                SongsTableColumn::Duration => media_item.duration_string.clone(),
                SongsTableColumn::Artist => album_artist.to_string(),
                SongsTableColumn::Album => album_title.to_string(),
                SongsTableColumn::Genre => genre_name.to_string(),
                SongsTableColumn::PlayCount => media_item.play_count.to_string(),
                SongsTableColumn::Year => {
                    if media_item.year == 0 {
                        String::new()
                    } else {
                        Self::year_from_unix_timestamp(media_item.year).to_string()
                    }
                }
            };

            return Ok(Some(LibraryTableCellView::TextField {
                identifier: column.cell_identifier().to_string(),
                text: cell_text,
            }));
        }

        // Mirrors `[super tableView:tableView viewForTableColumn:tableColumn row:row]`.
        let represented_item = library_item.map(|item| {
            vlc_data_source
                .represented_item_at_row(row, table_view)
                .unwrap_or_else(|| {
                    LibraryRepresentedItem::new(item, vlc_data_source.current_parent_type())
                })
        });

        Ok(Some(LibraryTableCellView::LibraryItem {
            identifier: self.cell_view_identifier.clone(),
            shows_mark_unplayed_button: self.shows_mark_unplayed_actions,
            represented_item,
        }))
    }

    /// Mirrors `-[VLCLibraryAudioTableViewDelegate tableViewSelectionDidChange:]`.
    pub fn table_view_selection_did_change(
        &self,
        notification: Option<&TableViewSelectionNotification<'_>>,
        data_source: Option<&mut dyn LibraryTableViewDataSource>,
    ) -> VlcResult<()> {
        let notif = notification.ok_or_else(|| {
            VlcError::InvalidArg("tableViewSelectionDidChange notification must not be null".into())
        })?;

        let Some(vlc_data_source) = data_source else {
            return Ok(());
        };

        if let Some(audio_data_source) = vlc_data_source.as_audio_data_source_mut() {
            audio_data_source.table_view_select_row_indices(
                notif.table_view,
                &notif.table_view.selected_row_indices,
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioDataSource {
        parent_type: LibraryParentType,
        items: Vec<LibraryItem>,
        last_selected: Option<(String, BTreeSet<usize>)>,
    }

    impl LibraryTableViewDataSource for MockAudioDataSource {
        fn current_parent_type(&self) -> LibraryParentType {
            self.parent_type
        }

        fn library_item_at_row(
            &self,
            row: isize,
            _table_view: &TableViewDescriptor,
        ) -> Option<LibraryItem> {
            if row < 0 {
                return None;
            }
            self.items.get(row as usize).cloned()
        }

        fn as_audio_data_source_mut(&mut self) -> Option<&mut dyn LibraryAudioDataSource> {
            Some(self)
        }
    }

    impl LibraryAudioDataSource for MockAudioDataSource {
        fn table_view_select_row_indices(
            &mut self,
            table_view: &TableViewDescriptor,
            indices: &BTreeSet<usize>,
        ) {
            self.last_selected = Some((table_view.identifier.clone(), indices.clone()));
        }
    }

    struct NonAudioDataSource {
        items: Vec<LibraryItem>,
    }

    impl LibraryTableViewDataSource for NonAudioDataSource {
        fn current_parent_type(&self) -> LibraryParentType {
            LibraryParentType::AudioRoot
        }

        fn library_item_at_row(
            &self,
            row: isize,
            _table_view: &TableViewDescriptor,
        ) -> Option<LibraryItem> {
            if row < 0 {
                return None;
            }
            self.items.get(row as usize).cloned()
        }
    }

    #[test]
    fn init_sets_audio_library_cell_identifier() {
        let delegate = VlcLibraryAudioTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier, VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);
        assert!(!delegate.shows_mark_unplayed_actions);
    }

    #[test]
    fn songs_table_view_renders_all_columns_and_year_conversion() {
        let delegate = VlcLibraryAudioTableViewDelegate::new();
        let table = TableViewDescriptor::new(VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER);

        // 1999-06-15 12:00:00 UTC -> 929448000
        let media = MediaLibraryMediaItem {
            library_id: 42,
            album_id: 7,
            genre_id: 3,
            title: "Track One".to_string(),
            duration_string: "03:45".to_string(),
            duration_ticks: vlc_tick_from_sec(225),
            play_count: 14,
            year: 929_448_000,
        };
        let ds = MockAudioDataSource {
            parent_type: LibraryParentType::AudioRoot,
            items: vec![LibraryItem::MediaItem(media.clone())],
            last_selected: None,
        };
        let mut cache = LibraryNameCache::new();
        cache.set_album_metadata(7, "The Artists", "Greatest Album");
        cache.set_genre_name(3, "Electronic");

        let cases = [
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_CELL_IDENTIFIER,
                "Track One",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_CELL_IDENTIFIER,
                "03:45",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_CELL_IDENTIFIER,
                "The Artists",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_CELL_IDENTIFIER,
                "Greatest Album",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_CELL_IDENTIFIER,
                "Electronic",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_CELL_IDENTIFIER,
                "14",
            ),
            (
                VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER,
                VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_CELL_IDENTIFIER,
                "1999",
            ),
        ];

        for (col_id, expected_cell_id, expected_text) in cases {
            let cell = delegate
                .view_for_table_column(&table, Some(&ds), col_id, 0, &cache)
                .expect("valid column")
                .expect("cell produced");
            assert_eq!(
                cell,
                LibraryTableCellView::TextField {
                    identifier: expected_cell_id.to_string(),
                    text: expected_text.to_string(),
                }
            );
        }

        let playing_cell = delegate
            .view_for_table_column(
                &table,
                Some(&ds),
                VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER,
                0,
                &cache,
            )
            .expect("valid song playing column")
            .expect("cell produced");
        assert_eq!(
            playing_cell,
            LibraryTableCellView::SongPlaying {
                identifier: VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER.to_string(),
                represented_media_item: media,
            }
        );
    }

    #[test]
    fn songs_table_view_handles_zero_year_and_non_media_items() {
        let delegate = VlcLibraryAudioTableViewDelegate::new();
        let table = TableViewDescriptor::new(VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER);
        let cache = LibraryNameCache::new();

        let ds = MockAudioDataSource {
            parent_type: LibraryParentType::Album,
            items: vec![
                LibraryItem::MediaItem(MediaLibraryMediaItem {
                    year: 0,
                    ..Default::default()
                }),
                LibraryItem::Album {
                    library_id: 99,
                    title: "Not a media item".to_string(),
                },
            ],
            last_selected: None,
        };

        let year_cell = delegate
            .view_for_table_column(
                &table,
                Some(&ds),
                VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER,
                0,
                &cache,
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            year_cell,
            LibraryTableCellView::TextField {
                identifier: VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_CELL_IDENTIFIER.to_string(),
                text: String::new(),
            }
        );

        let non_media = delegate
            .view_for_table_column(
                &table,
                Some(&ds),
                VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
                1,
                &cache,
            )
            .unwrap();
        assert!(non_media.is_none());
    }

    #[test]
    fn non_songs_table_delegates_to_super_and_selection_forwards_to_audio_ds() {
        let mut delegate = VlcLibraryAudioTableViewDelegate::new();
        delegate.shows_mark_unplayed_actions = true;

        let mut album_table = TableViewDescriptor::new("VLCLibraryAlbumsTableViewIdentifier");
        album_table.selected_row_indices.insert(1);
        album_table.selected_row_indices.insert(3);

        let album_item = LibraryItem::Album {
            library_id: 10,
            title: "Kind of Blue".to_string(),
        };
        let mut ds = MockAudioDataSource {
            parent_type: LibraryParentType::AudioRoot,
            items: vec![album_item.clone()],
            last_selected: None,
        };

        let cell = delegate
            .view_for_table_column(
                &album_table,
                Some(&ds),
                "AnyColumn",
                0,
                &LibraryNameCache::new(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            cell,
            LibraryTableCellView::LibraryItem {
                identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
                shows_mark_unplayed_button: true,
                represented_item: Some(LibraryRepresentedItem::new(
                    album_item.clone(),
                    LibraryParentType::AudioRoot
                )),
            }
        );

        let notif = TableViewSelectionNotification {
            table_view: &album_table,
        };
        delegate
            .table_view_selection_did_change(Some(&notif), Some(&mut ds))
            .unwrap();
        assert_eq!(
            ds.last_selected,
            Some((
                "VLCLibraryAlbumsTableViewIdentifier".to_string(),
                BTreeSet::from([1, 3])
            ))
        );

        let mut non_audio = NonAudioDataSource {
            items: vec![album_item],
        };
        delegate
            .table_view_selection_did_change(Some(&notif), Some(&mut non_audio))
            .unwrap();
    }
}
