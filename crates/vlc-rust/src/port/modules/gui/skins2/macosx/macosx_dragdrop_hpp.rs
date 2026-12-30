//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_dragdrop.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/macosx/macosx_dragdrop.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)
//!
//! Provides the macOS skins2 drag-and-drop handler (`MacOSXDragDrop`), pasteboard
//! drop-view state (`VLCDropView`), window association (`NSWindow` / `GenericWindow`),
//! and dropped-item dispatch contract in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// Dragged pasteboard data types registered by `VLCDropView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PasteboardDragType {
    /// `NSPasteboardTypeFileURL`
    FileUrl,
    /// `NSPasteboardTypeURL`
    Url,
    /// `NSPasteboardTypeString`
    String,
}

/// Default pasteboard types accepted by `VLCDropView`.
pub const DEFAULT_REGISTERED_DRAG_TYPES: [PasteboardDragType; 3] = [
    PasteboardDragType::FileUrl,
    PasteboardDragType::Url,
    PasteboardDragType::String,
];

/// Drag operation returned by `draggingEntered` (`NSDragOperation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DragOperation {
    #[default]
    None,
    Copy,
}

/// Rectangle geometry mirroring `NSRect` for drop-view placement.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DragRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl DragRect {
    /// Creates a new `DragRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
}

/// Autoresizing flags mirroring `NSViewWidthSizable | NSViewHeightSizable`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ViewAutoresizingMask(pub u32);

impl ViewAutoresizingMask {
    pub const NONE: Self = Self(0);
    pub const WIDTH_SIZABLE: Self = Self(1 << 1);
    pub const HEIGHT_SIZABLE: Self = Self(1 << 4);
    pub const WIDTH_AND_HEIGHT_SIZABLE: Self =
        Self(Self::WIDTH_SIZABLE.0 | Self::HEIGHT_SIZABLE.0);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl Default for ViewAutoresizingMask {
    fn default() -> Self {
        Self::WIDTH_AND_HEIGHT_SIZABLE
    }
}

/// Window type mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GenericWindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Minimal interface context mirroring `intf_thread_t` / `SkinObject` ownership.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinIntf {
    pub id: u64,
    pub name: String,
}

impl SkinIntf {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

impl Default for SkinIntf {
    fn default() -> Self {
        Self {
            id: 0,
            name: "skins2".to_string(),
        }
    }
}

/// Pure-Rust representation of an associated `GenericWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindowRef {
    pub id: u64,
    pub window_type: GenericWindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
}

impl GenericWindowRef {
    pub fn new(id: u64, window_type: GenericWindowType, drag_drop: bool, play_on_drop: bool) -> Self {
        Self {
            id,
            window_type,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            drag_drop,
            play_on_drop,
            visible: false,
        }
    }
}

/// Pure-Rust descriptor for an AppKit `NSWindow` hosting the drop view.
#[derive(Debug, Clone, PartialEq)]
pub struct NsWindow {
    pub window_id: u64,
    pub content_bounds: DragRect,
    pub has_content_view: bool,
}

impl NsWindow {
    pub fn new(window_id: u64, content_bounds: DragRect) -> Self {
        Self {
            window_id,
            content_bounds,
            has_content_view: true,
        }
    }
}

/// Pure-Rust representation of `VLCDropView` (`NSView` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDropView {
    pub frame: DragRect,
    pub autoresizing_mask: ViewAutoresizingMask,
    pub registered_types: Vec<PasteboardDragType>,
    pub attached_to_superview: bool,
    pub handler_bound: bool,
}

impl VlcDropView {
    /// Initializes a drop view with `frame` and registers standard pasteboard types.
    pub fn with_frame(frame: DragRect) -> Self {
        Self {
            frame,
            autoresizing_mask: ViewAutoresizingMask::WIDTH_AND_HEIGHT_SIZABLE,
            registered_types: DEFAULT_REGISTERED_DRAG_TYPES.to_vec(),
            attached_to_superview: false,
            handler_bound: true,
        }
    }

    /// Mirrors `-[VLCDropView draggingEntered:]`, accepting dropped items as copy.
    pub fn dragging_entered(&self, offered_types: &[PasteboardDragType]) -> DragOperation {
        if !self.handler_bound {
            return DragOperation::None;
        }
        let accepts = offered_types
            .iter()
            .any(|t| self.registered_types.contains(t));
        if accepts {
            DragOperation::Copy
        } else {
            DragOperation::None
        }
    }

