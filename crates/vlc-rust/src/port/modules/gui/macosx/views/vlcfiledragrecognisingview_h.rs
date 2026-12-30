//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/views/VLCFileDragRecognisingView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCFileDragRecognisingView.h`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Upstream license: GPL-2.0-or-later (crate license: LGPL-2.1-or-later)
//!
//! Defines the `VlcDragDropTarget` trait (mirroring `@protocol VLCDragDropTarget`)
//! and `VlcFileDragRecognisingView` (mirroring `@interface VLCFileDragRecognisingView`),
//! along with pure-Rust representations of the AppKit pasteboard and drag-operation types
//! referenced by the header interface.

use std::collections::HashMap;
use std::fmt;
use std::ops::{BitAnd, BitOr};

#[allow(unused_imports)]
use crate::prelude::*;

/// Uniform Type Identifier used by VLC's macOS media library for dragged media items
/// (`VLCMediaLibraryMediaItemUTI`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibrary-media-item";

/// Pasteboard type identifier for file URLs (`NSPasteboardTypeFileURL`).
pub const PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Pasteboard type identifier for generic URLs (`NSPasteboardTypeURL`).
pub const PASTEBOARD_TYPE_URL: &str = "public.url";

/// Pasteboard type identifier for UTF-8 plain text strings (`NSPasteboardTypeString`).
pub const PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// Legacy AppKit pasteboard type identifier for filename arrays (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

/// Pure-Rust representation of AppKit's `NSDragOperation` bitmask.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DragOperation(u32);

impl DragOperation {
    /// No drag operation allowed (`NSDragOperationNone`).
    pub const NONE: Self = Self(0);
    /// Copy the dragged data (`NSDragOperationCopy`).
    pub const COPY: Self = Self(1 << 0);
    /// Create a link to the dragged data (`NSDragOperationLink`).
    pub const LINK: Self = Self(1 << 1);
    /// Generic operation defined by the destination (`NSDragOperationGeneric`).
    pub const GENERIC: Self = Self(1 << 2);
    /// Private operation negotiated internally (`NSDragOperationPrivate`).
    pub const PRIVATE: Self = Self(1 << 3);
    /// Move the dragged data (`NSDragOperationMove`).
    pub const MOVE: Self = Self(1 << 4);
    /// Delete the dragged data (`NSDragOperationDelete`).
    pub const DELETE: Self = Self(1 << 5);
    /// All standard drag operations (`NSDragOperationEvery`).
    pub const EVERY: Self = Self(u32::MAX);

    /// Creates a `DragOperation` from raw bitflags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bitflags of this `DragOperation`.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all flags in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for DragOperation {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for DragOperation {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// A single item carried on a drag-and-drop [`Pasteboard`] (`NSPasteboardItem`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PasteboardItem {
    data_by_type: HashMap<String, Vec<u8>>,
    strings_by_type: HashMap<String, String>,
}

impl PasteboardItem {
    /// Creates an empty pasteboard item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores raw byte payload for `pboard_type`.
    pub fn set_data(&mut self, pboard_type: impl Into<String>, data: impl Into<Vec<u8>>) {
        self.data_by_type.insert(pboard_type.into(), data.into());
    }

    /// Retrieves raw byte payload for `pboard_type`, if present.
    pub fn data_for_type(&self, pboard_type: &str) -> Option<&[u8]> {
        self.data_by_type.get(pboard_type).map(Vec::as_slice)
    }

    /// Stores a string representation for `pboard_type`.
    pub fn set_string(&mut self, pboard_type: impl Into<String>, value: impl Into<String>) {
        self.strings_by_type.insert(pboard_type.into(), value.into());
    }

    /// Retrieves a string representation for `pboard_type`, if present.
    pub fn string_for_type(&self, pboard_type: &str) -> Option<&str> {
        self.strings_by_type.get(pboard_type).map(String::as_str)
    }
}

