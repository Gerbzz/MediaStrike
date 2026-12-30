//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/interface_widgets.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/interface_widgets.hpp`
//! - Copyright (C) 2006-2008 the VideoLAN team
//! - Authors: Clément Stenac, Jean-Baptiste Kempf, Rafaël Carré
//! - License: GPL-2.0-or-later
//!
//! Declares custom widgets for the Qt main interface, notably [`CoverArtLabel`],
//! which displays album/media cover art for a [`SharedInputItem`], exposes
//! context-menu actions for fetching or selecting cover art, opens the media
//! info dialog on double-click when no item is bound outside `MetaPanel`, and
//! emits [`CoverArtSignal`] notifications on user edits.

use std::sync::Arc;

use crate::prelude::*;

/// Default minimum width (in logical pixels) for [`CoverArtLabel`].
pub const COVER_ART_MIN_WIDTH: u32 = 128;

/// Default minimum height (in logical pixels) for [`CoverArtLabel`].
pub const COVER_ART_MIN_HEIGHT: u32 = 128;

/// Resource URI for the fallback placeholder artwork when no cover art is loaded.
pub const PLACEHOLDER_NOART_URI: &str = ":/placeholder/noart.png";

/// File filter string used when selecting cover art from disk.
pub const COVER_ART_IMAGE_FILTER: &str = "Image Files (*.gif *.jpg *.jpeg *.png)";

/// Pure-Rust representation of `input_item_t` referenced by `SharedInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub art_url: Option<String>,
}

impl InputItem {
    /// Creates a new input item with optional artwork URL.
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            art_url: None,
        }
    }

    /// Returns a copy of this input item with the specified artwork URL.
    pub fn with_art_url(mut self, art_url: impl Into<String>) -> Self {
        let url = art_url.into();
        self.meta.set("artwork_url", url.clone());
        self.art_url = Some(url);
        self
    }

    /// Resolves the decoded artwork URL if present and non-empty.
    pub fn decoded_art_url(&self) -> Option<&str> {
        self.art_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.meta.get("artwork_url").filter(|s| !s.is_empty()))
    }
}

/// Ref-counted shared handle mirroring `SharedInputItem` (`vlc_shared_data_ptr<input_item_t>`).
#[derive(Debug, Clone, Default)]
pub struct SharedInputItem(Option<Arc<InputItem>>);

impl SharedInputItem {
    /// Creates an empty (null) `SharedInputItem`.
    pub const fn empty() -> Self {
        Self(None)
    }

    /// Wraps an [`InputItem`] in a shared reference-counted handle.
    pub fn from_item(item: InputItem) -> Self {
        Self(Some(Arc::new(item)))
    }

    /// Returns `true` if this handle points to an input item.
    pub fn is_valid(&self) -> bool {
        self.0.is_some()
    }

    /// Returns a reference to the inner [`InputItem`], if bound.
    pub fn get(&self) -> Option<&InputItem> {
        self.0.as_deref()
    }

    /// Returns the strong reference count for the underlying item (0 when empty).
    pub fn strong_count(&self) -> usize {
        self.0.as_ref().map_or(0, Arc::strong_count)
    }
}

impl PartialEq for SharedInputItem {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }
}

impl Eq for SharedInputItem {}

/// Opaque Qt interface context corresponding to `qt_intf_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QtIntf {
    pub dialog_file_path: String,
    pub main_interface_ready: bool,
}

impl QtIntf {
    /// Creates a new Qt interface context with a default dialog directory.
    pub fn new(dialog_file_path: impl Into<String>) -> Self {
        Self {
            dialog_file_path: dialog_file_path.into(),
            main_interface_ready: true,
        }
    }
}

/// Alignment policy matching `Qt::Alignment` subset used by `CoverArtLabel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Alignment {
    #[default]
    AlignCenter,
    AlignLeft,
    AlignRight,
}

/// Context menu policy matching `Qt::ContextMenuPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ContextMenuPolicy {
    #[default]
    NoContextMenu,
    ActionsContextMenu,
}

/// Action identifier attached to [`CoverArtLabel`]'s context menu.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CoverArtActionKind {
    DownloadCoverArt,
    AddCoverArtFromFile,
}

/// Widget action descriptor mirroring `QAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WidgetAction {
    pub kind: CoverArtActionKind,
    pub label: &'static str,
    pub enabled: bool,
}