    /// Mirrors cleanup in `~MacOSXDragDrop()`.
    pub fn remove_from_superview(&mut self) {
        self.handler_bound = false;
        self.attached_to_superview = false;
    }
}

/// A single dropped media item normalized into a playback/enqueue command (`CmdAddItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DroppedItem {
    pub raw_input: String,
    pub uri: String,
    pub play_now: bool,
}

/// Sink trait for receiving dropped items queued by `MacOsxDragDrop::handle_drop`.
pub trait DropCommandSink: fmt::Debug {
    fn enqueue_add_item(&mut self, item: DroppedItem) -> VlcResult<()>;
}

/// In-memory queue sink modeling `AsyncQueue` + `CmdAddItem`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct VecDropSink {
    pub items: Vec<DroppedItem>,
}

impl DropCommandSink for VecDropSink {
    fn enqueue_add_item(&mut self, item: DroppedItem) -> VlcResult<()> {
        self.items.push(item);
        Ok(())
    }
}

/// macOS drag-and-drop handler (`MacOSXDragDrop : public SkinObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacOsxDragDrop {
    intf: SkinIntf,
    window: Option<NsWindow>,
    drop_view: Option<VlcDropView>,
    play_on_drop: bool,
    win: Option<GenericWindowRef>,
    dispatched_items: Vec<DroppedItem>,
}

/// Upstream C++ class name alias.
pub type MacOSXDragDrop = MacOsxDragDrop;

impl MacOsxDragDrop {
    /// Constructs a `MacOSXDragDrop` handler and attaches a `VLCDropView` if `window`
    /// has a content view.
    pub fn new(
        intf: SkinIntf,
        window: Option<NsWindow>,
        play_on_drop: bool,
        win: Option<GenericWindowRef>,
    ) -> Self {
        let drop_view = window.as_ref().and_then(|w| {
            if w.has_content_view {
                let mut view = VlcDropView::with_frame(w.content_bounds);
                view.attached_to_superview = true;
                Some(view)
            } else {
                None
            }
        });

        Self {
            intf,
            window,
            drop_view,
            play_on_drop,
            win,
            dispatched_items: Vec::new(),
        }
    }

    /// Returns the `SkinObject` interface context (`getIntf()`).
    pub fn get_intf(&self) -> &SkinIntf {
        &self.intf
    }

    /// Checks if dropped files should start playing immediately (`getPlayOnDrop()`).
    pub fn get_play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    /// Updates the `play_on_drop` behavior.
    pub fn set_play_on_drop(&mut self, play_on_drop: bool) {
        self.play_on_drop = play_on_drop;
    }

    /// Returns the associated `GenericWindow` (`getWindow()`).
    pub fn get_window(&self) -> Option<&GenericWindowRef> {
        self.win.as_ref()
    }

    /// Returns a mutable reference to the associated `GenericWindow`.
    pub fn get_window_mut(&mut self) -> Option<&mut GenericWindowRef> {
        self.win.as_mut()
    }

    /// Returns the associated `NSWindow` descriptor, if present.
    pub fn ns_window(&self) -> Option<&NsWindow> {
        self.window.as_ref()
    }

    /// Returns the active `VLCDropView`, if attached.
    pub fn drop_view(&self) -> Option<&VlcDropView> {
        self.drop_view.as_ref()
    }

    /// Returns all items previously dispatched through `handle_drop`.
    pub fn dispatched_items(&self) -> &[DroppedItem] {
        &self.dispatched_items
    }

    /// Handles dropped file paths or URIs (`handleDrop(const char **files, int count)`).
    ///
    /// Each non-empty entry is converted to a `file://` URI if it does not already
    /// carry a URI scheme, and `play_now` is set to `self.play_on_drop && (index == 0)`.
    pub fn handle_drop(&mut self, files: &[&str]) -> VlcResult<Vec<DroppedItem>> {
        let mut sink = VecDropSink::default();
        self.handle_drop_with_sink(files, &mut sink)?;
        Ok(sink.items)
    }

