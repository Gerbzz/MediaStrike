//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryCollectionViewDelegate.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Original author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Implements the macOS media library collection view delegate logic:
//! - Default item sizing and aspect ratio state (`dynamic_item_sizing`,
//!   `static_item_size`, `items_aspect_ratio`)
//! - Selection and deselection handling that expands, resets, or collapses
//!   inline detail sections on `LibraryCollectionViewFlowLayout`
//! - Dynamic grid item sizing (`size_for_item_at_index_path`) respecting
//!   optional per-section aspect ratios from `LibraryCollectionViewDataSource`
//! - Drag-and-drop pasteboard payload serialization (`VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI`
//!   and `NS_FILENAMES_PBOARD_TYPE`)

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// Uniform Type Identifier for archived `VLCMediaLibraryMediaItem` drag payloads.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";

/// Legacy AppKit pasteboard type for dragged filesystem paths (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

/// Default collection view item width (`VLCUIUnits.defaultMediaItemCollectionViewItemWidth`).
pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: f64 = 214.0;

/// Footer text height for collection view items (`VLCUIUnits.mediaItemCollectionViewItemFooterTextHeight`).
pub const MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: f64 =
    4.0 + 16.0 + 4.0 + 16.0 + 4.0;

/// Default media item collection view item size (`VLCUIUnits.defaultMediaItemCollectionViewItemSize`).
pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE: Size = Size {
    width: DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH,
    height: DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
        + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
};

/// Video thumbnail aspect ratio multiplier (`10.0 / 16.0`, `VLCUIUnits.videoItemCollectionViewImageViewAspectRatioMultiplier`).
pub const VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;

/// Minimum width for dynamically sized collection view items (`VLCUIUnits.dynamicCollectionViewItemMinimumWidth`).
pub const DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH: f64 = 150.0;

/// Maximum width for dynamically sized collection view items (`VLCUIUnits.dynamicCollectionViewItemMaximumWidth`).
pub const DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH: f64 = 200.0;

/// Minimum number of items per row (`VLCUIUnits.collectionViewMinItemsInRow`).
pub const COLLECTION_VIEW_MIN_ITEMS_IN_ROW: usize = 2;

/// Default collection view item spacing (`VLCUIUnits.collectionViewItemSpacing`).
pub const COLLECTION_VIEW_ITEM_SPACING: f64 = 16.0;

/// Default collection view section insets (`VLCUIUnits.collectionViewSectionInsets`).
pub const COLLECTION_VIEW_SECTION_INSETS: EdgeInsets = EdgeInsets {
    top: 16.0,
    left: 16.0,
    bottom: 16.0,
    right: 16.0,
};

/// Binary magic header for archived media library item drag payloads.
const ARCHIVE_MAGIC: &[u8; 4] = b"VMLI";
const ARCHIVE_VERSION: u32 = 1;

/// Two-dimensional floating-point size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Zero size (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Constructs a new `Size`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Constructs new `EdgeInsets`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Section/item index path (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Constructs a new `IndexPath`.
    pub const fn new(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Aspect ratio mode (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryCollectionViewItemAspectRatio {
    /// Square-artwork item with footer (`VLCLibraryCollectionViewItemAspectRatioDefaultItem`).
    #[default]
    DefaultItem = 0,
    /// 16:10 video thumbnail item with footer (`VLCLibraryCollectionViewItemAspectRatioVideoItem`).
    VideoItem = 1,
}

/// Mouse/keyboard drag initiation event (`NSEvent`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DragEvent {
    pub location: (f64, f64),
    pub modifier_flags: u64,
}

/// Media file descriptor (`VLCMediaLibraryFile`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryFile {
    pub mrl: String,
}