impl WidgetAction {
    /// Creates a new enabled action descriptor.
    pub const fn new(kind: CoverArtActionKind, label: &'static str) -> Self {
        Self {
            kind,
            label,
            enabled: true,
        }
    }
}

/// Mouse event state mirroring `QMouseEvent` for `mouseDoubleClickEvent`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct MouseEvent {
    pub x: i32,
    pub y: i32,
    pub accepted: bool,
}

impl MouseEvent {
    /// Creates an unaccepted mouse event at `(x, y)`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            accepted: false,
        }
    }

    /// Marks the event as accepted (`event->accept()`).
    pub fn accept(&mut self) {
        self.accepted = true;
    }
}

/// Signals emitted by [`CoverArtLabel`] corresponding to Qt `signals:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CoverArtSignal {
    /// Emitted when cover art editing begins/completes (`void editing()`).
    Editing,
    /// Emitted with the selected artwork URI (`void artSelected(const QString&)`).
    ArtSelected(String),
}

/// Host interaction records produced by [`CoverArtLabel`] slots/events.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CoverArtHostRequest {
    /// Requests the player controller to download/update art for input item `id`.
    RequestArtUpdate { item_id: u64 },
    /// Requests opening the media info dialog (`THEDP->mediaInfoDialog()`).
    OpenMediaInfoDialog,
}

/// Custom `QLabel` widget displaying cover art for the active media item.
///
/// Direct Rust translation of `class CoverArtLabel : public QLabel` from
/// `modules/gui/qt/widgets/native/interface_widgets.hpp`.
#[derive(Debug, Clone)]
pub struct CoverArtLabel {
    p_intf: Option<QtIntf>,
    p_item: SharedInputItem,
    in_meta_panel: bool,
    min_width: u32,
    min_height: u32,
    scaled_contents: bool,
    alignment: Alignment,
    context_menu_policy: ContextMenuPolicy,
    actions: Vec<WidgetAction>,
    displayed_art_uri: String,
    using_placeholder: bool,
    emitted_signals: Vec<CoverArtSignal>,
    host_requests: Vec<CoverArtHostRequest>,
}

impl CoverArtLabel {
    /// Constructs a new `CoverArtLabel` matching `CoverArtLabel(QWidget *parent, qt_intf_t *)`.
    ///
    /// `in_meta_panel` reflects whether the widget's ancestor window is `MetaPanel`
    /// (checked during `mouseDoubleClickEvent`).
    pub fn new(in_meta_panel: bool, p_intf: Option<QtIntf>) -> Self {
        let mut label = Self {
            p_intf,
            p_item: SharedInputItem::empty(),
            in_meta_panel,
            min_width: COVER_ART_MIN_WIDTH,
            min_height: COVER_ART_MIN_HEIGHT,
            scaled_contents: false,
            alignment: Alignment::AlignCenter,
            context_menu_policy: ContextMenuPolicy::NoContextMenu,
            actions: vec![
                WidgetAction::new(CoverArtActionKind::DownloadCoverArt, "Download cover art"),
                WidgetAction::new(
                    CoverArtActionKind::AddCoverArtFromFile,
                    "Add cover art from file",
                ),
            ],
            displayed_art_uri: String::new(),
            using_placeholder: true,
            emitted_signals: Vec::new(),
            host_requests: Vec::new(),
        };
        label.show_art_update();
        label
    }

    /// Binds a [`SharedInputItem`] to the widget (`CoverArtLabel::setItem`).
    ///
    /// Updates context menu policy (`ActionsContextMenu` when valid, `NoContextMenu`
    /// otherwise) and refreshes the displayed artwork.
    pub fn set_item(&mut self, item: SharedInputItem) {
        if item == self.p_item {
            self.show_art_update();
            return;
        }

        self.p_item = item;
        self.context_menu_policy = if self.p_item.is_valid() {
            ContextMenuPolicy::ActionsContextMenu
        } else {
            ContextMenuPolicy::NoContextMenu
        };

        self.show_art_update();
    }

    /// Returns the currently bound [`SharedInputItem`].
    pub fn item(&self) -> &SharedInputItem {
        &self.p_item
    }

    /// Returns the associated [`QtIntf`] context, if present.
    pub fn intf(&self) -> Option<&QtIntf> {
        self.p_intf.as_ref()
    }

    /// Returns the minimum widget dimensions `(width, height)`.
    pub const fn minimum_size(&self) -> (u32, u32) {
        (self.min_width, self.min_height)
    }