    /// Handles dropped files and forwards each generated `CmdAddItem` equivalent to `sink`.
    pub fn handle_drop_with_sink(
        &mut self,
        files: &[&str],
        sink: &mut dyn DropCommandSink,
    ) -> VlcResult<usize> {
        let mut added = 0usize;
        for (idx, &raw) in files.iter().enumerate() {
            if raw.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "dropped file entry at index {idx} is empty"
                )));
            }

            let uri = path_to_uri(raw);
            let play_now = self.play_on_drop && idx == 0;
            let item = DroppedItem {
                raw_input: raw.to_string(),
                uri,
                play_now,
            };

            sink.enqueue_add_item(item.clone())?;
            self.dispatched_items.push(item);
            added += 1;
        }
        Ok(added)
    }

    /// Explicitly detaches the `VLCDropView` from its superview (`~MacOSXDragDrop()`).
    pub fn detach(&mut self) {
        if let Some(view) = self.drop_view.as_mut() {
            view.remove_from_superview();
        }
        self.drop_view = None;
    }
}

impl Drop for MacOsxDragDrop {
    fn drop(&mut self) {
        self.detach();
    }
}

/// Converts a filesystem path into a `file://` URI, or preserves an existing URI.
pub fn path_to_uri(input: &str) -> String {
    if has_uri_scheme(input) {
        return input.to_string();
    }

    let normalized = input.replace('\\', "/");
    let mut uri = String::from("file://");
    if !normalized.starts_with('/') {
        uri.push('/');
    }
    percent_encode_uri_path(&normalized, &mut uri);
    uri
}

fn has_uri_scheme(s: &str) -> bool {
    let Some(pos) = s.find("://") else {
        return false;
    };
    if pos == 0 {
        return false;
    }
    let scheme = &s.as_bytes()[..pos];
    scheme[0].is_ascii_alphabetic()
        && scheme
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
}

fn percent_encode_uri_path(path: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in path.as_bytes() {
        let is_unreserved_or_sep = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if is_unreserved_or_sep {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_attaches_drop_view_and_preserves_properties() {
        let intf = SkinIntf::new(42, "skins2");
        let ns_win = NsWindow::new(7, DragRect::new(0.0, 0.0, 640.0, 480.0));
        let generic_win = GenericWindowRef::new(9, GenericWindowType::TopWindow, true, true);

        let mut handler = MacOSXDragDrop::new(intf, Some(ns_win), true, Some(generic_win));

        assert!(handler.get_play_on_drop());
        assert_eq!(handler.get_window().map(|w| w.id), Some(9));
        let view = handler.drop_view().expect("drop view should be attached");
        assert!(view.attached_to_superview);
        assert!(view.handler_bound);
        assert!(view
            .autoresizing_mask
            .contains(ViewAutoresizingMask::WIDTH_AND_HEIGHT_SIZABLE));
        assert_eq!(
            view.dragging_entered(&[PasteboardDragType::FileUrl]),
            DragOperation::Copy
        );

        handler.detach();
        assert!(handler.drop_view().is_none());
    }

    #[test]
    fn handle_drop_converts_paths_and_sets_play_now_only_on_first_item() {
        let mut handler = MacOsxDragDrop::new(SkinIntf::default(), None, true, None);

        let items = handler
            .handle_drop(&[
                "/Users/test/My Movie.mp4",
                "https://streams.example.org/live.m3u8",
                "/Users/test/next.flac",
            ])
            .expect("valid drop entries should succeed");

        assert_eq!(items.len(), 3);
        assert_eq!(items[0].uri, "file:///Users/test/My%20Movie.mp4");
        assert!(items[0].play_now);
        assert_eq!(items[1].uri, "https://streams.example.org/live.m3u8");
        assert!(!items[1].play_now);
        assert_eq!(items[2].uri, "file:///Users/test/next.flac");
        assert!(!items[2].play_now);
        assert_eq!(handler.dispatched_items().len(), 3);
    }

    #[test]
    fn handle_drop_respects_play_on_drop_false_and_rejects_empty_entries() {
        let mut handler = MacOsxDragDrop::new(SkinIntf::default(), None, false, None);

        let items = handler
            .handle_drop(&["/tmp/sample.mkv"])
            .expect("single file should succeed");
        assert_eq!(items.len(), 1);
        assert!(!items[0].play_now);

        let err = handler
            .handle_drop(&["/tmp/ok.mp3", ""])
            .expect_err("empty file path must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn empty_drop_list_and_unattached_window_are_noops() {
        let no_content = NsWindow {
            window_id: 1,
            content_bounds: DragRect::default(),
            has_content_view: false,
        };
        let mut handler = MacOsxDragDrop::new(SkinIntf::default(), Some(no_content), true, None);
        assert!(handler.drop_view().is_none());

        let items = handler.handle_drop(&[]).expect("empty drop list is valid");
        assert!(items.is_empty());
    }
}