/// Pure-Rust representation of AppKit's `NSPasteboard` used during drag sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pasteboard {
    items: Vec<PasteboardItem>,
    property_lists: HashMap<String, Vec<String>>,
}

impl Pasteboard {
    /// Creates an empty pasteboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a [`PasteboardItem`] to this pasteboard.
    pub fn add_item(&mut self, item: PasteboardItem) {
        self.items.push(item);
    }

    /// Returns all items on this pasteboard (`pasteboardItems`).
    pub fn pasteboard_items(&self) -> &[PasteboardItem] {
        &self.items
    }

    /// Sets a string-array property list for `pboard_type` (such as `NSFilenamesPboardType`).
    pub fn set_property_list(
        &mut self,
        pboard_type: impl Into<String>,
        values: Vec<String>,
    ) {
        self.property_lists.insert(pboard_type.into(), values);
    }

    /// Retrieves a string-array property list for `pboard_type` (`propertyListForType:`).
    pub fn property_list_for_type(&self, pboard_type: &str) -> Option<&[String]> {
        self.property_lists.get(pboard_type).map(Vec::as_slice)
    }
}

/// Play-queue item representation resolved from a dropped [`Pasteboard`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DroppedPlayQueueItem {
    /// Serialized media library item payload extracted from `VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI`.
    MediaLibraryPayload(Vec<u8>),
    /// Local filesystem path extracted from a `file://` URL, absolute path string, or filename list.
    FilePath(String),
    /// Media Resource Locator (MRL) URI with a non-file scheme (e.g. `https://`, `rtsp://`).
    Mrl(String),
}

/// Target protocol for views that forward drag-and-drop pasteboards (`@protocol VLCDragDropTarget`).
pub trait VlcDragDropTarget {
    /// Handles a pasteboard received from a drag session (`handlePasteBoardFromDragSession:`).
    ///
    /// Returns `true` if the target accepted and handled the pasteboard contents.
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &Pasteboard) -> bool;
}

/// View helper that recognises file and media-item drag-and-drop gestures and forwards
/// dropped pasteboards to a configured [`VlcDragDropTarget`]
/// (`@interface VLCFileDragRecognisingView`).
pub struct VlcFileDragRecognisingView {
    drop_target: Option<Box<dyn VlcDragDropTarget>>,
    registered_dragged_types: Vec<String>,
    drag_recognition_enabled: bool,
    needs_display: bool,
}

impl fmt::Debug for VlcFileDragRecognisingView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFileDragRecognisingView")
            .field("has_drop_target", &self.drop_target.is_some())
            .field("registered_dragged_types", &self.registered_dragged_types)
            .field("drag_recognition_enabled", &self.drag_recognition_enabled)
            .field("needs_display", &self.needs_display)
            .finish()
    }
}

impl Default for VlcFileDragRecognisingView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcFileDragRecognisingView {
    /// Creates a new `VlcFileDragRecognisingView` and configures drag recognition.
    pub fn new() -> Self {
        let mut view = Self {
            drop_target: None,
            registered_dragged_types: Vec::new(),
            drag_recognition_enabled: false,
            needs_display: false,
        };
        view.setup_drag_recognition();
        view
    }

    /// Creates a new `VlcFileDragRecognisingView` bound to `drop_target`.
    pub fn with_drop_target(drop_target: Box<dyn VlcDragDropTarget>) -> Self {
        let mut view = Self::new();
        view.drop_target = Some(drop_target);
        view
    }

    /// Returns a shared reference to the configured [`VlcDragDropTarget`], if any.
    pub fn drop_target(&self) -> Option<&(dyn VlcDragDropTarget + 'static)> {
        self.drop_target.as_deref()
    }

    /// Returns a mutable reference to the configured [`VlcDragDropTarget`], if any.
    pub fn drop_target_mut(&mut self) -> Option<&mut (dyn VlcDragDropTarget + 'static)> {
        self.drop_target.as_deref_mut()
    }

