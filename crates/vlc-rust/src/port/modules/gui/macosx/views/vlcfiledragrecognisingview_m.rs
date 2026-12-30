//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCFileDragRecognisingView.m`
//! (and its companion protocol/interface in `VLCFileDragRecognisingView.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCFileDragRecognisingView.m` (~194 LOC)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (MediaStrike pure-Rust port)
//!
//! Provides macOS drag-and-drop recognition, pasteboard type registration,
//! drag operation negotiation, and conversion of dropped media-library items,
//! file URLs, stream MRLs, absolute paths, and legacy filename lists into
//! play-queue input metadata.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Uniform Type Identifier for dragged `VLCMediaLibraryMediaItem` records
/// (`VLCMediaLibraryMediaItemUTI` in `VLCLibraryDataTypes.m`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";

/// AppKit pasteboard type identifier for generic URLs (`NSPasteboardTypeURL`).
pub const NS_PASTEBOARD_TYPE_URL: &str = "public.url";

/// AppKit pasteboard type identifier for file URLs (`NSPasteboardTypeFileURL`).
pub const NS_PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// AppKit pasteboard type identifier for UTF-8 plain text (`NSPasteboardTypeString`).
pub const NS_PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// Legacy AppKit pasteboard type identifier for filename arrays (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

/// Ordered set of drag types registered by [`VlcFileDragRecognisingView::setup_drag_recognition`].
pub const REGISTERED_DRAG_TYPES: [&str; 5] = [
    VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
    NS_PASTEBOARD_TYPE_URL,
    NS_PASTEBOARD_TYPE_FILE_URL,
    NS_PASTEBOARD_TYPE_STRING,
    NS_FILENAMES_PBOARD_TYPE,
];

/// Position sentinel matching `[playQueueController addInputItem:... atPosition:-1 ...]`.
pub const PLAY_QUEUE_APPEND_POSITION: isize = -1;

/// Bitmask mirroring AppKit `NSDragOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DragOperation(pub u32);

impl DragOperation {
    pub const NONE: Self = Self(0);
    pub const COPY: Self = Self(1 << 0);
    pub const LINK: Self = Self(1 << 1);
    pub const GENERIC: Self = Self(1 << 2);
    pub const PRIVATE: Self = Self(1 << 3);
    pub const MOVE: Self = Self(1 << 4);
    pub const DELETE: Self = Self(1 << 5);

    /// Returns `true` if all bits in `flag` are set in `self`.
    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Combines two drag operation masks.
    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Geometry rectangle mirroring `NSRect` for `initWithFrame:`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Open-input descriptor mirroring `VLCOpenInputMetadata`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OpenInputMetadata {
    pub mrl_string: String,
    pub item_name: Option<String>,
    pub playback_options: Vec<String>,
}

impl OpenInputMetadata {
    /// Creates metadata directly from an MRL string.
    pub fn with_mrl(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
            item_name: None,
            playback_options: Vec::new(),
        }
    }

    /// Mirrors `+[VLCOpenInputMetadata inputMetaWithPath:]`, converting a local
    /// filesystem path into a `file://` MRL via [`path_to_file_uri`].
    pub fn from_path(path: &str) -> Option<Self> {
        Self::try_from_path(path).ok()
    }

    /// Fallible path-to-metadata constructor returning [`VlcError`] on invalid input.
    pub fn try_from_path(path: &str) -> VlcResult<Self> {
        let uri = path_to_file_uri(path)?;
        Ok(Self::with_mrl(uri))
    }
}

/// Media-library item representation mirroring `VLCMediaLibraryMediaItem`
/// as serialized onto `NSPasteboard` under [`VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub mrl: String,
    pub title: Option<String>,
}

impl MediaLibraryMediaItem {
    pub fn new(library_id: i64, mrl: impl Into<String>, title: Option<String>) -> Self {
        Self {
            library_id,
            mrl: mrl.into(),
            title,
        }
    }

    /// Serializes a slice of media items into a deterministic UTF-8 pasteboard payload.
    ///
    /// Format per line: `<library_id>\t<mrl>[\t<title>]\n`.
    pub fn encode_pasteboard_data(items: &[Self]) -> Vec<u8> {
        let mut out = String::new();
        for item in items {
            out.push_str(&item.library_id.to_string());
            out.push('\t');
            out.push_str(&item.mrl.replace(['\t', '\n', '\r'], " "));
            if let Some(title) = &item.title {
                out.push('\t');
                out.push_str(&title.replace(['\t', '\n', '\r'], " "));
            }
            out.push('\n');
        }
        out.into_bytes()
    }