    /// Returns whether contents are stretched without aspect preservation.
    pub const fn has_scaled_contents(&self) -> bool {
        self.scaled_contents
    }

    /// Returns the label alignment.
    pub const fn alignment(&self) -> Alignment {
        self.alignment
    }

    /// Returns the active context menu policy.
    pub const fn context_menu_policy(&self) -> ContextMenuPolicy {
        self.context_menu_policy
    }

    /// Returns the registered context menu actions.
    pub fn actions(&self) -> &[WidgetAction] {
        &self.actions
    }

    /// Returns the currently displayed artwork URI (or [`PLACEHOLDER_NOART_URI`]).
    pub fn displayed_art_uri(&self) -> &str {
        &self.displayed_art_uri
    }

    /// Returns `true` when the fallback placeholder image is displayed.
    pub const fn is_using_placeholder(&self) -> bool {
        self.using_placeholder
    }

    /// Handles double-click events (`CoverArtLabel::mouseDoubleClickEvent`).
    ///
    /// Opens the media info dialog when no item is bound and the parent window
    /// is not `MetaPanel`, and always accepts the event. Returns `true` if the
    /// media info dialog request was triggered.
    pub fn mouse_double_click_event(&mut self, event: &mut MouseEvent) -> bool {
        let mut opened = false;
        if !self.p_item.is_valid() && !self.in_meta_panel {
            self.host_requests
                .push(CoverArtHostRequest::OpenMediaInfoDialog);
            opened = true;
        }
        event.accept();
        opened
    }

    /// Updates displayed artwork from an explicit URL (`showArtUpdate(const QString&)`).
    ///
    /// Empty URLs fall back to [`PLACEHOLDER_NOART_URI`].
    pub fn show_art_update_url(&mut self, url: &str) {
        if url.is_empty() {
            self.displayed_art_uri = PLACEHOLDER_NOART_URI.to_owned();
            self.using_placeholder = true;
        } else {
            self.displayed_art_uri = url.to_owned();
            self.using_placeholder = false;
        }
    }

    /// Refreshes displayed artwork from the currently bound item (`showArtUpdate()`).
    pub fn show_art_update(&mut self) {
        let url = self
            .p_item
            .get()
            .and_then(|item| item.decoded_art_url())
            .unwrap_or("")
            .to_owned();
        self.show_art_update_url(&url);
    }

    /// Slot `askForUpdate()`: requests asynchronous cover art download for `p_item`.
    ///
    /// Returns [`VlcError::NoObj`] if no input item is currently bound.
    pub fn ask_for_update(&mut self) -> VlcResult<()> {
        let item = self.p_item.get().ok_or(VlcError::NoObj)?;
        self.host_requests
            .push(CoverArtHostRequest::RequestArtUpdate { item_id: item.id });
        Ok(())
    }

    /// Slot `setArtFromFile()`: applies a user-selected artwork file URL/path.
    ///
    /// Mirrors `CoverArtLabel::setArtFromFile()`: requires a bound `p_item`,
    /// ignores empty/cancelled selections, updates the displayed artwork, and
    /// emits [`CoverArtSignal::ArtSelected`] followed by [`CoverArtSignal::Editing`].
    pub fn set_art_from_file(&mut self, selected_file_url: Option<&str>) -> VlcResult<()> {
        if !self.p_item.is_valid() {
            return Err(VlcError::NoObj);
        }

        let Some(file_url) = selected_file_url.filter(|s| !s.is_empty()) else {
            return Ok(());
        };

        let local_path = file_url.strip_prefix("file://").unwrap_or(file_url);
        self.show_art_update_url(local_path);
        self.emitted_signals
            .push(CoverArtSignal::ArtSelected(file_url.to_owned()));
        self.emitted_signals.push(CoverArtSignal::Editing);
        Ok(())
    }

    /// Slot `clear()`: clears the current artwork back to the placeholder.
    pub fn clear(&mut self) {
        self.show_art_update_url("");
    }

    /// Returns a slice of signals emitted since the last [`Self::take_signals`] call.
    pub fn signals(&self) -> &[CoverArtSignal] {
        &self.emitted_signals
    }

    /// Drains and returns all pending emitted signals.
    pub fn take_signals(&mut self) -> Vec<CoverArtSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Returns host requests queued since the last [`Self::take_host_requests`] call.
    pub fn host_requests(&self) -> &[CoverArtHostRequest] {
        &self.host_requests
    }