impl MediaLibraryFile {
    /// Creates a new `MediaLibraryFile` from an MRL string.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self { mrl: mrl.into() }
    }

    /// Resolves a `file://` MRL to a decoded local filesystem path, mirroring
    /// `[NSURL URLWithString:file.MRL]` followed by `url.isFileURL && url.path.length > 0`.
    pub fn file_url_path(&self) -> Option<String> {
        let (scheme, rest) = self.mrl.split_once("://")?;
        if !scheme.eq_ignore_ascii_case("file") {
            return None;
        }

        let path_with_qf = if rest.starts_with('/') {
            rest
        } else if let Some(after_localhost) = rest
            .strip_prefix("localhost")
            .filter(|s| s.starts_with('/'))
        {
            after_localhost
        } else if let Some(slash_idx) = rest.find('/') {
            &rest[slash_idx..]
        } else {
            return None;
        };

        let raw_path = path_with_qf
            .split(['?', '#'])
            .next()
            .unwrap_or(path_with_qf);
        let decoded = percent_decode(raw_path)?;
        if decoded.is_empty() {
            None
        } else {
            Some(decoded)
        }
    }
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
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Media item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration_ms: i64,
    pub files: Vec<MediaLibraryFile>,
}

impl MediaLibraryMediaItem {
    /// Creates a new `MediaLibraryMediaItem`.
    pub fn new(library_id: i64, title: impl Into<String>, files: Vec<MediaLibraryFile>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration_ms: 0,
            files,
        }
    }
}

/// Abstract media library item (`VLCMediaLibraryItemProtocol`).
pub trait LibraryItem {
    /// Iterates every underlying `MediaLibraryMediaItem` belonging to this item.
    fn iterate_media_items(&self, f: &mut dyn FnMut(&MediaLibraryMediaItem));
}

impl LibraryItem for MediaLibraryMediaItem {
    fn iterate_media_items(&self, f: &mut dyn FnMut(&MediaLibraryMediaItem)) {
        f(self);
    }
}

/// Group or album container implementing `LibraryItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryItemGroup {
    pub items: Vec<MediaLibraryMediaItem>,
}

impl LibraryItem for MediaLibraryItemGroup {
    fn iterate_media_items(&self, f: &mut dyn FnMut(&MediaLibraryMediaItem)) {
        for item in &self.items {
            f(item);
        }
    }
}

/// Flow layout contract (`VLCLibraryCollectionViewFlowLayout`).
pub trait CollectionViewFlowLayout {
    fn expand_detail_section_at_index(&mut self, index_path: IndexPath);
    fn collapse_detail_section_at_index(&mut self, index_path: IndexPath);
    fn reset_layout(&mut self);
    fn section_inset(&self) -> EdgeInsets;
    fn minimum_interitem_spacing(&self) -> f64;
}

/// Concrete `VLCLibraryCollectionViewFlowLayout` state model.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewFlowLayout {
    pub selected_index_path: Option<IndexPath>,
    pub section_inset: EdgeInsets,
    pub minimum_interitem_spacing: f64,
    pub collapsed_indices: Vec<IndexPath>,
    pub reset_count: usize,
}

impl Default for LibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            selected_index_path: None,
            section_inset: COLLECTION_VIEW_SECTION_INSETS,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            collapsed_indices: Vec::new(),
            reset_count: 0,
        }
    }
}

impl CollectionViewFlowLayout for LibraryCollectionViewFlowLayout {
    fn expand_detail_section_at_index(&mut self, index_path: IndexPath) {
        self.selected_index_path = Some(index_path);
    }

    fn collapse_detail_section_at_index(&mut self, index_path: IndexPath) {
        if self.selected_index_path == Some(index_path) {
            self.selected_index_path = None;
        }
        self.collapsed_indices.push(index_path);
    }

    fn reset_layout(&mut self) {
        self.selected_index_path = None;
        self.reset_count += 1;
    }

    fn section_inset(&self) -> EdgeInsets {
        self.section_inset
    }

    fn minimum_interitem_spacing(&self) -> f64 {
        self.minimum_interitem_spacing
    }
}

