//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioTableViewDelegate.h`
//!
//! Upstream copyright & provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Declares `VLCLibraryAudioTableViewDelegate`, the audio-library subclass of
//! `VLCLibraryTableViewDelegate` (`library/VLCLibraryTableViewDelegate.h`).
//! It inherits cell creation/configuration and `NSTableViewDelegate` behavior
//! while specializing the default cell reuse identifier (`VLCAudioLibraryCellIdentifier`),
//! songs list-view column resolution, and table selection forwarding.

use std::collections::BTreeSet;
use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/audio-library/VLCLibraryAudioTableViewDelegate.h";

/// Parent Objective-C header imported by `VLCLibraryAudioTableViewDelegate.h`.
pub const PARENT_HEADER_PATH: &str = "library/VLCLibraryTableViewDelegate.h";

/// Objective-C class name declared by `@interface VLCLibraryAudioTableViewDelegate`.
pub const CLASS_NAME: &str = "VLCLibraryAudioTableViewDelegate";

/// Objective-C superclass name (`VLCLibraryTableViewDelegate`).
pub const SUPERCLASS_NAME: &str = "VLCLibraryTableViewDelegate";

/// Default cell reuse identifier assigned in `-[VLCLibraryAudioTableViewDelegate init]`.
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Table view identifier for the vanilla songs list table in `VLCLibraryWindow.xib`.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER: &str = "VLCLibrarySongsTableViewIdentifier";

/// Song-playing indicator cell view identifier.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingTableCellViewIdentifier";

/// Leading/trailing swipe edge for `NSTableViewDelegate` row actions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NSTableRowActionEdge {
    Leading,
    Trailing,
}

/// Visual presentation style for a table row action.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NSTableViewRowActionStyle {
    #[default]
    Regular,
    Destructive,
}

/// Media category hint used for "mark as unplayed" action labels.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryMediaType {
    #[default]
    Unknown,
    Audio,
    Video,
}

impl From<EsCategory> for VLCMediaLibraryMediaType {
    fn from(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Audio => Self::Audio,
            EsCategory::Video => Self::Video,
            _ => Self::Unknown,
        }
    }
}

/// Semantic kind of a table row action produced by the table view delegate.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibraryRowActionKind {
    AppendToPlayQueue,
    AddToFavorites,
    RemoveFromFavorites,
    MarkAsUnheard,
    MarkAsUnseen,
    MarkAsUnplayed,
}

/// Pure-Rust model of `NSTableViewRowAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSTableViewRowAction {
    pub style: NSTableViewRowActionStyle,
    pub title: String,
    pub kind: VLCLibraryRowActionKind,
}

impl NSTableViewRowAction {
    /// Creates a new row action descriptor.
    pub fn new(
        style: NSTableViewRowActionStyle,
        title: impl Into<String>,
        kind: VLCLibraryRowActionKind,
    ) -> Self {
        Self {
            style,
            title: title.into(),
            kind,
        }
    }
}

/// Songs table view column identifiers handled by `VLCLibraryAudioTableViewDelegate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibrarySongsTableColumn {
    SongPlaying,
    Title,
    Duration,
    Artist,
    Album,
    Genre,
    PlayCount,
    Year,
}