    /// Mirrors `+[VLCMediaLibraryMediaItem mediaItemsFromPasteboardData:]`.
    pub fn decode_pasteboard_data(data: &[u8]) -> VlcResult<Vec<Self>> {
        if data.is_empty() {
            return Err(VlcError::InvalidArg(
                "empty media library pasteboard data".to_string(),
            ));
        }

        let text = std::str::from_utf8(data).map_err(|_| {
            VlcError::InvalidArg("media library pasteboard data is not valid UTF-8".to_string())
        })?;

        let mut items = Vec::new();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let id_str = parts.next().unwrap_or("");
            let mrl = parts.next().unwrap_or("").trim();
            let title = parts
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);

            let library_id = id_str.parse::<i64>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid library item id: {id_str:?}"))
            })?;

            if mrl.is_empty() {
                return Err(VlcError::InvalidArg(
                    "media library item missing MRL".to_string(),
                ));
            }

            items.push(Self::new(library_id, mrl, title));
        }

        if items.is_empty() {
            return Err(VlcError::NotFound(
                "no media items found in pasteboard data".to_string(),
            ));
        }

        Ok(items)
    }

    /// Convenience wrapper returning `Option<Vec<Self>>` like the Objective-C selector.
    pub fn media_items_from_pasteboard_data(data: &[u8]) -> Option<Vec<Self>> {
        Self::decode_pasteboard_data(data).ok()
    }
}

/// Single entry on a drag-and-drop pasteboard mirroring `NSPasteboardItem`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PasteboardItem {
    data_by_type: HashMap<String, Vec<u8>>,
    strings_by_type: HashMap<String, String>,
}

impl PasteboardItem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_data(&mut self, uti: impl Into<String>, data: Vec<u8>) {
        self.data_by_type.insert(uti.into(), data);
    }

    pub fn set_string(&mut self, uti: impl Into<String>, value: impl Into<String>) {
        self.strings_by_type.insert(uti.into(), value.into());
    }

    pub fn data_for_type(&self, uti: &str) -> Option<&[u8]> {
        self.data_by_type.get(uti).map(Vec::as_slice)
    }

    pub fn string_for_type(&self, uti: &str) -> Option<&str> {
        self.strings_by_type.get(uti).map(String::as_str)
    }
}

/// Pasteboard snapshot mirroring `NSPasteboard`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Pasteboard {
    items: Vec<PasteboardItem>,
    filenames: Option<Vec<String>>,
}

impl Pasteboard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_item(&mut self, item: PasteboardItem) {
        self.items.push(item);
    }

    pub fn set_filenames(&mut self, filenames: Vec<String>) {
        self.filenames = Some(filenames);
    }

    pub fn pasteboard_items(&self) -> &[PasteboardItem] {
        &self.items
    }

    pub fn filenames_property_list(&self) -> Option<&[String]> {
        self.filenames.as_deref()
    }
}

/// Drag session metadata mirroring `@protocol NSDraggingInfo`.
pub trait DraggingInfo {
    fn dragging_source_operation_mask(&self) -> DragOperation;
    fn dragging_pasteboard(&self) -> Option<&Pasteboard>;
}

/// Concrete [`DraggingInfo`] payload for drag-and-drop dispatch.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SimpleDraggingInfo {
    pub source_operation_mask: DragOperation,
    pub pasteboard: Option<Pasteboard>,
}

impl SimpleDraggingInfo {
    pub fn new(source_operation_mask: DragOperation, pasteboard: Option<Pasteboard>) -> Self {
        Self {
            source_operation_mask,
            pasteboard,
        }
    }
}

impl DraggingInfo for SimpleDraggingInfo {
    fn dragging_source_operation_mask(&self) -> DragOperation {
        self.source_operation_mask
    }

    fn dragging_pasteboard(&self) -> Option<&Pasteboard> {
        self.pasteboard.as_ref()
    }
}

/// Sink mirroring the play-queue controller calls used by
/// `+[VLCFileDragRecognisingView handlePasteboardFromDragSessionAsPlayQueueItems:]`.
pub trait PlayQueueSink {
    fn add_input_item(
        &mut self,
        media_item: &MediaLibraryMediaItem,
        position: isize,
        start_playback: bool,
    );

    fn add_play_queue_items(&mut self, items: &[OpenInputMetadata]);
}