/// Data source contract (`VLCLibraryCollectionViewDataSource`).
pub trait LibraryCollectionViewDataSource {
    fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<&dyn LibraryItem>;

    /// Optional per-section aspect ratio (`-collectionView:aspectRatioForSection:`).
    fn aspect_ratio_for_section(
        &self,
        _section: usize,
    ) -> Option<LibraryCollectionViewItemAspectRatio> {
        None
    }
}

/// Pasteboard abstraction (`NSPasteboard`).
pub trait Pasteboard {
    fn declare_types(&mut self, types: &[&str]);
    fn set_property_list(&mut self, list: Vec<String>, pboard_type: &str);
    fn set_data(&mut self, data: Vec<u8>, pboard_type: &str);
}

/// In-memory `NSPasteboard` model for drag-and-drop operations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DragPasteboard {
    pub declared_types: Vec<String>,
    pub property_lists: HashMap<String, Vec<String>>,
    pub data_entries: HashMap<String, Vec<u8>>,
}

impl Pasteboard for DragPasteboard {
    fn declare_types(&mut self, types: &[&str]) {
        self.declared_types = types.iter().map(|t| (*t).to_string()).collect();
    }

    fn set_property_list(&mut self, list: Vec<String>, pboard_type: &str) {
        self.property_lists.insert(pboard_type.to_string(), list);
    }

    fn set_data(&mut self, data: Vec<u8>, pboard_type: &str) {
        self.data_entries.insert(pboard_type.to_string(), data);
    }
}

/// Collection view state passed into delegate callbacks (`NSCollectionView`).
pub struct CollectionView<'a> {
    pub bounds: Size,
    pub selection_index_paths: BTreeSet<IndexPath>,
    pub layout: Option<&'a mut dyn CollectionViewFlowLayout>,
    pub data_source: Option<&'a dyn LibraryCollectionViewDataSource>,
    /// User-defaults item count adjustment (`VLCLibraryCollectionViewItemAdjustmentKey`).
    pub item_adjustment: isize,
}

impl<'a> CollectionView<'a> {
    /// Creates a new `CollectionView` with the given bounds.
    pub fn new(bounds: Size) -> Self {
        Self {
            bounds,
            selection_index_paths: BTreeSet::new(),
            layout: None,
            data_source: None,
            item_adjustment: 0,
        }
    }
}

/// Serializes media library items into the drag payload format (mirroring
/// `[NSKeyedArchiver archivedDataWithRootObject:requiringSecureCoding:error:]`).
pub fn archive_media_items(items: &[&MediaLibraryMediaItem]) -> VlcResult<Vec<u8>> {
    let count = u32::try_from(items.len())
        .map_err(|_| VlcError::InvalidArg("too many media items to archive".into()))?;
    let mut buf = Vec::with_capacity(12 + items.len() * 32);
    buf.extend_from_slice(ARCHIVE_MAGIC);
    buf.extend_from_slice(&ARCHIVE_VERSION.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());

    for item in items {
        buf.extend_from_slice(&item.library_id.to_le_bytes());
        buf.extend_from_slice(&item.duration_ms.to_le_bytes());
        write_str(&mut buf, &item.title)?;
        let file_count = u32::try_from(item.files.len())
            .map_err(|_| VlcError::InvalidArg("too many files in media item".into()))?;
        buf.extend_from_slice(&file_count.to_le_bytes());
        for file in &item.files {
            write_str(&mut buf, &file.mrl)?;
        }
    }

    Ok(buf)
}

