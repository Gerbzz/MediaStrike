//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.h`
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Declares `VLCLibraryAlbumTracksTableViewDelegate`, a specialized subclass of
//! `VLCLibraryTableViewDelegate` that vends `VLCLibrarySongTableCellView` rows
//! keyed by `VLCAudioLibrarySongCellIdentifier` for album track lists in the
//! macOS audio library interface.

use crate::prelude::*;
use std::fmt;
use std::ops::{Deref, DerefMut};

/// Reuse identifier declared for `VLCLibrarySongTableCellView`
/// (`VLCAudioLibrarySongCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Default cell view reuse identifier inherited from `VLCLibraryTableViewDelegate`.
pub const DEFAULT_LIBRARY_TABLE_CELL_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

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

/// Media category hint used to select "mark as unplayed" action wording.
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

/// Semantic kind of a table row action produced by the delegate.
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

/// Represented album-track item payload passed to cell views conforming to
/// `VLCLibraryTableCellViewProtocol`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCLibraryRepresentedItem {
    pub library_id: i64,
    pub title: String,
    pub track_number: u32,
    pub duration: VlcTick,
    pub media_type: VLCMediaLibraryMediaType,
    pub favorited: bool,
    pub last_played_tick: VlcTick,
    pub meta: VlcMeta,
}

impl VLCLibraryRepresentedItem {
    /// Creates a new represented item initialized for an audio track or generic item.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            track_number: 0,
            duration: VLC_TICK_INVALID,
            media_type: VLCMediaLibraryMediaType::Unknown,
            favorited: false,
            last_played_tick: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Creates an audio track item with track number and duration.
    pub fn new_audio_track(
        library_id: i64,
        track_number: u32,
        title: impl Into<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            track_number,
            duration,
            media_type: VLCMediaLibraryMediaType::Audio,
            favorited: false,
            last_played_tick: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` when the item has a recorded playback timestamp.
    pub fn has_been_played(&self) -> bool {
        self.last_played_tick > VLC_TICK_INVALID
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

    /// Configures whether the "mark unplayed" button is shown on this cell view.
    fn set_shows_mark_unplayed_button(&mut self, shows: bool);
}

/// Concrete song cell view mirroring `VLCLibrarySongTableCellView`
/// (`NSTableCellView<VLCLibraryTableCellViewProtocol>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibrarySongTableCellView {
    pub identifier: String,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
    pub song_name: String,
    pub duration_text: String,
    pub track_number_text: String,
    pub play_instantly_enabled: bool,
}

impl Default for VLCLibrarySongTableCellView {
    fn default() -> Self {
        Self::new(VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER)
    }
}

impl VLCLibrarySongTableCellView {
    /// Creates an empty song cell view with the given reuse identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            shows_mark_unplayed_button: false,
            represented_item: None,
            song_name: String::new(),
            duration_text: String::new(),
            track_number_text: String::new(),
            play_instantly_enabled: true,
        }
    }

    fn format_duration(duration: VlcTick) -> String {
        if duration <= VLC_TICK_INVALID {
            return String::new();
        }
        let total_secs = sec_from_vlc_tick(duration).max(0);
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{mins}:{secs:02}")
    }
}

