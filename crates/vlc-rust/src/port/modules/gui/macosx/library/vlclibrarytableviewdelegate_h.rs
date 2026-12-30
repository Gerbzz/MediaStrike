//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/VLCLibraryTableViewDelegate.h`
//!
//! Upstream copyright & provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Defines the macOS library table view delegate contract (`VLCLibraryTableViewDelegate`),
//! its cell-view protocol interface (`VLCLibraryTableCellViewProtocol`), and associated
//! `NSTableViewDelegate` cell-creation/configuration and row-action types.

use crate::prelude::*;
use std::fmt;

/// Default cell view reuse identifier used by `VLCLibraryTableViewDelegate`.
pub const DEFAULT_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";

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

/// Semantic kind of a table row action produced by `VLCLibraryTableViewDelegate`.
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

/// Represented item payload passed to cell views conforming to `VLCLibraryTableCellViewProtocol`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCLibraryRepresentedItem {
    pub library_id: i64,
    pub title: String,
    pub media_type: VLCMediaLibraryMediaType,
    pub favorited: bool,
    pub last_played_tick: VlcTick,
    pub meta: VlcMeta,
}

impl VLCLibraryRepresentedItem {
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            media_type: VLCMediaLibraryMediaType::Unknown,
            favorited: false,
            last_played_tick: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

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

    /// Configures whether the "mark unplayed" action button is visible on this cell view.
    fn set_shows_mark_unplayed_button(&mut self, shows: bool);
}

/// Concrete table cell view returned by `VLCLibraryTableViewDelegate::make_cell_view`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCLibraryTableCellView {
    pub identifier: String,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<VLCLibraryRepresentedItem>,
}

impl VLCLibraryTableCellView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            shows_mark_unplayed_button: false,
            represented_item: None,
        }
    }
}

impl VLCLibraryTableCellViewProtocol for VLCLibraryTableCellView {
    fn set_represented_item(&mut self, represented_item: VLCLibraryRepresentedItem) {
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
/// `VLCLibraryTableViewDelegate`.
pub trait NSTableViewDelegate {
    type CellView: VLCLibraryTableCellViewProtocol;

    /// Builds or configures a cell view for `row` using `represented_item` if present.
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

/// Pure-Rust struct mirroring `@interface VLCLibraryTableViewDelegate : NSObject <NSTableViewDelegate>`.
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

impl fmt::Display for VLCLibraryTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryTableViewDelegate(identifier={:?}, shows_mark_unplayed_actions={})",
            self.cell_view_identifier, self.shows_mark_unplayed_actions
        )
    }
}

impl VLCLibraryTableViewDelegate {
    /// Creates a new `VLCLibraryTableViewDelegate` initialized with
    /// `DEFAULT_CELL_VIEW_IDENTIFIER` and `shows_mark_unplayed_actions = false`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: DEFAULT_CELL_VIEW_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Returns the configured cell view identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Sets the cell view identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.cell_view_identifier = identifier.into();
    }

    /// Returns whether mark-unplayed actions are enabled.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Sets whether mark-unplayed actions are enabled.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Mirrors `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView`.
    pub fn make_cell_view(&self) -> VLCLibraryTableCellView {
        VLCLibraryTableCellView::new(self.cell_view_identifier.clone())
    }

    /// Mirrors `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView`.
    pub fn configure_cell_view<V: VLCLibraryTableCellViewProtocol + ?Sized>(&self, cell_view: &mut V) {
        cell_view.set_shows_mark_unplayed_button(self.shows_mark_unplayed_actions);
    }

    /// Validates that the configured identifier is non-empty, returning a `VlcResult`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.cell_view_identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_view_identifier must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

impl NSTableViewDelegate for VLCLibraryTableViewDelegate {
    type CellView = VLCLibraryTableCellView;

    fn view_for_table_column_row(
        &self,
        reused_view: Option<Self::CellView>,
        represented_item: Option<VLCLibraryRepresentedItem>,
    ) -> Self::CellView {
        let mut cell_view = match reused_view {
            Some(existing) => existing,
            None => {
                let mut created = self.make_cell_view();
                created.set_identifier(self.cell_view_identifier.clone());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_delegate_initializes_identifier_and_creates_configured_cell_view() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier(), DEFAULT_CELL_VIEW_IDENTIFIER);
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(delegate.validate().is_ok());

        delegate.set_cell_view_identifier("CustomLibraryCell");
        delegate.set_shows_mark_unplayed_actions(true);

        let mut item = VLCLibraryRepresentedItem::new(42, "Track 01");
        item.media_type = VLCMediaLibraryMediaType::Audio;
        item.last_played_tick = vlc_tick_from_sec(12);

        let cell = delegate.view_for_table_column_row(None, Some(item.clone()));
        assert_eq!(cell.identifier(), "CustomLibraryCell");
        assert!(cell.shows_mark_unplayed_button);
        assert_eq!(cell.represented_item(), Some(&item));
    }

    #[test]
    fn configure_cell_view_updates_existing_cell_without_recreating() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        let mut cell = delegate.make_cell_view();
        assert!(!cell.shows_mark_unplayed_button);

        delegate.set_shows_mark_unplayed_actions(true);
        delegate.configure_cell_view(&mut cell);
        assert!(cell.shows_mark_unplayed_button);

        delegate.set_shows_mark_unplayed_actions(false);
        let reused = delegate.view_for_table_column_row(Some(cell), None);
        assert!(!reused.shows_mark_unplayed_button);
        assert_eq!(reused.identifier(), DEFAULT_CELL_VIEW_IDENTIFIER);
    }

    #[test]
    fn trailing_row_actions_respect_favorite_and_mark_unplayed_state() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        delegate.set_shows_mark_unplayed_actions(true);

        assert!(delegate
            .row_actions_for_item(None, NSTableRowActionEdge::Leading)
            .is_empty());

        let mut item = VLCLibraryRepresentedItem::new(7, "Demo Video");
        item.favorited = true;
        item.media_type = VLCMediaLibraryMediaType::from(EsCategory::Video);
        item.last_played_tick = vlc_tick_from_ms(500);

        let leading = delegate.row_actions_for_item(Some(&item), NSTableRowActionEdge::Leading);
        assert_eq!(leading.len(), 1);
        assert_eq!(leading[0].kind, VLCLibraryRowActionKind::AppendToPlayQueue);

        let trailing = delegate.row_actions_for_item(Some(&item), NSTableRowActionEdge::Trailing);
        assert_eq!(trailing.len(), 2);
        assert_eq!(trailing[0].kind, VLCLibraryRowActionKind::RemoveFromFavorites);
        assert_eq!(trailing[1].kind, VLCLibraryRowActionKind::MarkAsUnseen);
    }

    #[test]
    fn validate_rejects_blank_cell_identifier() {
        let mut delegate = VLCLibraryTableViewDelegate::new();
        delegate.set_cell_view_identifier("   ");
        assert!(matches!(delegate.validate(), Err(VlcError::InvalidArg(_))));
    }
}
