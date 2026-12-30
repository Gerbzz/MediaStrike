//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.m`
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (preserving upstream VLC / LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Implements `VLCLibraryAlbumTracksTableViewDelegate`, a specialized
//! `VLCLibraryTableViewDelegate` that configures table cells with
//! `VLCAudioLibrarySongCellIdentifier` and instantiates `VLCLibrarySongTableCellView`
//! cells for album track listings.

use std::fmt;

use crate::prelude::*;

/// Default cell identifier inherited from `VLCLibraryTableViewDelegate`.
pub const VLC_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

/// Cell identifier defined by `VLCLibrarySongTableCellView` (`VLCAudioLibrarySongCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Rust counterpart of Objective-C `@protocol VLCLibraryTableCellViewProtocol`.
pub trait VlcLibraryTableCellViewProtocol {
    /// Returns the view's reuse identifier (`NSUserInterfaceItemIdentifier`).
    fn identifier(&self) -> &str;

    /// Sets the view's reuse identifier (`NSUserInterfaceItemIdentifier`).
    fn set_identifier(&mut self, identifier: impl Into<String>);

    /// Assigns the represented library item to the cell view.
    fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem);

    /// Returns the currently assigned represented item, if any.
    fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem>;
}

/// Lightweight pure-Rust representation of `VLCLibraryRepresentedItem`
/// backed by `crate::prelude::*` types for audio album track rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: i64,
    pub display_string: String,
    pub duration: VlcTick,
    pub track_number: u32,
    pub metadata: VlcMeta,
}

impl Default for VlcLibraryRepresentedItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            duration: VLC_TICK_INVALID,
            track_number: 0,
            metadata: VlcMeta::new(),
        }
    }
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented item with the given library ID, title, duration, and track number.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        duration: VlcTick,
        track_number: u32,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            duration,
            track_number,
            metadata: VlcMeta::new(),
        }
    }

    /// Formats `duration` (`VlcTick`) as `MM:SS` (or `H:MM:SS` when >= 1 hour).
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

    /// Formats `track_number` matching `VLCLibrarySongTableCellView`:
    /// `"—"` when `track_number == 0`, otherwise decimal digits.
    pub fn track_number_string(&self) -> String {
        if self.track_number == 0 {
            String::from("—")
        } else {
            self.track_number.to_string()
        }
    }

    /// Returns the track duration in milliseconds using `ms_from_vlc_tick`.
    pub fn duration_ms(&self) -> i64 {
        if self.duration <= VLC_TICK_INVALID {
            0
        } else {
            ms_from_vlc_tick(self.duration)
        }
    }
}

/// Pure-Rust representation of `VLCLibrarySongTableCellView` instantiated via
/// `[VLCLibrarySongTableCellView fromNibWithOwner:self]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySongTableCellView {
    identifier: String,
    owner_tag: Option<String>,
    represented_item: Option<VlcLibraryRepresentedItem>,
    pub song_name_text: String,
    pub duration_text: String,
    pub track_number_text: String,
    pub play_instantly_hidden: bool,
    pub track_number_hidden: bool,
}

impl Default for VlcLibrarySongTableCellView {
    fn default() -> Self {
        Self::from_nib_with_owner(None)
    }
}

impl VlcLibrarySongTableCellView {
    /// Mirrors `[VLCLibrarySongTableCellView fromNibWithOwner:owner]` followed by
    /// `awakeFromNib` / `prepareForReuse`.
    pub fn from_nib_with_owner(owner_tag: Option<&str>) -> Self {
        let mut view = Self {
            identifier: VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER.to_string(),
            owner_tag: owner_tag.map(str::to_owned),
            represented_item: None,
            song_name_text: String::new(),
            duration_text: String::new(),
            track_number_text: String::new(),
            play_instantly_hidden: true,
            track_number_hidden: false,
        };
        view.prepare_for_reuse();
        view
    }

    /// Returns the owner identifier/tag passed during nib instantiation, if any.
    pub fn owner_tag(&self) -> Option<&str> {
        self.owner_tag.as_deref()
    }

    /// Mirrors `-[VLCLibrarySongTableCellView prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self) {
        self.song_name_text.clear();
        self.duration_text.clear();
        self.track_number_text.clear();
        self.play_instantly_hidden = true;
        self.track_number_hidden = false;
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibrarySongTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: impl Into<String>) {
        self.identifier = identifier.into();
    }

    fn set_represented_item(&mut self, represented_item: VlcLibraryRepresentedItem) {
        self.song_name_text = represented_item.display_string.clone();
        self.duration_text = represented_item.duration_string();
        self.track_number_text = represented_item.track_number_string();
        self.represented_item = Some(represented_item);
    }

    fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }
}

/// Pure-Rust port of `VLCLibraryAlbumTracksTableViewDelegate`.
///
/// Upstream Objective-C implementation:
/// - `init`: sets `self.cellViewIdentifier = VLCAudioLibrarySongCellIdentifier`
/// - `makeCellView`: returns `[VLCLibrarySongTableCellView fromNibWithOwner:self]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAlbumTracksTableViewDelegate {
    cell_view_identifier: String,
    shows_mark_unplayed_actions: bool,
}

impl Default for VlcLibraryAlbumTracksTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcLibraryAlbumTracksTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibraryAlbumTracksTableViewDelegate(cell_view_identifier={:?}, shows_mark_unplayed_actions={})",
            self.cell_view_identifier, self.shows_mark_unplayed_actions
        )
    }
}

impl VlcLibraryAlbumTracksTableViewDelegate {
    /// Mirrors `-[VLCLibraryAlbumTracksTableViewDelegate init]`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Returns the configured table cell view identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Updates the table cell view identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.cell_view_identifier = identifier.into();
    }

    /// Returns whether mark-as-unplayed row actions are enabled.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Enables or disables mark-as-unplayed row actions.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Mirrors `-[VLCLibraryAlbumTracksTableViewDelegate makeCellView]`,
    /// constructing a `VLCLibrarySongTableCellView` from nib with `self` as owner.
    pub fn make_cell_view(&self) -> VlcLibrarySongTableCellView {
        let mut cell = VlcLibrarySongTableCellView::from_nib_with_owner(Some(&self.cell_view_identifier));
        cell.set_identifier(self.cell_view_identifier.clone());
        cell
    }

    /// Mirrors `-[VLCLibraryTableViewDelegate configureCellView:]`.
    /// Because `VLCLibrarySongTableCellView` is not a `VLCLibraryTableCellView`,
    /// configuration leaves `VLCLibrarySongTableCellView` untouched while ensuring
    /// its identifier matches `self.cell_view_identifier` when needed.
    pub fn configure_cell_view<V: VlcLibraryTableCellViewProtocol>(&self, cell_view: &mut V) {
        if cell_view.identifier().is_empty() {
            cell_view.set_identifier(self.cell_view_identifier.clone());
        }
    }

    /// Resolves a table row's cell view using an optionally recycled view and
    /// an optional `VlcLibraryRepresentedItem`, matching `tableView:viewForTableColumn:row:`.
    pub fn resolve_cell_view(
        &self,
        recycled_cell: Option<VlcLibrarySongTableCellView>,
        represented_item: Option<VlcLibraryRepresentedItem>,
    ) -> VlcResult<VlcLibrarySongTableCellView> {
        let mut cell_view = match recycled_cell {
            Some(mut existing) => {
                existing.prepare_for_reuse();
                existing
            }
            None => self.make_cell_view(),
        };

        self.configure_cell_view(&mut cell_view);

        if let Some(item) = represented_item {
            cell_view.set_represented_item(item);
        }

        Ok(cell_view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_audio_library_song_cell_identifier() {
        let delegate = VlcLibraryAlbumTracksTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER
        );
        assert_eq!(
            delegate.cell_view_identifier(),
            "VLCAudioLibrarySongCellIdentifier"
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert_eq!(VlcLibraryAlbumTracksTableViewDelegate::default(), delegate);
    }

    #[test]
    fn make_cell_view_instantiates_song_cell_with_owner_and_defaults() {
        let delegate = VlcLibraryAlbumTracksTableViewDelegate::new();
        let cell = delegate.make_cell_view();

        assert_eq!(cell.identifier(), VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER);
        assert_eq!(
            cell.owner_tag(),
            Some(VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER)
        );
        assert!(cell.represented_item().is_none());
        assert!(cell.play_instantly_hidden);
        assert!(!cell.track_number_hidden);
        assert_eq!(cell.song_name_text, "");
    }

    #[test]
    fn resolve_cell_view_populates_song_fields_and_reuses_cleanly() {
        let delegate = VlcLibraryAlbumTracksTableViewDelegate::new();
        let track = VlcLibraryRepresentedItem::new(42, "Track One", vlc_tick_from_sec(185), 3);

        let cell = delegate
            .resolve_cell_view(None, Some(track.clone()))
            .expect("resolve_cell_view should succeed");
        assert_eq!(cell.song_name_text, "Track One");
        assert_eq!(cell.duration_text, "3:05");
        assert_eq!(cell.track_number_text, "3");
        assert_eq!(track.duration_ms(), 185_000);
        assert_eq!(cell.represented_item(), Some(&track));

        // Recycled cell with track_number == 0 should reset and render em-dash.
        let unnumbered = VlcLibraryRepresentedItem::new(43, "Interlude", vlc_tick_from_ms(9_000), 0);
        let reused = delegate
            .resolve_cell_view(Some(cell), Some(unnumbered))
            .expect("resolve_cell_view on recycled cell should succeed");
        assert_eq!(reused.song_name_text, "Interlude");
        assert_eq!(reused.duration_text, "0:09");
        assert_eq!(reused.track_number_text, "—");
    }

    #[test]
    fn configure_cell_view_preserves_non_empty_identifier_and_fills_empty() {
        let mut delegate = VlcLibraryAlbumTracksTableViewDelegate::new();
        delegate.set_cell_view_identifier("CustomSongCellIdentifier");

        let mut cell = VlcLibrarySongTableCellView::from_nib_with_owner(None);
        cell.set_identifier("");
        delegate.configure_cell_view(&mut cell);
        assert_eq!(cell.identifier(), "CustomSongCellIdentifier");

        cell.set_identifier("ExplicitCellId");
        delegate.configure_cell_view(&mut cell);
        assert_eq!(cell.identifier(), "ExplicitCellId");
    }
}