impl VLCLibraryTableCellViewProtocol for VLCLibrarySongTableCellView {
    fn set_represented_item(&mut self, represented_item: VLCLibraryRepresentedItem) {
        self.song_name = represented_item.title.clone();
        self.duration_text = Self::format_duration(represented_item.duration);
        self.track_number_text = if represented_item.track_number > 0 {
            represented_item.track_number.to_string()
        } else {
            String::new()
        };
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
/// `VLCLibraryTableViewDelegate` and its subclasses.
pub trait NSTableViewDelegate {
    type CellView: VLCLibraryTableCellViewProtocol;

    /// Builds or reuses and configures a cell view for `row` with `represented_item`.
    fn view_for_table_column_row(
        &self,
        reused_view: Option<Self::CellView>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> Self::CellView;

    /// Returns swipe row actions for `item` on `edge`.
    fn row_actions_for_item(
        &self,
        item: Option<&VLCLibraryRepresentedItem>,
        edge: NSTableRowActionEdge,
    ) -> Vec<NSTableViewRowAction>;
}

/// Base delegate state mirroring `@interface VLCLibraryTableViewDelegate : NSObject <NSTableViewDelegate>`.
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
    /// Creates a base `VLCLibraryTableViewDelegate` with default cell identifier.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: DEFAULT_LIBRARY_TABLE_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Configures a cell view according to the delegate's properties.
    pub fn configure_cell_view<V: VLCLibraryTableCellViewProtocol + ?Sized>(&self, cell_view: &mut V) {
        cell_view.set_shows_mark_unplayed_button(self.shows_mark_unplayed_actions);
    }

    /// Computes leading/trailing row actions for a represented library item.
    pub fn compute_row_actions(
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

                if !self.shows_mark_unplayed_actions || !library_item.has_been_played() {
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

/// Pure-Rust port of `@interface VLCLibraryAlbumTracksTableViewDelegate : VLCLibraryTableViewDelegate`.
///
/// Specializes [`VLCLibraryTableViewDelegate`] to instantiate
/// [`VLCLibrarySongTableCellView`] cells using
/// [`VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryAlbumTracksTableViewDelegate {
    base: VLCLibraryTableViewDelegate,
}

impl Default for VLCLibraryAlbumTracksTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VLCLibraryAlbumTracksTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryAlbumTracksTableViewDelegate(identifier={:?}, shows_mark_unplayed_actions={})",
            self.base.cell_view_identifier, self.base.shows_mark_unplayed_actions
        )
    }
}

impl Deref for VLCLibraryAlbumTracksTableViewDelegate {
    type Target = VLCLibraryTableViewDelegate;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VLCLibraryAlbumTracksTableViewDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl AsRef<VLCLibraryTableViewDelegate> for VLCLibraryAlbumTracksTableViewDelegate {
    fn as_ref(&self) -> &VLCLibraryTableViewDelegate {
        &self.base
    }
}

impl From<VLCLibraryAlbumTracksTableViewDelegate> for VLCLibraryTableViewDelegate {
    fn from(delegate: VLCLibraryAlbumTracksTableViewDelegate) -> Self {
        delegate.base
    }
}

impl VLCLibraryAlbumTracksTableViewDelegate {
    /// Initializes a new `VLCLibraryAlbumTracksTableViewDelegate` with
    /// `cell_view_identifier` set to `VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER`.
    pub fn new() -> Self {
        Self {
            base: VLCLibraryTableViewDelegate {
                cell_view_identifier: VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER.to_string(),
                shows_mark_unplayed_actions: false,
            },
        }
    }

    /// Returns a reference to the inherited [`VLCLibraryTableViewDelegate`] state.
    pub fn base(&self) -> &VLCLibraryTableViewDelegate {
        &self.base
    }

    /// Returns a mutable reference to the inherited [`VLCLibraryTableViewDelegate`] state.
    pub fn base_mut(&mut self) -> &mut VLCLibraryTableViewDelegate {
        &mut self.base
    }

    /// Returns the configured cell view reuse identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.base.cell_view_identifier
    }

    /// Updates the cell view reuse identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.base.cell_view_identifier = identifier.into();
    }