/// Deserializes media library items from a drag payload produced by `archive_media_items`.
pub fn unarchive_media_items(data: &[u8]) -> VlcResult<Vec<MediaLibraryMediaItem>> {
    let mut cursor = 0usize;
    let magic = read_bytes(data, &mut cursor, 4)?;
    if magic != ARCHIVE_MAGIC {
        return Err(VlcError::InvalidArg("invalid media item archive magic".into()));
    }
    let version = read_u32(data, &mut cursor)?;
    if version != ARCHIVE_VERSION {
        return Err(VlcError::Unsupported(format!(
            "unsupported media item archive version {version}"
        )));
    }
    let count = read_u32(data, &mut cursor)? as usize;
    let mut items = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let library_id = read_i64(data, &mut cursor)?;
        let duration_ms = read_i64(data, &mut cursor)?;
        let title = read_str(data, &mut cursor)?;
        let file_count = read_u32(data, &mut cursor)? as usize;
        let mut files = Vec::with_capacity(file_count.min(64));
        for _ in 0..file_count {
            let mrl = read_str(data, &mut cursor)?;
            files.push(MediaLibraryFile { mrl });
        }
        items.push(MediaLibraryMediaItem {
            library_id,
            title,
            duration_ms,
            files,
        });
    }
    Ok(items)
}

fn write_str(buf: &mut Vec<u8>, s: &str) -> VlcResult<()> {
    let len = u32::try_from(s.len())
        .map_err(|_| VlcError::InvalidArg("string exceeds u32 length".into()))?;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_bytes<'a>(data: &'a [u8], cursor: &mut usize, len: usize) -> VlcResult<&'a [u8]> {
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| VlcError::InvalidArg("archive offset overflow".into()))?;
    if end > data.len() {
        return Err(VlcError::InvalidArg("unexpected end of archive".into()));
    }
    let slice = &data[*cursor..end];
    *cursor = end;
    Ok(slice)
}