impl VLCLibrarySongsTableColumn {
    /// Returns the column identifier constant name used in Cocoa's `NSTableColumn`.
    pub const fn column_identifier(self) -> &'static str {
        match self {
            Self::SongPlaying => "VLCLibrarySongsTableViewSongPlayingColumnIdentifier",
            Self::Title => "VLCLibrarySongsTableViewTitleColumnIdentifier",
            Self::Duration => "VLCLibrarySongsTableViewDurationColumnIdentifier",
            Self::Artist => "VLCLibrarySongsTableViewArtistColumnIdentifier",
            Self::Album => "VLCLibrarySongsTableViewAlbumColumnIdentifier",
            Self::Genre => "VLCLibrarySongsTableViewGenreColumnIdentifier",
            Self::PlayCount => "VLCLibrarySongsTableViewPlayCountColumnIdentifier",
            Self::Year => "VLCLibrarySongsTableViewYearColumnIdentifier",
        }
    }

    /// Returns the concrete `NSTableCellView` nib identifier for this column.
    pub const fn cell_view_identifier(self) -> &'static str {
        match self {
            Self::SongPlaying => VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_CELL_IDENTIFIER,
            Self::Title => "VLCLibrarySongsTableViewTitleTableCellViewIdentifier",
            Self::Duration => "VLCLibrarySongsTableViewDurationTableCellViewIdentifier",
            Self::Artist => "VLCLibrarySongsTableViewArtistTableCellViewIdentifier",
            Self::Album => "VLCLibrarySongsTableViewAlbumTableCellViewIdentifier",
            Self::Genre => "VLCLibrarySongsTableViewGenreTableCellViewIdentifier",
            Self::PlayCount => "VLCLibrarySongsTableViewPlayCountTableCellViewIdentifier",
            Self::Year => "VLCLibrarySongsTableViewYearTableCellViewIdentifier",
        }
    }

    /// Parses a Cocoa column identifier into a [`VLCLibrarySongsTableColumn`].
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            "VLCLibrarySongsTableViewSongPlayingColumnIdentifier" => Some(Self::SongPlaying),
            "VLCLibrarySongsTableViewTitleColumnIdentifier" => Some(Self::Title),
            "VLCLibrarySongsTableViewDurationColumnIdentifier" => Some(Self::Duration),
            "VLCLibrarySongsTableViewArtistColumnIdentifier" => Some(Self::Artist),
            "VLCLibrarySongsTableViewAlbumColumnIdentifier" => Some(Self::Album),
            "VLCLibrarySongsTableViewGenreColumnIdentifier" => Some(Self::Genre),
            "VLCLibrarySongsTableViewPlayCountColumnIdentifier" => Some(Self::PlayCount),
            "VLCLibrarySongsTableViewYearColumnIdentifier" => Some(Self::Year),
            _ => None,
        }
    }
}

/// Represented item payload passed to cell views conforming to `VLCLibraryTableCellViewProtocol`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCLibraryRepresentedItem {
    pub library_id: i64,
    pub title: String,
    pub media_type: VLCMediaLibraryMediaType,
    pub favorited: bool,
    pub last_played_tick: VlcTick,
    pub duration: VlcTick,
    pub artist_name: String,
    pub album_title: String,
    pub genre_name: String,
    pub play_count: u32,
    pub year: u32,
    pub meta: VlcMeta,
}