    /// Assigns or clears the [`VlcDragDropTarget`] (`@property dropTarget`).
    pub fn set_drop_target(&mut self, drop_target: Option<Box<dyn VlcDragDropTarget>>) {
        self.drop_target = drop_target;
    }

    /// Registers the supported dragged pasteboard types on this view (`setupDragRecognition`).
    pub fn setup_drag_recognition(&mut self) {
        const SUPPORTED_TYPES: [&str; 5] = [
            VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
            PASTEBOARD_TYPE_URL,
            PASTEBOARD_TYPE_FILE_URL,
            PASTEBOARD_TYPE_STRING,
            NS_FILENAMES_PBOARD_TYPE,
        ];

        for &uti in &SUPPORTED_TYPES {
            if !self.registered_dragged_types.iter().any(|t| t == uti) {
                self.registered_dragged_types.push(uti.to_owned());
            }
        }
        self.drag_recognition_enabled = true;
    }

    /// Unregisters all dragged pasteboard types from this view.
    pub fn unregister_dragged_types(&mut self) {
        self.registered_dragged_types.clear();
        self.drag_recognition_enabled = false;
    }

    /// Returns the slice of currently registered pasteboard type identifiers.
    pub fn registered_dragged_types(&self) -> &[String] {
        &self.registered_dragged_types
    }

    /// Returns `true` if drag recognition has been configured and is currently active.
    pub fn is_drag_recognition_active(&self) -> bool {
        self.drag_recognition_enabled
    }

    /// Returns whether the view has been marked as needing display (`needsDisplay`).
    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Marks whether the view needs display (`setNeedsDisplay:`).
    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }

    /// Evaluates the source drag operation mask on drag entry (`draggingEntered:`).
    pub fn dragging_entered(&self, source_operation_mask: DragOperation) -> DragOperation {
        if !self.drag_recognition_enabled {
            return DragOperation::NONE;
        }
        if source_operation_mask.contains(DragOperation::COPY)
            || source_operation_mask.contains(DragOperation::GENERIC)
        {
            DragOperation::COPY
        } else {
            DragOperation::NONE
        }
    }

    /// Prepares the view to receive a drag operation (`prepareForDragOperation:`).
    pub fn prepare_for_drag_operation(&self) -> bool {
        self.drag_recognition_enabled
    }

    /// Performs the drop operation using the supplied drag pasteboard (`performDragOperation:`).
    pub fn perform_drag_operation(&mut self, pasteboard: Option<&Pasteboard>) -> bool {
        let Some(pb) = pasteboard else {
            return false;
        };

        self.needs_display = true;
        if let Some(target) = self.drop_target.as_deref_mut() {
            target.handle_pasteboard_from_drag_session(pb)
        } else {
            false
        }
    }

    /// Inspects `pasteboard` and determines whether it contains valid play-queue items
    /// (`+ handlePasteboardFromDragSessionAsPlayQueueItems:`).
    pub fn handle_pasteboard_from_drag_session_as_play_queue_items(
        pasteboard: &Pasteboard,
    ) -> bool {
        match Self::extract_play_queue_items(pasteboard) {
            Ok(items) => !items.is_empty(),
            Err(_) => false,
        }
    }

    /// Extracts resolved [`DroppedPlayQueueItem`] entries from `pasteboard` following the
    /// precedence order of VLC's macOS drag-and-drop handler:
    /// 1. `VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI` raw payloads
    /// 2. `PASTEBOARD_TYPE_FILE_URL` / `PASTEBOARD_TYPE_URL` / `PASTEBOARD_TYPE_STRING`
    /// 3. `NS_FILENAMES_PBOARD_TYPE` filename list
    pub fn extract_play_queue_items(
        pasteboard: &Pasteboard,
    ) -> VlcResult<Vec<DroppedPlayQueueItem>> {
        let mut media_items = Vec::new();
        for pboard_item in pasteboard.pasteboard_items() {
            if let Some(data) = pboard_item.data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI) {
                if !data.is_empty() {
                    media_items.push(DroppedPlayQueueItem::MediaLibraryPayload(data.to_vec()));
                }
            }
        }
        if !media_items.is_empty() {
            return Ok(media_items);
        }

        let mut url_items = Vec::new();
        for pboard_item in pasteboard.pasteboard_items() {
            let url_str = pboard_item
                .string_for_type(PASTEBOARD_TYPE_FILE_URL)
                .or_else(|| pboard_item.string_for_type(PASTEBOARD_TYPE_URL))
                .or_else(|| pboard_item.string_for_type(PASTEBOARD_TYPE_STRING));

            let Some(raw) = url_str else {
                continue;
            };
            if raw.is_empty() {
                continue;
            }

            if let Some(item) = classify_dropped_url_or_path(raw) {
                url_items.push(item);
            }
        }
        if !url_items.is_empty() {
            return Ok(url_items);
        }

        if let Some(filenames) = pasteboard.property_list_for_type(NS_FILENAMES_PBOARD_TYPE) {
            let paths: Vec<DroppedPlayQueueItem> = filenames
                .iter()
                .filter(|p| !p.is_empty())
                .map(|p| DroppedPlayQueueItem::FilePath(p.clone()))
                .collect();
            if !paths.is_empty() {
                return Ok(paths);
            }
        }

        Ok(Vec::new())
    }
}