/// Recorded single-item play-queue insertion.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QueuedInputItem {
    pub media_item: MediaLibraryMediaItem,
    pub position: isize,
    pub start_playback: bool,
}

/// Deterministic in-memory [`PlayQueueSink`] recording queued items.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayQueueRecorder {
    pub input_items: Vec<QueuedInputItem>,
    pub metadata_items: Vec<OpenInputMetadata>,
}

impl PlayQueueRecorder {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PlayQueueSink for PlayQueueRecorder {
    fn add_input_item(
        &mut self,
        media_item: &MediaLibraryMediaItem,
        position: isize,
        start_playback: bool,
    ) {
        self.input_items.push(QueuedInputItem {
            media_item: media_item.clone(),
            position,
            start_playback,
        });
    }

    fn add_play_queue_items(&mut self, items: &[OpenInputMetadata]) {
        self.metadata_items.extend(items.iter().cloned());
    }
}

/// Drop target protocol mirroring `@protocol VLCDragDropTarget`.
pub trait DragDropTarget {
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &Pasteboard) -> bool;
}

/// Default [`DragDropTarget`] implementation that forwards accepted drags to a
/// [`PlayQueueRecorder`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayQueueDropTarget {
    pub recorder: PlayQueueRecorder,
}

impl PlayQueueDropTarget {
    pub fn new() -> Self {
        Self::default()
    }
}

impl DragDropTarget for PlayQueueDropTarget {
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &Pasteboard) -> bool {
        VlcFileDragRecognisingView::<Self>::handle_pasteboard_from_drag_session_as_play_queue_items(
            pasteboard,
            &mut self.recorder,
        )
    }
}

/// Pure-Rust counterpart of `VLCFileDragRecognisingView : NSView`.
pub struct VlcFileDragRecognisingView<T: DragDropTarget> {
    drop_target: Option<T>,
    registered_dragged_types: Vec<String>,
    frame: ViewRect,
    needs_display: bool,
}

impl<T: DragDropTarget> fmt::Debug for VlcFileDragRecognisingView<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFileDragRecognisingView")
            .field("has_drop_target", &self.drop_target.is_some())
            .field("registered_dragged_types", &self.registered_dragged_types)
            .field("frame", &self.frame)
            .field("needs_display", &self.needs_display)
            .finish()
    }
}

impl<T: DragDropTarget> Default for VlcFileDragRecognisingView<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: DragDropTarget> Drop for VlcFileDragRecognisingView<T> {
    fn drop(&mut self) {
        self.unregister_dragged_types();
    }
}

impl<T: DragDropTarget> VlcFileDragRecognisingView<T> {
    /// Mirrors `-[VLCFileDragRecognisingView init]`.
    pub fn new() -> Self {
        let mut view = Self {
            drop_target: None,
            registered_dragged_types: Vec::new(),
            frame: ViewRect::default(),
            needs_display: false,
        };
        view.setup_drag_recognition();
        view
    }

    /// Mirrors `-[VLCFileDragRecognisingView initWithFrame:]`.
    pub fn with_frame(frame: ViewRect) -> Self {
        let mut view = Self {
            drop_target: None,
            registered_dragged_types: Vec::new(),
            frame,
            needs_display: false,
        };
        view.setup_drag_recognition();
        view
    }