    /// Returns whether mark-unplayed row actions and buttons are enabled.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions
    }

    /// Sets whether mark-unplayed row actions and buttons are enabled.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.base.shows_mark_unplayed_actions = shows;
    }

    /// Overrides `-[VLCLibraryTableViewDelegate makeCellView]` to construct a
    /// [`VLCLibrarySongTableCellView`] with the configured identifier.
    pub fn make_cell_view(&self) -> VLCLibrarySongTableCellView {
        VLCLibrarySongTableCellView::new(self.base.cell_view_identifier.clone())
    }

    /// Delegates to `-[VLCLibraryTableViewDelegate configureCellView:]`.
    pub fn configure_cell_view<V: VLCLibraryTableCellViewProtocol + ?Sized>(&self, cell_view: &mut V) {
        self.base.configure_cell_view(cell_view);
    }

    /// Validates that `cell_view_identifier` is non-empty.
    pub fn validate(&self) -> VlcResult<()> {
        if self.base.cell_view_identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_view_identifier must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

impl NSTableViewDelegate for VLCLibraryAlbumTracksTableViewDelegate {
    type CellView = VLCLibrarySongTableCellView;

    fn view_for_table_column_row(
        &self,
        reused_view: Option<Self::CellView>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> Self::CellView {
        let mut cell_view = match reused_view {
            Some(existing) => existing,
            None => {
                let mut created = self.make_cell_view();
                created.set_identifier(self.base.cell_view_identifier.clone());
                created
            }
        };

        self.configure_cell_view(&mut cell_view);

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
        self.base.compute_row_actions(item, edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_album_tracks_delegate_uses_song_cell_identifier() {
        let delegate = VLCLibraryAlbumTracksTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(delegate.validate().is_ok());

        let cell = delegate.make_cell_view();
        assert_eq!(cell.identifier(), VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER);
        assert!(!cell.shows_mark_unplayed_button);
        assert!(cell.play_instantly_enabled);
        assert!(cell.represented_item().is_none());
    }

    #[test]
    fn view_for_row_populates_song_cell_view_and_reuses_existing_view() {
        let mut delegate = VLCLibraryAlbumTracksTableViewDelegate::new();
        delegate.set_shows_mark_unplayed_actions(true);

        let track = VLCLibraryRepresentedItem::new_audio_track(
            101,
            3,
            "Opening Movement",
            vlc_tick_from_sec(245),
        );
        let cell = delegate.view_for_table_column_row(None, Some(track.clone()));
        assert_eq!(cell.identifier(), VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER);
        assert!(cell.shows_mark_unplayed_button);
        assert_eq!(cell.song_name, "Opening Movement");
        assert_eq!(cell.track_number_text, "3");
        assert_eq!(cell.duration_text, "4:05");
        assert_eq!(cell.represented_item(), Some(&track));

        delegate.set_shows_mark_unplayed_actions(false);
        let reused = delegate.view_for_table_column_row(Some(cell), None);
        assert!(!reused.shows_mark_unplayed_button);
        assert_eq!(reused.song_name, "Opening Movement");
    }

    #[test]
    fn row_actions_and_superclass_deref_match_expected_contract() {
        let mut delegate = VLCLibraryAlbumTracksTableViewDelegate::new();
        delegate.shows_mark_unplayed_actions = true;

        assert!(delegate
            .row_actions_for_item(None, NSTableRowActionEdge::Leading)
            .is_empty());

        let mut track =
            VLCLibraryRepresentedItem::new_audio_track(55, 1, "Track One", vlc_tick_from_sec(120));
        track.favorited = false;
        track.last_played_tick = vlc_tick_from_ms(1500);

        let leading = delegate.row_actions_for_item(Some(&track), NSTableRowActionEdge::Leading);
        assert_eq!(leading.len(), 1);
        assert_eq!(leading[0].kind, VLCLibraryRowActionKind::AppendToPlayQueue);

        let trailing = delegate.row_actions_for_item(Some(&track), NSTableRowActionEdge::Trailing);
        assert_eq!(trailing.len(), 2);
        assert_eq!(trailing[0].kind, VLCLibraryRowActionKind::AddToFavorites);
        assert_eq!(trailing[1].kind, VLCLibraryRowActionKind::MarkAsUnheard);

        let base_ref: &VLCLibraryTableViewDelegate = delegate.as_ref();
        assert_eq!(
            base_ref.cell_view_identifier,
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER
        );
    }

    #[test]
    fn validate_rejects_empty_identifier() {
        let mut delegate = VLCLibraryAlbumTracksTableViewDelegate::new();
        delegate.set_cell_view_identifier("   ");
        assert!(matches!(delegate.validate(), Err(VlcError::InvalidArg(_))));
    }
}