impl VLCLibraryRepresentedItem {
    /// Creates a new represented item defaulting to audio media type for audio library views.
    pub fn new_audio(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            media_type: VLCMediaLibraryMediaType::Audio,
            favorited: false,
            last_played_tick: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
            artist_name: String::new(),
            album_title: String::new(),
            genre_name: String::new(),
            play_count: 0,
            year: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` when the item has a recorded playback timestamp.
    pub fn has_been_played(&self) -> bool {
        self.last_played_tick > VLC_TICK_INVALID
    }

    /// Formats `duration` in `MM:SS` or `HH:MM:SS` form mirroring `durationString`.
    pub fn duration_string(&self) -> String {
        if self.duration <= VLC_TICK_INVALID {
            return String::from("0:00");
        }
        let total_secs = sec_from_vlc_tick(self.duration).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes}:{seconds:02}")
        }
    }
}

/// Pure-Rust trait mirroring `@protocol VLCLibraryTableCellViewProtocol <NSObject>`.
pub trait VLCLibraryTableCellViewProtocol {
    /// Sets the represented library item on this cell view.
    fn set_represented_item(&mut self, represented_item: VLCLibraryRepresentedItem);

    /// Returns the currently assigned represented item, if any.
    fn represented_item(&self) -> Option<&VLCLibraryRepresentedItem>;

    /// Returns the cell view reuse identifier.
    fn identifier(&self) -> &str;

    /// Assigns the cell view reuse identifier.
    fn set_identifier(&mut self, identifier: impl Into<String>);

    /// Configures whether the "mark unplayed" action button is visible on this cell view.
    fn set_shows_mark_unplayed_button(&mut self, shows: bool);
}

/// Concrete table cell view returned by `make_cell_view` and column cell resolution.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCLibraryTableCellView {
    pub identifier: String,
    pub text_value: String,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
}

impl VLCLibraryTableCellView {
    /// Creates a new cell view with the supplied reuse identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            text_value: String::new(),
            shows_mark_unplayed_button: false,
            represented_item: None,
        }
    }
}

impl VLCLibraryTableCellViewProtocol for VLCLibraryTableCellView {
    fn set_represented_item(&mut self, represented_item: VLCLibraryRepresentedItem) {
        self.text_value = represented_item.title.clone();
        self.represented_item = Some(represented_item);
    }

    fn represented_item(&self) -> Option<&VLCLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: impl Into<String>) {
        self.identifier = identifier.into();
    }

    fn set_shows_mark_unplayed_button(&mut self, shows: bool) {
        self.shows_mark_unplayed_button = shows;
    }
}

/// Pure-Rust trait mirroring Cocoa's `<NSTableViewDelegate>` surface used by
/// `VLCLibraryTableViewDelegate` and `VLCLibraryAudioTableViewDelegate`.
pub trait NSTableViewDelegate {
    type CellView: VLCLibraryTableCellViewProtocol;

    /// Builds or configures a cell view for a table row.
    fn view_for_table_column_row(
        &self,
        reused_view: Option<Self::CellView>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> Self::CellView;

    /// Returns swipe row actions for `item` on the requested `edge`.
    fn row_actions_for_item(
        &self,
        item: Option<&VLCLibraryRepresentedItem>,
        edge: NSTableRowActionEdge,
    ) -> Vec<NSTableViewRowAction>;
}

/// Pure-Rust model of the superclass `@interface VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryTableViewDelegate {
    /// `@property (readwrite, assign) NSString *cellViewIdentifier;`
    pub cell_view_identifier: String,
    /// `@property (readwrite) BOOL showsMarkUnplayedActions;`
    pub shows_mark_unplayed_actions: bool,
}

impl Default for VLCLibraryTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryTableViewDelegate {
    /// Initializes a base `VLCLibraryTableViewDelegate`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: String::from("VLCLibraryTableViewCellIdentifier"),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Mirrors `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView`.
    pub fn make_cell_view(&self) -> VLCLibraryTableCellView {
        VLCLibraryTableCellView::new(self.cell_view_identifier.clone())
    }

    /// Mirrors `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView`.
    pub fn configure_cell_view<V: VLCLibraryTableCellViewProtocol + ?Sized>(&self, cell_view: &mut V) {
        cell_view.set_shows_mark_unplayed_button(self.shows_mark_unplayed_actions);
    }
}

/// Pure-Rust struct mirroring
/// `@interface VLCLibraryAudioTableViewDelegate : VLCLibraryTableViewDelegate`.
///
/// Inherits all properties and methods of [`VLCLibraryTableViewDelegate`] via
/// [`Deref`]/[`DerefMut`] while defaulting `cell_view_identifier` to
/// [`VLC_AUDIO_LIBRARY_CELL_IDENTIFIER`] and tracking the most recent audio
/// table row selection indices.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryAudioTableViewDelegate {
    base: VLCLibraryTableViewDelegate,
    selected_row_indices: BTreeSet<usize>,
}

impl Default for VLCLibraryAudioTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for VLCLibraryAudioTableViewDelegate {
    type Target = VLCLibraryTableViewDelegate;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VLCLibraryAudioTableViewDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl fmt::Display for VLCLibraryAudioTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}(identifier={:?}, shows_mark_unplayed_actions={}, selected_rows={})",
            CLASS_NAME,
            self.base.cell_view_identifier,
            self.base.shows_mark_unplayed_actions,
            self.selected_row_indices.len()
        )
    }
}

impl VLCLibraryAudioTableViewDelegate {
    /// Mirrors `-[VLCLibraryAudioTableViewDelegate init]`, initializing
    /// `cellViewIdentifier` to `VLCAudioLibraryCellIdentifier`.
    pub fn new() -> Self {
        let mut base = VLCLibraryTableViewDelegate::new();
        base.cell_view_identifier = String::from(VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);
        Self {
            base,
            selected_row_indices: BTreeSet::new(),
        }
    }

    /// Returns an immutable reference to the inherited `VLCLibraryTableViewDelegate` state.
    pub fn as_base(&self) -> &VLCLibraryTableViewDelegate {
        &self.base
    }

    /// Returns a mutable reference to the inherited `VLCLibraryTableViewDelegate` state.
    pub fn as_base_mut(&mut self) -> &mut VLCLibraryTableViewDelegate {
        &mut self.base
    }

    /// Returns the inherited `cellViewIdentifier`.
    pub fn cell_view_identifier(&self) -> &str {
        &self.base.cell_view_identifier
    }