fn read_u32(data: &[u8], cursor: &mut usize) -> VlcResult<u32> {
    let bytes = read_bytes(data, cursor, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i64(data: &[u8], cursor: &mut usize) -> VlcResult<i64> {
    let bytes = read_bytes(data, cursor, 8)?;
    Ok(i64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn read_str(data: &[u8], cursor: &mut usize) -> VlcResult<String> {
    let len = read_u32(data, cursor)? as usize;
    let bytes = read_bytes(data, cursor, len)?;
    std::str::from_utf8(bytes)
        .map(|s| s.to_string())
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in archive".into()))
}

/// Computes dynamic collection view item sizing (`+[VLCUIUnits adjustedCollectionViewItemSizeForCollectionView:withLayout:withItemsAspectRatio:]`).
pub fn adjusted_collection_view_item_size(
    collection_view: &CollectionView<'_>,
    layout: &dyn CollectionViewFlowLayout,
    items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
) -> Size {
    let section_insets = layout.section_inset();
    let inter_item_spacing = layout.minimum_interitem_spacing();
    let available_width =
        collection_view.bounds.width - (section_insets.left + section_insets.right);

    let max_possible =
        (available_width / (DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH + inter_item_spacing)).floor();
    let min_possible = (available_width
        / (DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH + inter_item_spacing))
        .ceil()
        .min(max_possible);

    let mid_possible = ((min_possible + max_possible) / 2.0).round() as isize;
    let unclamped_num_items = mid_possible + collection_view.item_adjustment;
    let num_items_in_row =
        unclamped_num_items.max(COLLECTION_VIEW_MIN_ITEMS_IN_ROW as isize) as usize;

    let row_of_items_width = collection_view.bounds.width
        - (section_insets.left
            + section_insets.right
            + (inter_item_spacing * (num_items_in_row - 1) as f64)
            + 1.0);
    let item_width = (row_of_items_width / num_items_in_row as f64).max(1.0);
    let item_height = match items_aspect_ratio {
        LibraryCollectionViewItemAspectRatio::DefaultItem => {
            item_width + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
        }
        LibraryCollectionViewItemAspectRatio::VideoItem => {
            (item_width * VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER)
                + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
        }
    };

    Size::new(item_width, item_height)
}

/// Delegate for VLC library `NSCollectionView` instances (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewDelegate {
    pub dynamic_item_sizing: bool,
    pub static_item_size: Size,
    pub items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
    /// Optional policy override corresponding to subclassing
    /// `-collectionView:showsInlineDetailsForItemAtIndexPath:`.
    pub shows_inline_details_override: Option<fn(&CollectionView<'_>, IndexPath) -> bool>,
}

impl Default for LibraryCollectionViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryCollectionViewDelegate {
    /// Initializes a delegate with upstream defaults (`-[VLCLibraryCollectionViewDelegate init]`).
    pub fn new() -> Self {
        Self {
            dynamic_item_sizing: true,
            static_item_size: DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE,
            items_aspect_ratio: LibraryCollectionViewItemAspectRatio::DefaultItem,
            shows_inline_details_override: None,
        }
    }

    /// Handles item selection (`-collectionView:didSelectItemsAtIndexPaths:`).
    pub fn did_select_items_at_index_paths(
        &self,
        collection_view: &mut CollectionView<'_>,
        index_paths: &BTreeSet<IndexPath>,
    ) {
        let Some(&index_path) = index_paths.iter().next() else {
            return;
        };

        if collection_view.selection_index_paths.len() != 1 {
            return;
        }

        let show_details = self.shows_inline_details_for_item_at_index_path(collection_view, index_path);
        let Some(layout) = collection_view.layout.as_deref_mut() else {
            return;
        };

        if show_details {
            layout.expand_detail_section_at_index(index_path);
        } else {
            layout.reset_layout();
        }
    }

    /// Returns whether selecting `index_path` expands an inline detail section
    /// (`-collectionView:showsInlineDetailsForItemAtIndexPath:`).
    pub fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &CollectionView<'_>,
        index_path: IndexPath,
    ) -> bool {
        match self.shows_inline_details_override {
            Some(predicate) => predicate(collection_view, index_path),
            None => true,
        }
    }

    /// Handles item deselection (`-collectionView:didDeselectItemsAtIndexPaths:`).
    pub fn did_deselect_items_at_index_paths(
        &self,
        collection_view: &mut CollectionView<'_>,
        index_paths: &BTreeSet<IndexPath>,
    ) {
        if !collection_view.selection_index_paths.is_empty() {
            return;
        }

        let Some(layout) = collection_view.layout.as_deref_mut() else {
            return;
        };

        for &index_path in index_paths {
            layout.collapse_detail_section_at_index(index_path);
        }
    }

    /// Returns the size for the item at `index_path`
    /// (`-collectionView:layout:sizeForItemAtIndexPath:`).
    pub fn size_for_item_at_index_path(
        &self,
        collection_view: &CollectionView<'_>,
        collection_view_layout: Option<&dyn CollectionViewFlowLayout>,
        index_path: IndexPath,
    ) -> Size {
        if !self.dynamic_item_sizing {
            return self.static_item_size;
        }

        let Some(flow_layout) = collection_view_layout else {
            return Size::ZERO;
        };

        let mut aspect_ratio = self.items_aspect_ratio;
        if let Some(data_source) = collection_view.data_source
            && let Some(section_ratio) = data_source.aspect_ratio_for_section(index_path.section)
        {
            aspect_ratio = section_ratio;
        }

        adjusted_collection_view_item_size(collection_view, flow_layout, aspect_ratio)
    }

    /// Returns whether items at `index_paths` may be dragged
    /// (`-collectionView:canDragItemsAtIndexPaths:withEvent:`).
    pub fn can_drag_items_at_index_paths(
        &self,
        _collection_view: &CollectionView<'_>,
        _index_paths: &BTreeSet<IndexPath>,
        _event: &DragEvent,
    ) -> bool {
        true
    }

    /// Writes dragged media items and file paths onto `pasteboard`
    /// (`-collectionView:writeItemsAtIndexPaths:toPasteboard:`).
    pub fn write_items_at_index_paths_to_pasteboard(
        &self,
        collection_view: &CollectionView<'_>,
        index_paths: &BTreeSet<IndexPath>,
        pasteboard: &mut dyn Pasteboard,
    ) -> bool {
        let Some(vlc_data_source) = collection_view.data_source else {
            return false;
        };

        let count = index_paths.len();
        let mut encoded_library_items: Vec<MediaLibraryMediaItem> = Vec::with_capacity(count);
        let mut file_paths: Vec<String> = Vec::with_capacity(count);

        for &index_path in index_paths {
            let Some(library_item) = vlc_data_source.library_item_at_index_path(index_path) else {
                continue;
            };

            library_item.iterate_media_items(&mut |media_item| {
                encoded_library_items.push(media_item.clone());
                if let Some(file) = media_item.files.first()
                    && let Some(path) = file.file_url_path()
                {
                    file_paths.push(path);
                }
            });
        }

        let item_refs: Vec<&MediaLibraryMediaItem> = encoded_library_items.iter().collect();
        let Ok(data) = archive_media_items(&item_refs) else {
            return false;
        };

        pasteboard.declare_types(&[VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI, NS_FILENAMES_PBOARD_TYPE]);
        pasteboard.set_property_list(file_paths, NS_FILENAMES_PBOARD_TYPE);
        pasteboard.set_data(data, VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDataSource {
        items: HashMap<IndexPath, MediaLibraryItemGroup>,
        section_ratios: HashMap<usize, LibraryCollectionViewItemAspectRatio>,
    }

    impl LibraryCollectionViewDataSource for MockDataSource {
        fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<&dyn LibraryItem> {
            self.items.get(&index_path).map(|g| g as &dyn LibraryItem)
        }

        fn aspect_ratio_for_section(
            &self,
            section: usize,
        ) -> Option<LibraryCollectionViewItemAspectRatio> {
            self.section_ratios.get(&section).copied()
        }
    }

    #[test]
    fn default_init_and_selection_lifecycle() {
        let mut delegate = LibraryCollectionViewDelegate::new();
        assert!(delegate.dynamic_item_sizing);
        assert_eq!(
            delegate.static_item_size,
            DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE
        );
        assert_eq!(
            delegate.items_aspect_ratio,
            LibraryCollectionViewItemAspectRatio::DefaultItem
        );

        let mut layout = LibraryCollectionViewFlowLayout::default();
        let p0 = IndexPath::new(2, 0);
        let mut selected = BTreeSet::new();
        selected.insert(p0);

        {
            let mut cv = CollectionView::new(Size::new(900.0, 600.0));
            cv.selection_index_paths = selected.clone();
            cv.layout = Some(&mut layout);
            delegate.did_select_items_at_index_paths(&mut cv, &selected);
        }
        assert_eq!(layout.selected_index_path, Some(p0));

        // Multiple selections must not expand detail section.
        let p1 = IndexPath::new(3, 0);
        {
            let mut cv = CollectionView::new(Size::new(900.0, 600.0));
            cv.selection_index_paths.insert(p0);
            cv.selection_index_paths.insert(p1);
            cv.layout = Some(&mut layout);
            let mut single = BTreeSet::new();
            single.insert(p1);
            delegate.did_select_items_at_index_paths(&mut cv, &single);
        }
        assert_eq!(layout.selected_index_path, Some(p0));

        // Deselection collapses when selection becomes empty.
        {
            let mut cv = CollectionView::new(Size::new(900.0, 600.0));
            cv.layout = Some(&mut layout);
            delegate.did_deselect_items_at_index_paths(&mut cv, &selected);
        }
        assert_eq!(layout.selected_index_path, None);
        assert_eq!(layout.collapsed_indices, vec![p0]);

        // Override returning false resets layout on selection.
        fn hide_details(_: &CollectionView<'_>, _: IndexPath) -> bool {
            false
        }
        delegate.shows_inline_details_override = Some(hide_details);
        {
            let mut cv = CollectionView::new(Size::new(900.0, 600.0));
            cv.selection_index_paths = selected.clone();
            cv.layout = Some(&mut layout);
            delegate.did_select_items_at_index_paths(&mut cv, &selected);
        }
        assert_eq!(layout.reset_count, 1);
    }

    #[test]
    fn item_sizing_static_dynamic_and_section_aspect_ratio() {
        let mut delegate = LibraryCollectionViewDelegate::new();
        let layout = LibraryCollectionViewFlowLayout::default();

        let mut section_ratios = HashMap::new();
        section_ratios.insert(1, LibraryCollectionViewItemAspectRatio::VideoItem);
        let ds = MockDataSource {
            items: HashMap::new(),
            section_ratios,
        };

        let mut cv = CollectionView::new(Size::new(800.0, 600.0));
        cv.data_source = Some(&ds);

        let default_size =
            delegate.size_for_item_at_index_path(&cv, Some(&layout), IndexPath::new(0, 0));
        let video_size =
            delegate.size_for_item_at_index_path(&cv, Some(&layout), IndexPath::new(0, 1));
        assert!((default_size.width - video_size.width).abs() < 1e-9);
        assert!(default_size.height > video_size.height);
        assert!(
            (default_size.height
                - (default_size.width + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT))
                .abs()
                < 1e-9
        );

        // Nil layout returns NSZeroSize when dynamic sizing is enabled.
        assert_eq!(
            delegate.size_for_item_at_index_path(&cv, None, IndexPath::new(0, 0)),
            Size::ZERO
        );

        // Static sizing overrides dynamic calculation even when layout is None.
        delegate.dynamic_item_sizing = false;
        assert_eq!(
            delegate.size_for_item_at_index_path(&cv, None, IndexPath::new(0, 0)),
            DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE
        );
    }

    #[test]
    fn pasteboard_drag_archives_items_and_extracts_file_urls() {
        let delegate = LibraryCollectionViewDelegate::new();
        let mut items = HashMap::new();
        items.insert(
            IndexPath::new(0, 0),
            MediaLibraryItemGroup {
                items: vec![
                    MediaLibraryMediaItem::new(
                        101,
                        "Track One",
                        vec![MediaLibraryFile::new("file:///Users/vlc/Music/My%20Song.flac")],
                    ),
                    MediaLibraryMediaItem::new(
                        102,
                        "Remote Stream",
                        vec![MediaLibraryFile::new("https://example.org/stream.mp3")],
                    ),
                ],
            },
        );
        let ds = MockDataSource {
            items,
            section_ratios: HashMap::new(),
        };

        let mut cv = CollectionView::new(Size::new(640.0, 480.0));
        let mut index_paths = BTreeSet::new();
        index_paths.insert(IndexPath::new(0, 0));
        let mut pasteboard = DragPasteboard::default();

        // Missing data source returns false.
        assert!(!delegate.write_items_at_index_paths_to_pasteboard(
            &cv,
            &index_paths,
            &mut pasteboard
        ));

        cv.data_source = Some(&ds);
        assert!(delegate.can_drag_items_at_index_paths(&cv, &index_paths, &DragEvent::default()));
        assert!(delegate.write_items_at_index_paths_to_pasteboard(
            &cv,
            &index_paths,
            &mut pasteboard
        ));

        assert_eq!(
            pasteboard.declared_types,
            vec![
                VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_string(),
                NS_FILENAMES_PBOARD_TYPE.to_string()
            ]
        );
        assert_eq!(
            pasteboard.property_lists.get(NS_FILENAMES_PBOARD_TYPE),
            Some(&vec!["/Users/vlc/Music/My Song.flac".to_string()])
        );

        let raw = pasteboard
            .data_entries
            .get(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI)
            .expect("archived media items payload");
        let decoded = unarchive_media_items(raw).expect("valid media items archive");
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].library_id, 101);
        assert_eq!(decoded[1].title, "Remote Stream");
    }
}