fn classify_dropped_url_or_path(raw: &str) -> Option<DroppedPlayQueueItem> {
    if let Some(rest) = strip_prefix_ignore_ascii_case(raw, "file://") {
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        if path_part.is_empty() {
            return None;
        }
        let decoded = percent_decode(path_part);
        if decoded.is_empty() {
            None
        } else {
            Some(DroppedPlayQueueItem::FilePath(decoded))
        }
    } else if has_valid_uri_scheme(raw) {
        Some(DroppedPlayQueueItem::Mrl(raw.to_owned()))
    } else if raw.starts_with('/') {
        Some(DroppedPlayQueueItem::FilePath(raw.to_owned()))
    } else {
        None
    }
}

fn strip_prefix_ignore_ascii_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

fn has_valid_uri_scheme(input: &str) -> bool {
    let Some((scheme, rest)) = input.split_once("://") else {
        return false;
    };
    if scheme.is_empty() || rest.is_empty() {
        return false;
    }
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingTarget {
        calls: usize,
        accept: bool,
        last_item_count: usize,
    }

    impl VlcDragDropTarget for RecordingTarget {
        fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &Pasteboard) -> bool {
            self.calls += 1;
            self.last_item_count = pasteboard.pasteboard_items().len();
            self.accept
                && VlcFileDragRecognisingView::handle_pasteboard_from_drag_session_as_play_queue_items(
                    pasteboard,
                )
        }
    }

    #[test]
    fn setup_and_unregister_drag_recognition_tracks_expected_utis() {
        let mut view = VlcFileDragRecognisingView::new();
        assert!(view.is_drag_recognition_active());
        assert_eq!(view.registered_dragged_types().len(), 5);
        assert!(
            view.registered_dragged_types()
                .contains(&VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_owned())
        );
        assert!(
            view.registered_dragged_types()
                .contains(&NS_FILENAMES_PBOARD_TYPE.to_owned())
        );

        // Calling setup_drag_recognition again must remain idempotent.
        view.setup_drag_recognition();
        assert_eq!(view.registered_dragged_types().len(), 5);

        view.unregister_dragged_types();
        assert!(!view.is_drag_recognition_active());
        assert!(view.registered_dragged_types().is_empty());
        assert_eq!(view.dragging_entered(DragOperation::COPY), DragOperation::NONE);
        assert!(!view.prepare_for_drag_operation());
    }

    #[test]
    fn dragging_entered_accepts_copy_or_generic_and_rejects_others() {
        let view = VlcFileDragRecognisingView::new();
        assert_eq!(view.dragging_entered(DragOperation::COPY), DragOperation::COPY);
        assert_eq!(view.dragging_entered(DragOperation::GENERIC), DragOperation::COPY);
        assert_eq!(
            view.dragging_entered(DragOperation::MOVE | DragOperation::COPY),
            DragOperation::COPY
        );
        assert_eq!(view.dragging_entered(DragOperation::MOVE), DragOperation::NONE);
        assert_eq!(view.dragging_entered(DragOperation::LINK), DragOperation::NONE);
    }

    #[test]
    fn pasteboard_play_queue_extraction_respects_precedence_and_decodes_file_urls() {
        let mut pb = Pasteboard::new();
        let mut item = PasteboardItem::new();
        item.set_string(PASTEBOARD_TYPE_FILE_URL, "file:///Users/vlc/My%20Video.mp4");
        pb.add_item(item);

        let mut remote_item = PasteboardItem::new();
        remote_item.set_string(PASTEBOARD_TYPE_URL, "https://example.org/stream.m3u8");
        pb.add_item(remote_item);

        let extracted = VlcFileDragRecognisingView::extract_play_queue_items(&pb)
            .expect("extraction should succeed");
        assert_eq!(
            extracted,
            vec![
                DroppedPlayQueueItem::FilePath("/Users/vlc/My Video.mp4".to_owned()),
                DroppedPlayQueueItem::Mrl("https://example.org/stream.m3u8".to_owned()),
            ]
        );
        assert!(VlcFileDragRecognisingView::handle_pasteboard_from_drag_session_as_play_queue_items(&pb));

        // Media-library UTI items take precedence over URL items on the same pasteboard.
        let mut ml_item = PasteboardItem::new();
        ml_item.set_data(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        pb.add_item(ml_item);

        let ml_extracted = VlcFileDragRecognisingView::extract_play_queue_items(&pb)
            .expect("media library extraction should succeed");
        assert_eq!(
            ml_extracted,
            vec![DroppedPlayQueueItem::MediaLibraryPayload(vec![
                0xDE, 0xAD, 0xBE, 0xEF
            ])]
        );
    }

    #[test]
    fn perform_drag_operation_forwards_pasteboard_to_drop_target_and_sets_needs_display() {
        let target = RecordingTarget {
            calls: 0,
            accept: true,
            last_item_count: 0,
        };
        let mut view = VlcFileDragRecognisingView::with_drop_target(Box::new(target));

        assert!(!view.perform_drag_operation(None));
        assert!(!view.needs_display());

        let mut pb = Pasteboard::new();
        pb.set_property_list(
            NS_FILENAMES_PBOARD_TYPE,
            vec!["/tmp/sample.mkv".to_owned()],
        );

        assert!(view.perform_drag_operation(Some(&pb)));
        assert!(view.needs_display());

        view.set_drop_target(None);
        assert!(!view.perform_drag_operation(Some(&pb)));
    }

    #[test]
    fn drop_target_accessors_return_shared_and_mutable_references() {
        let mut view = VlcFileDragRecognisingView::new();
        assert!(view.drop_target().is_none());
        assert!(view.drop_target_mut().is_none());

        let target = RecordingTarget {
            calls: 0,
            accept: true,
            last_item_count: 0,
        };
        view.set_drop_target(Some(Box::new(target)));
        assert!(view.drop_target().is_some());

        let mut pb = Pasteboard::new();
        let mut item = PasteboardItem::new();
        item.set_string(PASTEBOARD_TYPE_URL, "https://example.org/video.mp4");
        pb.add_item(item);

        let handled = view
            .drop_target_mut()
            .expect("drop target should be present")
            .handle_pasteboard_from_drag_session(&pb);
        assert!(handled);

        view.set_drop_target(None);
        assert!(view.drop_target().is_none());
        assert!(view.drop_target_mut().is_none());
    }
}