    /// Mirrors `-[VLCFileDragRecognisingView awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.setup_drag_recognition();
    }

    /// Mirrors `-[VLCFileDragRecognisingView setupDragRecognition]`.
    pub fn setup_drag_recognition(&mut self) {
        self.registered_dragged_types = REGISTERED_DRAG_TYPES
            .iter()
            .map(|&uti| uti.to_string())
            .collect();
    }

    /// Mirrors `[self unregisterDraggedTypes]` in `dealloc`.
    pub fn unregister_dragged_types(&mut self) {
        self.registered_dragged_types.clear();
    }

    pub fn registered_dragged_types(&self) -> &[String] {
        &self.registered_dragged_types
    }

    pub fn frame(&self) -> ViewRect {
        self.frame
    }

    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }

    pub fn drop_target(&self) -> Option<&T> {
        self.drop_target.as_ref()
    }

    pub fn drop_target_mut(&mut self) -> Option<&mut T> {
        self.drop_target.as_mut()
    }

    pub fn set_drop_target(&mut self, drop_target: Option<T>) {
        self.drop_target = drop_target;
    }

    /// Mirrors `-[VLCFileDragRecognisingView draggingEntered:]`.
    pub fn dragging_entered(&self, sender: &dyn DraggingInfo) -> DragOperation {
        let source_mask = sender.dragging_source_operation_mask();
        if source_mask.contains(DragOperation::COPY) || source_mask.contains(DragOperation::GENERIC)
        {
            DragOperation::COPY
        } else {
            DragOperation::NONE
        }
    }

    /// Mirrors `-[VLCFileDragRecognisingView prepareForDragOperation:]`.
    pub fn prepare_for_drag_operation(&self, _sender: &dyn DraggingInfo) -> bool {
        true
    }

    /// Mirrors `-[VLCFileDragRecognisingView performDragOperation:]`.
    pub fn perform_drag_operation(&mut self, sender: &dyn DraggingInfo) -> bool {
        let Some(pasteboard) = sender.dragging_pasteboard() else {
            return false;
        };

        self.set_needs_display(true);
        if let Some(target) = self.drop_target.as_mut() {
            return target.handle_pasteboard_from_drag_session(pasteboard);
        }
        false
    }

    /// Mirrors `+[VLCFileDragRecognisingView handlePasteboardFromDragSessionAsPlayQueueItems:]`.
    ///
    /// Resolution order matches upstream:
    /// 1. `VLCMediaLibraryMediaItemUTI` binary records on pasteboard items.
    /// 2. `NSPasteboardTypeFileURL`, `NSPasteboardTypeURL`, or `NSPasteboardTypeString`
    ///    converted into `OpenInputMetadata` entries (`file://` paths, schemed URLs,
    ///    or absolute paths).
    /// 3. Legacy `NSFilenamesPboardType` filename list.
    pub fn handle_pasteboard_from_drag_session_as_play_queue_items(
        pasteboard: &Pasteboard,
        play_queue_controller: &mut dyn PlayQueueSink,
    ) -> bool {
        let mut all_media_items = Vec::new();
        for pboard_item in pasteboard.pasteboard_items() {
            let Some(item_data) = pboard_item.data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI) else {
                continue;
            };
            if let Some(items) = MediaLibraryMediaItem::media_items_from_pasteboard_data(item_data) {
                all_media_items.extend(items);
            }
        }

        if !all_media_items.is_empty() {
            for media_item in &all_media_items {
                play_queue_controller.add_input_item(
                    media_item,
                    PLAY_QUEUE_APPEND_POSITION,
                    false,
                );
            }
            return true;
        }

        let mut url_metadata_array = Vec::new();
        for pboard_item in pasteboard.pasteboard_items() {
            let Some(url_string) = pboard_item
                .string_for_type(NS_PASTEBOARD_TYPE_FILE_URL)
                .or_else(|| pboard_item.string_for_type(NS_PASTEBOARD_TYPE_URL))
                .or_else(|| pboard_item.string_for_type(NS_PASTEBOARD_TYPE_STRING))
                .filter(|s| !s.is_empty())
            else {
                continue;
            };

            let input_metadata = resolve_url_or_path_metadata(url_string);
            if let Some(meta) = input_metadata {
                url_metadata_array.push(meta);
            }
        }

        if !url_metadata_array.is_empty() {
            play_queue_controller.add_play_queue_items(&url_metadata_array);
            return true;
        }

        let Some(values) = pasteboard.filenames_property_list() else {
            return false;
        };
        if values.is_empty() {
            return false;
        }

        let mut metadata_array = Vec::with_capacity(values.len());
        for filepath in values {
            if let Some(input_metadata) = OpenInputMetadata::from_path(filepath) {
                metadata_array.push(input_metadata);
            }
        }

        play_queue_controller.add_play_queue_items(&metadata_array);
        true
    }
}

/// Resolves a pasteboard URL/string value following the three branches in
/// `handlePasteboardFromDragSessionAsPlayQueueItems:`:
/// 1. `file:` URL -> extract decoded filesystem path -> `OpenInputMetadata::from_path`
/// 2. Any other URL with a valid scheme -> `OpenInputMetadata::with_mrl`
/// 3. Absolute filesystem path -> `OpenInputMetadata::from_path`
fn resolve_url_or_path_metadata(url_string: &str) -> Option<OpenInputMetadata> {
    if let Some(path) = parse_file_url_path(url_string) {
        if !path.is_empty() {
            return OpenInputMetadata::from_path(&path);
        }
        return None;
    }

    if has_url_scheme(url_string) {
        return Some(OpenInputMetadata::with_mrl(url_string));
    }

    if is_absolute_path(url_string) {
        return OpenInputMetadata::from_path(url_string);
    }

    None
}