    /// Sets the inherited `cellViewIdentifier`.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.base.cell_view_identifier = identifier.into();
    }

    /// Returns the inherited `showsMarkUnplayedActions` flag.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions
    }

    /// Sets the inherited `showsMarkUnplayedActions` flag.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.base.shows_mark_unplayed_actions = shows;
    }

    /// Validates that the delegate configuration is well-formed.
    pub fn validate(&self) -> VlcResult<()> {
        if self.base.cell_view_identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_view_identifier must not be empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Builds a cell view for a specific table identifier and optional songs column.
    ///
    /// For `VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER`, resolves the column-specific cell view
    /// identifier and formatted text value; otherwise delegates to the superclass table cell
    /// construction path.
    pub fn view_for_table(
        &self,
        table_identifier: &str,
        column_identifier: Option<&str>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> VlcResult<VLCLibraryTableCellView> {
        if table_identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER {
            let item = represented_item.ok_or(VlcError::NoObj)?;
            let col_id = column_identifier.ok_or_else(|| {
                VlcError::InvalidArg("songs table view requires a column identifier".to_string())
            })?;
            let column = VLCLibrarySongsTableColumn::from_identifier(col_id).ok_or_else(|| {
                VlcError::NotFound(format!("unknown songs table column: {col_id}"))
            })?;

            let mut cell = VLCLibraryTableCellView::new(column.cell_view_identifier());
            cell.shows_mark_unplayed_button = self.base.shows_mark_unplayed_actions;
            cell.text_value = match column {
                VLCLibrarySongsTableColumn::SongPlaying => String::new(),
                VLCLibrarySongsTableColumn::Title => item.title.clone(),
                VLCLibrarySongsTableColumn::Duration => item.duration_string(),
                VLCLibrarySongsTableColumn::Artist => item.artist_name.clone(),
                VLCLibrarySongsTableColumn::Album => item.album_title.clone(),
                VLCLibrarySongsTableColumn::Genre => item.genre_name.clone(),
                VLCLibrarySongsTableColumn::PlayCount => item.play_count.to_string(),
                VLCLibrarySongsTableColumn::Year => {
                    if item.year == 0 {
                        String::new()
                    } else {
                        item.year.to_string()
                    }
                }
            };
            cell.represented_item = Some(item);
            return Ok(cell);
        }

        Ok(self.view_for_table_column_row(None, represented_item))
    }

    /// Mirrors `-[VLCLibraryAudioTableViewDelegate tableViewSelectionDidChange:]`,
    /// recording the selected row indices forwarded to the audio data source.
    pub fn table_view_selection_did_change<I>(&mut self, selected_indices: I)
    where
        I: IntoIterator<Item = usize>,
    {
        self.selected_row_indices = selected_indices.into_iter().collect();
    }

    /// Returns the most recently observed selected row indices.
    pub fn selected_row_indices(&self) -> &BTreeSet<usize> {
        &self.selected_row_indices
    }
}

impl NSTableViewDelegate for VLCLibraryAudioTableViewDelegate {
    type CellView = VLCLibraryTableCellView;

    fn view_for_table_column_row(
        &self,
        reused_view: Option<Self::CellView>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> Self::CellView {
        let mut cell_view = match reused_view {
            Some(existing) => existing,
            None => self.base.make_cell_view(),
        };

        self.base.configure_cell_view(&mut cell_view);

        if let Some(item) = represented_item {
            cell_view.set_represented_item(item);
        }

        cell_view
    }

    fn row_actions_for_item(
        &self,
        item: Option<&VLCLibraryRepresentedItem>,
        edge: NSTableRowActionEdge,
    ) -> Vec<NSTableViewRowAction> {
        let Some(library_item) = item else {
            return Vec::new();
        };

        match edge {
            NSTableRowActionEdge::Leading => vec![NSTableViewRowAction::new(
                NSTableViewRowActionStyle::Regular,
                "Append to Play Queue",
                VLCLibraryRowActionKind::AppendToPlayQueue,
            )],
            NSTableRowActionEdge::Trailing => {
                let (fav_title, fav_kind) = if library_item.favorited {
                    ("Remove from Favorites", VLCLibraryRowActionKind::RemoveFromFavorites)
                } else {
                    ("Add to Favorites", VLCLibraryRowActionKind::AddToFavorites)
                };

                let mut actions = vec![NSTableViewRowAction::new(
                    NSTableViewRowActionStyle::Regular,
                    fav_title,
                    fav_kind,
                )];

                if !self.base.shows_mark_unplayed_actions || !library_item.has_been_played() {
                    return actions;
                }

                let (unplayed_title, unplayed_kind) = match library_item.media_type {
                    VLCMediaLibraryMediaType::Audio => {
                        ("Mark as Unheard", VLCLibraryRowActionKind::MarkAsUnheard)
                    }
                    VLCMediaLibraryMediaType::Video => {
                        ("Mark as Unseen", VLCLibraryRowActionKind::MarkAsUnseen)
                    }
                    VLCMediaLibraryMediaType::Unknown => {
                        ("Mark as Unplayed", VLCLibraryRowActionKind::MarkAsUnplayed)
                    }
                };

                actions.push(NSTableViewRowAction::new(
                    NSTableViewRowActionStyle::Regular,
                    unplayed_title,
                    unplayed_kind,
                ));
                actions
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_delegate_uses_audio_cell_identifier_and_inherits_base_properties() {
        let mut delegate = VLCLibraryAudioTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_AUDIO_LIBRARY_CELL_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(delegate.validate().is_ok());

        delegate.set_shows_mark_unplayed_actions(true);
        let item = VLCLibraryRepresentedItem::new_audio(101, "So What");
        let cell = delegate.view_for_table_column_row(None, Some(item.clone()));

        assert_eq!(cell.identifier(), VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);
        assert!(cell.shows_mark_unplayed_button);
        assert_eq!(cell.represented_item(), Some(&item));
    }

    #[test]
    fn songs_table_view_resolves_column_cell_identifiers_and_values() {
        let delegate = VLCLibraryAudioTableViewDelegate::new();
        let mut item = VLCLibraryRepresentedItem::new_audio(7, "Blue in Green");
        item.duration = vlc_tick_from_sec(327);
        item.artist_name = String::from("Miles Davis");
        item.album_title = String::from("Kind of Blue");
        item.genre_name = String::from("Jazz");
        item.play_count = 12;
        item.year = 1959;

        let title_cell = delegate
            .view_for_table(
                VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER,
                Some(VLCLibrarySongsTableColumn::Title.column_identifier()),
                Some(item.clone()),
            )
            .unwrap();
        assert_eq!(
            title_cell.identifier(),
            "VLCLibrarySongsTableViewTitleTableCellViewIdentifier"
        );
        assert_eq!(title_cell.text_value, "Blue in Green");

        let duration_cell = delegate
            .view_for_table(
                VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER,
                Some(VLCLibrarySongsTableColumn::Duration.column_identifier()),
                Some(item.clone()),
            )
            .unwrap();
        assert_eq!(duration_cell.text_value, "5:27");

        let count_cell = delegate
            .view_for_table(
                VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER,
                Some(VLCLibrarySongsTableColumn::PlayCount.column_identifier()),
                Some(item),
            )
            .unwrap();
        assert_eq!(count_cell.text_value, "12");
    }

    #[test]
    fn selection_tracking_and_row_actions_work_for_audio_items() {
        let mut delegate = VLCLibraryAudioTableViewDelegate::new();
        delegate.set_shows_mark_unplayed_actions(true);
        delegate.table_view_selection_did_change([3, 1, 3, 5]);
        assert_eq!(
            delegate.selected_row_indices().iter().copied().collect::<Vec<_>>(),
            vec![1, 3, 5]
        );

        let mut item = VLCLibraryRepresentedItem::new_audio(99, "All Blues");
        item.favorited = false;
        item.last_played_tick = vlc_tick_from_ms(1500);

        let trailing = delegate.row_actions_for_item(Some(&item), NSTableRowActionEdge::Trailing);
        assert_eq!(trailing.len(), 2);
        assert_eq!(trailing[0].kind, VLCLibraryRowActionKind::AddToFavorites);
        assert_eq!(trailing[1].kind, VLCLibraryRowActionKind::MarkAsUnheard);
    }

    #[test]
    fn validate_and_unknown_column_errors_are_reported() {
        let mut delegate = VLCLibraryAudioTableViewDelegate::new();
        let item = VLCLibraryRepresentedItem::new_audio(1, "Track");

        let unknown_col = delegate.view_for_table(
            VLC_LIBRARY_SONGS_TABLE_VIEW_IDENTIFIER,
            Some("NonExistentColumn"),
            Some(item),
        );
        assert!(matches!(unknown_col, Err(VlcError::NotFound(_))));

        delegate.set_cell_view_identifier("   ");
        assert!(matches!(delegate.validate(), Err(VlcError::InvalidArg(_))));
    }
}