    /// Drains and returns all pending host requests.
    pub fn take_host_requests(&mut self) -> Vec<CoverArtHostRequest> {
        std::mem::take(&mut self.host_requests)
    }
}

impl Drop for CoverArtLabel {
    /// Mirrors `CoverArtLabel::~CoverArtLabel()`, detaching all registered actions.
    fn drop(&mut self) {
        self.actions.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_construction_uses_placeholder_and_no_context_menu() {
        let label = CoverArtLabel::new(false, Some(QtIntf::new("/media/music")));

        assert_eq!(label.minimum_size(), (128, 128));
        assert!(!label.has_scaled_contents());
        assert_eq!(label.alignment(), Alignment::AlignCenter);
        assert_eq!(label.context_menu_policy(), ContextMenuPolicy::NoContextMenu);
        assert_eq!(label.actions().len(), 2);
        assert_eq!(label.displayed_art_uri(), PLACEHOLDER_NOART_URI);
        assert!(label.is_using_placeholder());
        assert!(!label.item().is_valid());
    }

    #[test]
    fn set_item_updates_context_menu_policy_and_art() {
        let mut label = CoverArtLabel::new(false, None);
        let item = SharedInputItem::from_item(
            InputItem::new(42, "file:///song.flac", "Track 1")
                .with_art_url("/cache/cover.jpg"),
        );

        label.set_item(item.clone());
        assert_eq!(
            label.context_menu_policy(),
            ContextMenuPolicy::ActionsContextMenu
        );
        assert_eq!(label.displayed_art_uri(), "/cache/cover.jpg");
        assert!(!label.is_using_placeholder());
        assert_eq!(item.strong_count(), 2);

        label.clear();
        assert_eq!(label.displayed_art_uri(), PLACEHOLDER_NOART_URI);
        assert!(label.is_using_placeholder());

        label.set_item(SharedInputItem::empty());
        assert_eq!(label.context_menu_policy(), ContextMenuPolicy::NoContextMenu);
        assert_eq!(item.strong_count(), 1);
    }

    #[test]
    fn double_click_opens_media_info_only_when_empty_outside_meta_panel() {
        let mut main_label = CoverArtLabel::new(false, None);
        let mut ev = MouseEvent::new(10, 20);
        assert!(main_label.mouse_double_click_event(&mut ev));
        assert!(ev.accepted);
        assert_eq!(
            main_label.take_host_requests(),
            vec![CoverArtHostRequest::OpenMediaInfoDialog]
        );

        let mut meta_panel_label = CoverArtLabel::new(true, None);
        let mut ev2 = MouseEvent::new(5, 5);
        assert!(!meta_panel_label.mouse_double_click_event(&mut ev2));
        assert!(ev2.accepted);
        assert!(meta_panel_label.host_requests().is_empty());

        main_label.set_item(SharedInputItem::from_item(InputItem::new(
            7,
            "file:///movie.mkv",
            "Movie",
        )));
        let mut ev3 = MouseEvent::new(1, 1);
        assert!(!main_label.mouse_double_click_event(&mut ev3));
        assert!(ev3.accepted);
    }

    #[test]
    fn slots_enforce_bound_item_and_emit_expected_signals() {
        let mut label = CoverArtLabel::new(false, None);
        assert_eq!(label.ask_for_update(), Err(VlcError::NoObj));
        assert_eq!(
            label.set_art_from_file(Some("file:///tmp/art.png")),
            Err(VlcError::NoObj)
        );

        label.set_item(SharedInputItem::from_item(InputItem::new(
            99,
            "file:///album.mp3",
            "Album",
        )));
        assert_eq!(label.ask_for_update(), Ok(()));
        assert_eq!(
            label.take_host_requests(),
            vec![CoverArtHostRequest::RequestArtUpdate { item_id: 99 }]
        );

        // Cancelled file dialog emits nothing.
        assert_eq!(label.set_art_from_file(None), Ok(()));
        assert!(label.signals().is_empty());

        // Selecting a valid file updates display and emits ArtSelected + Editing.
        assert_eq!(
            label.set_art_from_file(Some("file:///covers/front.png")),
            Ok(())
        );
        assert_eq!(label.displayed_art_uri(), "/covers/front.png");
        assert!(!label.is_using_placeholder());
        assert_eq!(
            label.take_signals(),
            vec![
                CoverArtSignal::ArtSelected("file:///covers/front.png".to_owned()),
                CoverArtSignal::Editing,
            ]
        );
    }
}