/// Converts a filesystem path into a `file://` MRL matching `vlc_path2uri(path, "file")`.
pub fn path_to_file_uri(path: &str) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_string()));
    }

    let normalized = path.replace('\\', "/");
    let mut uri = String::from("file://");

    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        // Drive-letter path (e.g. C:/media/file.mp4 -> file:///C:/media/file.mp4)
        uri.push('/');
    } else if !normalized.starts_with('/') {
        // Relative paths are prefixed with '/' to form a valid file URI authority/path boundary.
        uri.push('/');
    }

    for &b in normalized.as_bytes() {
        if is_uri_path_unreserved(b) {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(hex_upper(b >> 4));
            uri.push(hex_upper(b & 0x0F));
        }
    }

    Ok(uri)
}

fn is_uri_path_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':' | b'@')
}

fn hex_upper(nibble: u8) -> char {
    match nibble & 0x0F {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn parse_file_url_path(input: &str) -> Option<String> {
    let scheme_prefix = input.get(..5)?;
    if !scheme_prefix.eq_ignore_ascii_case("file:") {
        return None;
    }

    let rest = &input[5..];
    let raw_path = if let Some(after_slashes) = rest.strip_prefix("//") {
        if let Some(after_localhost) = after_slashes.strip_prefix("localhost") {
            if after_localhost.is_empty() || after_localhost.starts_with('/') {
                after_localhost
            } else {
                return None;
            }
        } else if after_slashes.starts_with('/') {
            after_slashes
        } else {
            // Non-localhost authority (e.g., file://server/share/path)
            let slash_idx = after_slashes.find('/')?;
            &after_slashes[slash_idx..]
        }
    } else if rest.starts_with('/') {
        rest
    } else {
        return None;
    };

    // Strip optional query/fragment if present in a malformed/extended file URL.
    let path_only = raw_path
        .split(['?', '#'])
        .next()
        .unwrap_or(raw_path);

    percent_decode(path_only)
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = from_hex(bytes[i + 1])?;
            let lo = from_hex(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Checks RFC 3986 scheme syntax (`ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":"`)
/// while avoiding false positives on Windows drive paths like `C:\foo`.
fn has_url_scheme(input: &str) -> bool {
    let Some(colon_idx) = input.find(':') else {
        return false;
    };
    if colon_idx == 0 {
        return false;
    }

    let scheme = &input[..colon_idx];
    // A single ASCII letter followed by `:\` or `:/` is a Windows drive path, not a URL scheme.
    if scheme.len() == 1
        && input
            .as_bytes()
            .get(2)
            .is_some_and(|&b| b == b'\\' || b == b'/')
    {
        return false;
    }

    let mut chars = scheme.bytes();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn is_absolute_path(path: &str) -> bool {
    if path.starts_with('/') || path.starts_with('~') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_registers_expected_types_and_negotiates_drag_operations() {
        let mut view: VlcFileDragRecognisingView<PlayQueueDropTarget> =
            VlcFileDragRecognisingView::with_frame(ViewRect::new(0.0, 0.0, 640.0, 480.0));

        assert_eq!(view.registered_dragged_types().len(), 5);
        assert_eq!(
            view.registered_dragged_types(),
            &[
                VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
                NS_PASTEBOARD_TYPE_URL,
                NS_PASTEBOARD_TYPE_FILE_URL,
                NS_PASTEBOARD_TYPE_STRING,
                NS_FILENAMES_PBOARD_TYPE,
            ]
        );

        let copy_info = SimpleDraggingInfo::new(DragOperation::COPY, None);
        assert_eq!(view.dragging_entered(&copy_info), DragOperation::COPY);
        assert!(view.prepare_for_drag_operation(&copy_info));

        let generic_info = SimpleDraggingInfo::new(DragOperation::GENERIC, None);
        assert_eq!(view.dragging_entered(&generic_info), DragOperation::COPY);

        let link_only = SimpleDraggingInfo::new(DragOperation::LINK, None);
        assert_eq!(view.dragging_entered(&link_only), DragOperation::NONE);

        view.unregister_dragged_types();
        assert!(view.registered_dragged_types().is_empty());
        view.awake_from_nib();
        assert_eq!(view.registered_dragged_types().len(), 5);
    }

    #[test]
    fn media_library_items_take_precedence_over_urls_and_filenames() {
        let items = vec![
            MediaLibraryMediaItem::new(42, "file:///Movies/demo.mkv", Some("Demo".to_string())),
            MediaLibraryMediaItem::new(99, "https://example.org/stream.m3u8", None),
        ];
        let encoded = MediaLibraryMediaItem::encode_pasteboard_data(&items);

        let mut pboard_item = PasteboardItem::new();
        pboard_item.set_data(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI, encoded);
        pboard_item.set_string(NS_PASTEBOARD_TYPE_URL, "https://ignored.example/video.mp4");

        let mut pasteboard = Pasteboard::new();
        pasteboard.add_item(pboard_item);
        pasteboard.set_filenames(vec!["/ignored/file.mp4".to_string()]);

        let mut view = VlcFileDragRecognisingView::new();
        view.set_drop_target(Some(PlayQueueDropTarget::new()));

        let drag_info = SimpleDraggingInfo::new(DragOperation::COPY, Some(pasteboard));
        assert!(view.perform_drag_operation(&drag_info));
        assert!(view.needs_display());

        let recorder = &view.drop_target().unwrap().recorder;
        assert_eq!(recorder.input_items.len(), 2);
        assert_eq!(recorder.input_items[0].media_item, items[0]);
        assert_eq!(
            recorder.input_items[0].position,
            PLAY_QUEUE_APPEND_POSITION
        );
        assert!(!recorder.input_items[0].start_playback);
        assert!(recorder.metadata_items.is_empty());
    }

    #[test]
    fn resolves_file_urls_schemed_urls_absolute_paths_and_ignores_plain_text() {
        let mut item_file_url = PasteboardItem::new();
        item_file_url.set_string(
            NS_PASTEBOARD_TYPE_FILE_URL,
            "file:///Users/vlc/My%20Video.mp4",
        );

        let mut item_stream_url = PasteboardItem::new();
        item_stream_url.set_string(NS_PASTEBOARD_TYPE_URL, "rtsp://127.0.0.1:8554/live");

        let mut item_abs_path = PasteboardItem::new();
        item_abs_path.set_string(NS_PASTEBOARD_TYPE_STRING, "/Volumes/Media/Clip #1.mkv");

        let mut item_plain_text = PasteboardItem::new();
        item_plain_text.set_string(NS_PASTEBOARD_TYPE_STRING, "not a url or path");

        let mut pasteboard = Pasteboard::new();
        pasteboard.add_item(item_file_url);
        pasteboard.add_item(item_stream_url);
        pasteboard.add_item(item_abs_path);
        pasteboard.add_item(item_plain_text);

        let mut recorder = PlayQueueRecorder::new();
        let handled = VlcFileDragRecognisingView::<PlayQueueDropTarget>::handle_pasteboard_from_drag_session_as_play_queue_items(
            &pasteboard,
            &mut recorder,
        );

        assert!(handled);
        assert_eq!(recorder.metadata_items.len(), 3);
        assert_eq!(
            recorder.metadata_items[0].mrl_string,
            "file:///Users/vlc/My%20Video.mp4"
        );
        assert_eq!(
            recorder.metadata_items[1].mrl_string,
            "rtsp://127.0.0.1:8554/live"
        );
        assert_eq!(
            recorder.metadata_items[2].mrl_string,
            "file:///Volumes/Media/Clip%20%231.mkv"
        );
    }

    #[test]
    fn falls_back_to_legacy_filenames_and_rejects_empty_pasteboard() {
        let mut pasteboard = Pasteboard::new();
        pasteboard.set_filenames(vec![
            "/tmp/track01.flac".to_string(),
            "/tmp/track 02.flac".to_string(),
        ]);

        let mut recorder = PlayQueueRecorder::new();
        let handled = VlcFileDragRecognisingView::<PlayQueueDropTarget>::handle_pasteboard_from_drag_session_as_play_queue_items(
            &pasteboard,
            &mut recorder,
        );
        assert!(handled);
        assert_eq!(recorder.metadata_items.len(), 2);
        assert_eq!(recorder.metadata_items[0].mrl_string, "file:///tmp/track01.flac");
        assert_eq!(
            recorder.metadata_items[1].mrl_string,
            "file:///tmp/track%2002.flac"
        );

        let empty_pb = Pasteboard::new();
        let mut empty_recorder = PlayQueueRecorder::new();
        assert!(!VlcFileDragRecognisingView::<PlayQueueDropTarget>::handle_pasteboard_from_drag_session_as_play_queue_items(
            &empty_pb,
            &mut empty_recorder,
        ));
    }
}
