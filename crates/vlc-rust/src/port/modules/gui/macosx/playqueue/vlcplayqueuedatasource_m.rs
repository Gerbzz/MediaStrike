//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueDataSource.m`.
//!
//! Upstream source: `modules/gui/macosx/playqueue/VLCPlayQueueDataSource.m`
//! Upstream license: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//! Original copyright: (C) 2019 VLC authors and VideoLAN (Felix Paul Kühne).

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Cell identifier used by the macOS play queue `NSTableView`.
pub const VLC_PLAY_QUEUE_CELL_IDENTIFIER: &str = "VLCPlayQueueCellIdentifier";

/// Pasteboard UTI for dragged media library items (`VLCMediaLibraryMediaItemUTI`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "VLCMediaLibraryMediaItemUTI";

/// Pasteboard type for dragging an internal playlist item (`VLCPlaylistItemPasteboardType`).
pub const VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE: &str = "VLCPlaylistItemPasteboardType";

/// Standard pasteboard type for URLs (`NSPasteboardTypeURL`).
pub const PASTEBOARD_TYPE_URL: &str = "public.url";

/// Standard pasteboard type for file URLs (`NSPasteboardTypeFileURL`).
pub const PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Standard pasteboard type for UTF-8 strings (`NSPasteboardTypeString`).
pub const PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// Legacy Cocoa pasteboard type for filename arrays (`NSFilenamesPboardType`).
pub const PASTEBOARD_TYPE_FILENAMES: &str = "NSFilenamesPboardType";

/// Dragged pasteboard types registered on the play queue table view in
/// `-[VLCPlayQueueDataSource connectToPlayQueueController:]`.
pub const REGISTERED_DRAG_TYPES: [&str; 6] = [
    VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
    VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE,
    PASTEBOARD_TYPE_URL,
    PASTEBOARD_TYPE_FILE_URL,
    PASTEBOARD_TYPE_STRING,
    PASTEBOARD_TYPE_FILENAMES,
];

/// Default row height matching `VLCUIUnits.mediumTableViewRowHeight`.
pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;

/// Localized action title for swipe-to-remove row actions.
pub const REMOVE_FROM_PLAY_QUEUE_TITLE: &str = "Remove from Play Queue";

/// Mirrors AppKit `NSTableViewDropOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TableViewDropOperation {
    On,
    Above,
}

/// Mirrors AppKit `NSTableViewAnimationOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TableViewAnimationEffect {
    None,
    Fade,
    Gap,
    SlideUp,
    SlideDown,
    SlideLeft,
    SlideRight,
}

/// Mirrors AppKit `NSDragOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DragOperation {
    None,
    Copy,
}

/// Mirrors AppKit `NSTableRowActionEdge`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TableRowActionEdge {
    Leading,
    Trailing,
}

/// Mirrors AppKit `NSTableViewRowActionStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TableRowActionStyle {
    Regular,
    Destructive,
}

/// Deterministic ordered set of row or column indices, mirroring `NSIndexSet`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct IndexSet {
    indices: BTreeSet<usize>,
}

impl IndexSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_index(index: usize) -> Self {
        let mut indices = BTreeSet::new();
        indices.insert(index);
        Self { indices }
    }

    pub fn from_range(location: usize, length: usize) -> Self {
        let mut indices = BTreeSet::new();
        for idx in location..location.saturating_add(length) {
            indices.insert(idx);
        }
        Self { indices }
    }

    pub fn insert(&mut self, index: usize) {
        self.indices.insert(index);
    }

    pub fn len(&self) -> usize {
        self.indices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn first(&self) -> Option<usize> {
        self.indices.iter().next().copied()
    }

    pub fn contains(&self, index: usize) -> bool {
        self.indices.contains(&index)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.indices.iter().copied()
    }
}

/// Mirrors `VLCPlayQueueItem` exposed to the play queue data source.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueItem {
    pub unique_id: u64,
    pub input_item_id: u64,
    pub title: String,
    pub url: Option<String>,
    pub path: Option<String>,
    pub duration: VlcTick,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub artwork_url: Option<String>,
}

impl PlayQueueItem {
    pub fn new(unique_id: u64, title: impl Into<String>) -> Self {
        Self {
            unique_id,
            input_item_id: unique_id,
            title: title.into(),
            url: None,
            path: None,
            duration: VLC_TICK_INVALID,
            artist_name: None,
            album_name: None,
            artwork_url: None,
        }
    }
}

/// Mirrors `VLCMediaLibraryMediaItem` decoded from `VLCMediaLibraryMediaItemUTI` pasteboard payloads.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub input_item_id: u64,
    pub title: String,
    pub url: Option<String>,
    pub path: Option<String>,
    pub duration: VlcTick,
}

impl MediaLibraryMediaItem {
    pub fn new(library_id: i64, input_item_id: u64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            input_item_id,
            title: title.into(),
            url: None,
            path: None,
            duration: VLC_TICK_INVALID,
        }
    }

    /// Converts this library item into an insertable `PlayQueueItem` (`mediaItem.inputItem.vlcInputItem`).
    pub fn to_play_queue_item(&self, assigned_unique_id: u64) -> PlayQueueItem {
        PlayQueueItem {
            unique_id: assigned_unique_id,
            input_item_id: self.input_item_id,
            title: self.title.clone(),
            url: self.url.clone(),
            path: self.path.clone(),
            duration: self.duration,
            artist_name: None,
            album_name: None,
            artwork_url: None,
        }
    }

    /// Serializes a slice of media library items into a portable byte payload for pasteboard transfer.
    pub fn encode_pasteboard_data(items: &[Self]) -> Vec<u8> {
        let mut out = String::new();
        for item in items {
            let url = item.url.as_deref().unwrap_or("");
            let path = item.path.as_deref().unwrap_or("");
            let clean_title = item.title.replace(['\t', '\n', '\r'], " ");
            let clean_url = url.replace(['\t', '\n', '\r'], "");
            let clean_path = path.replace(['\t', '\n', '\r'], "");
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                item.library_id,
                item.input_item_id,
                item.duration,
                clean_title,
                clean_url,
                clean_path
            ));
        }
        out.into_bytes()
    }

    /// Mirrors `+[VLCMediaLibraryMediaItem mediaItemsFromPasteboardData:]`.
    pub fn from_pasteboard_data(data: &[u8]) -> Option<Vec<Self>> {
        let text = std::str::from_utf8(data).ok()?;
        let mut items = Vec::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 4 {
                return None;
            }
            let library_id = parts[0].parse::<i64>().ok()?;
            let input_item_id = parts[1].parse::<u64>().ok()?;
            let duration = parts[2].parse::<VlcTick>().ok()?;
            let title = parts[3].to_string();
            let url = parts
                .get(4)
                .copied()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let path = parts
                .get(5)
                .copied()
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            items.push(Self {
                library_id,
                input_item_id,
                title,
                url,
                path,
                duration,
            });
        }
        if items.is_empty() {
            None
        } else {
            Some(items)
        }
    }
}

/// Mirrors `NSPasteboardItem`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PasteboardItem {
    strings: HashMap<String, String>,
    data: HashMap<String, Vec<u8>>,
    media_items: Vec<MediaLibraryMediaItem>,
}

impl PasteboardItem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string(&mut self, value: impl Into<String>, pboard_type: impl Into<String>) {
        self.strings.insert(pboard_type.into(), value.into());
    }

    pub fn string_for_type(&self, pboard_type: &str) -> Option<&str> {
        self.strings.get(pboard_type).map(String::as_str)
    }

    pub fn set_data(&mut self, bytes: Vec<u8>, pboard_type: impl Into<String>) {
        self.data.insert(pboard_type.into(), bytes);
    }

    pub fn data_for_type(&self, pboard_type: &str) -> Option<&[u8]> {
        self.data.get(pboard_type).map(Vec::as_slice)
    }

    pub fn set_media_items(&mut self, items: Vec<MediaLibraryMediaItem>) {
        let encoded = MediaLibraryMediaItem::encode_pasteboard_data(&items);
        self.data
            .insert(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_string(), encoded);
        self.media_items = items;
    }

    pub fn media_items(&self) -> Option<Vec<MediaLibraryMediaItem>> {
        if !self.media_items.is_empty() {
            return Some(self.media_items.clone());
        }
        self.data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI)
            .and_then(MediaLibraryMediaItem::from_pasteboard_data)
    }
}

/// Mirrors `NSPasteboard` accessed during drag-and-drop sessions.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DraggingPasteboard {
    pub pasteboard_items: Vec<PasteboardItem>,
    strings: HashMap<String, String>,
    data: HashMap<String, Vec<u8>>,
    media_items: Vec<MediaLibraryMediaItem>,
    filenames: Vec<String>,
}

impl DraggingPasteboard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string(&mut self, value: impl Into<String>, pboard_type: impl Into<String>) {
        self.strings.insert(pboard_type.into(), value.into());
    }

    pub fn string_for_type(&self, pboard_type: &str) -> Option<&str> {
        if let Some(direct) = self.strings.get(pboard_type) {
            return Some(direct.as_str());
        }
        self.pasteboard_items
            .iter()
            .find_map(|item| item.string_for_type(pboard_type))
    }

    pub fn set_data(&mut self, bytes: Vec<u8>, pboard_type: impl Into<String>) {
        self.data.insert(pboard_type.into(), bytes);
    }

    pub fn data_for_type(&self, pboard_type: &str) -> Option<&[u8]> {
        self.data.get(pboard_type).map(Vec::as_slice)
    }

    pub fn set_media_items(&mut self, items: Vec<MediaLibraryMediaItem>) {
        let encoded = MediaLibraryMediaItem::encode_pasteboard_data(&items);
        self.data
            .insert(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_string(), encoded);
        self.media_items = items;
    }

    pub fn set_filenames(&mut self, filenames: Vec<String>) {
        self.filenames = filenames;
    }

    pub fn filenames(&self) -> &[String] {
        &self.filenames
    }

    pub fn direct_media_items(&self) -> Option<Vec<MediaLibraryMediaItem>> {
        if !self.media_items.is_empty() {
            return Some(self.media_items.clone());
        }
        self.data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI)
            .and_then(MediaLibraryMediaItem::from_pasteboard_data)
    }

    /// Extracts file paths or URLs for `+[VLCFileDragRecognisingView handlePasteboardFromDragSessionAsPlayQueueItems:]`.
    pub fn extract_dragged_media_locations(&self) -> Vec<String> {
        let mut locations = Vec::new();
        for path in &self.filenames {
            if !path.is_empty() {
                locations.push(path.clone());
            }
        }
        for ptype in [
            PASTEBOARD_TYPE_FILE_URL,
            PASTEBOARD_TYPE_URL,
            PASTEBOARD_TYPE_STRING,
        ] {
            if let Some(val) = self.strings.get(ptype) {
                if !val.trim().is_empty() {
                    locations.push(val.trim().to_string());
                }
            }
            for item in &self.pasteboard_items {
                if let Some(val) = item.string_for_type(ptype) {
                    if !val.trim().is_empty() {
                        locations.push(val.trim().to_string());
                    }
                }
            }
        }
        locations
    }
}

/// Mirrors `id<NSDraggingInfo>`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DraggingInfo {
    pub dragging_pasteboard: DraggingPasteboard,
}

impl DraggingInfo {
    pub fn new(dragging_pasteboard: DraggingPasteboard) -> Self {
        Self {
            dragging_pasteboard,
        }
    }
}

/// Mirrors `VLCPlayQueueTableCellView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlayQueueTableCellView {
    pub identifier: String,
    pub represented_play_queue_item: Option<PlayQueueItem>,
    pub represents_current_play_queue_item: bool,
}

/// Mirrors `NSTableViewRowAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableRowAction {
    pub style: TableRowActionStyle,
    pub title: String,
    pub row: usize,
}

/// Mirrors `VLCDragDropView` outlet state.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DragDropViewState {
    pub hidden: bool,
}

/// Mirrors `NSTextField *counterTextField` outlet state.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CounterTextFieldState {
    pub integer_value: isize,
}

/// Mirrors `NSTableView` state driven by `VLCPlayQueueDataSource`.
#[derive(Debug, Clone)]
pub struct TableViewState {
    pub row_height: f64,
    pub registered_dragged_types: Vec<String>,
    pub selected_row: isize,
    pub number_of_rows: usize,
    pub drop_row: Option<(isize, TableViewDropOperation)>,
    pub last_scrolled_row: Option<usize>,
    pub reload_count: usize,
    pub last_inserted_rows: Option<(IndexSet, TableViewAnimationEffect)>,
    pub last_reloaded_rows: Option<(IndexSet, IndexSet)>,
    pub cell_pool: Vec<PlayQueueTableCellView>,
    pub nib_load_available: bool,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self {
            row_height: 0.0,
            registered_dragged_types: Vec::new(),
            selected_row: -1,
            number_of_rows: 0,
            drop_row: None,
            last_scrolled_row: None,
            reload_count: 0,
            last_inserted_rows: None,
            last_reloaded_rows: None,
            cell_pool: Vec::new(),
            nib_load_available: true,
        }
    }
}

impl TableViewState {
    pub fn register_for_dragged_types(&mut self, types: &[&str]) {
        self.registered_dragged_types = types.iter().map(|&t| t.to_string()).collect();
    }

    pub fn make_view_with_identifier(&mut self, identifier: &str) -> Option<PlayQueueTableCellView> {
        let pos = self
            .cell_pool
            .iter()
            .position(|cell| cell.identifier == identifier)?;
        Some(self.cell_pool.remove(pos))
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn insert_rows_at_indexes(
        &mut self,
        indexes: IndexSet,
        animation: TableViewAnimationEffect,
    ) {
        self.last_inserted_rows = Some((indexes, animation));
    }

    pub fn reload_data_for_row_indexes(&mut self, row_indexes: IndexSet, column_indexes: IndexSet) {
        self.last_reloaded_rows = Some((row_indexes, column_indexes));
    }

    pub fn set_drop_row(&mut self, row: isize, drop_operation: TableViewDropOperation) {
        self.drop_row = Some((row, drop_operation));
    }

    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.last_scrolled_row = Some(row);
    }
}

/// Mirrors `VLCPlayQueueModel`.
#[derive(Debug, Clone, Default)]
pub struct PlayQueueModel {
    items: Vec<PlayQueueItem>,
}

impl PlayQueueModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn number_of_play_queue_items(&self) -> usize {
        self.items.len()
    }

    pub fn play_queue_items(&self) -> &[PlayQueueItem] {
        &self.items
    }

    pub fn drop_existing_data(&mut self) {
        self.items.clear();
    }

    pub fn play_queue_item_at_index(&self, index: isize) -> Option<&PlayQueueItem> {
        if index < 0 {
            return None;
        }
        self.items.get(index as usize)
    }

    pub fn add_items(&mut self, items: Vec<PlayQueueItem>) {
        self.items.extend(items);
    }

    pub fn add_items_at_index(&mut self, items: Vec<PlayQueueItem>, index: usize) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} exceeds play queue length {}",
                self.items.len()
            )));
        }
        let mut insert_pos = index;
        for item in items {
            self.items.insert(insert_pos, item);
            insert_pos += 1;
        }
        Ok(())
    }

    pub fn move_item_at_index(&mut self, index: usize, target: usize) -> VlcResult<()> {
        if index >= self.items.len() || target >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "move indices ({index} -> {target}) out of bounds for length {}",
                self.items.len()
            )));
        }
        let item = self.items.remove(index);
        self.items.insert(target, item);
        Ok(())
    }

    pub fn remove_items_in_range(&mut self, start: usize, count: usize) -> VlcResult<()> {
        let end = start.saturating_add(count);
        if end > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove range {start}..{end} out of bounds for length {}",
                self.items.len()
            )));
        }
        self.items.drain(start..end);
        Ok(())
    }

    pub fn replace_item_at_index(&mut self, index: usize, new_item: PlayQueueItem) -> VlcResult<()> {
        let len = self.items.len();
        let slot = self.items.get_mut(index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "replace index {index} out of bounds for length {len}"
            ))
        })?;
        *slot = new_item;
        Ok(())
    }
}

/// Mirrors `VLCPlayQueueController` operations invoked by `VLCPlayQueueDataSource`.
#[derive(Debug, Clone)]
pub struct PlayQueueController {
    pub play_queue_model: PlayQueueModel,
    /// Current play queue index (`None` corresponds to `(size_t)-1` / `usize::MAX` in ObjC).
    pub current_play_queue_index: Option<usize>,
    pub data_source_connected: bool,
    next_unique_id: u64,
}

impl Default for PlayQueueController {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayQueueController {
    pub fn new() -> Self {
        Self {
            play_queue_model: PlayQueueModel::new(),
            current_play_queue_index: None,
            data_source_connected: false,
            next_unique_id: 1,
        }
    }

    /// Returns `(size_t)-1` (`usize::MAX`) when there is no current play queue item,
    /// matching `VLCPlayQueueController.currentPlayQueueIndex`.
    pub fn current_play_queue_index_raw(&self) -> usize {
        self.current_play_queue_index.unwrap_or(usize::MAX)
    }

    pub fn allocate_unique_id(&mut self) -> u64 {
        let id = self.next_unique_id;
        self.next_unique_id = self.next_unique_id.saturating_add(1);
        id
    }

    pub fn move_item_with_id(&mut self, unique_id: i64, position: isize) -> VlcResult<()> {
        if unique_id < 0 {
            return Err(VlcError::NotFound(format!(
                "negative uniqueID {unique_id} does not match any play queue item"
            )));
        }
        let target_id = unique_id as u64;
        let len = self.play_queue_model.number_of_play_queue_items();
        let src_index = self
            .play_queue_model
            .play_queue_items()
            .iter()
            .position(|item| item.unique_id == target_id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("play queue item with uniqueID {target_id} not found"))
            })?;

        let raw_pos = if position < 0 {
            len
        } else {
            (position as usize).min(len)
        };
        let target_index = if raw_pos > src_index {
            raw_pos.saturating_sub(1).min(len.saturating_sub(1))
        } else {
            raw_pos.min(len.saturating_sub(1))
        };

        self.play_queue_model
            .move_item_at_index(src_index, target_index)?;

        if let Some(cur) = self.current_play_queue_index {
            self.current_play_queue_index = Some(if cur == src_index {
                target_index
            } else if src_index < cur && cur <= target_index {
                cur - 1
            } else if target_index <= cur && cur < src_index {
                cur + 1
            } else {
                cur
            });
        }

        Ok(())
    }

    pub fn add_input_item(
        &mut self,
        mut item: PlayQueueItem,
        position: usize,
        start_playback: bool,
    ) -> VlcResult<()> {
        if item.unique_id == 0 {
            item.unique_id = self.allocate_unique_id();
        } else if item.unique_id >= self.next_unique_id {
            self.next_unique_id = item.unique_id.saturating_add(1);
        }

        let insertion_index = position.min(self.play_queue_model.number_of_play_queue_items());
        self.play_queue_model
            .add_items_at_index(vec![item], insertion_index)?;

        if start_playback {
            self.current_play_queue_index = Some(insertion_index);
        } else if let Some(cur) = self.current_play_queue_index {
            if insertion_index <= cur {
                self.current_play_queue_index = Some(cur + 1);
            }
        }

        Ok(())
    }

    pub fn remove_items_at_indexes(&mut self, indexes: &IndexSet) {
        if indexes.is_empty() {
            return;
        }
        let mut to_remove: Vec<usize> = indexes
            .iter()
            .filter(|&idx| idx < self.play_queue_model.number_of_play_queue_items())
            .collect();
        to_remove.sort_unstable();
        to_remove.dedup();

        // Remove in descending order to keep earlier indices valid.
        for idx in to_remove.into_iter().rev() {
            let _ = self.play_queue_model.remove_items_in_range(idx, 1);
            if let Some(cur) = self.current_play_queue_index {
                if cur == idx {
                    self.current_play_queue_index = None;
                } else if idx < cur {
                    self.current_play_queue_index = Some(cur - 1);
                }
            }
        }
    }
}

/// Parses an Objective-C `-[NSString integerValue]` decimal prefix.
fn parse_objc_integer_value(s: &str) -> i64 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }
    let mut chars = trimmed.char_indices();
    let mut end = 0usize;
    let mut saw_digit = false;

    if let Some((idx, ch)) = chars.next() {
        if ch == '+' || ch == '-' {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            saw_digit = true;
            end = idx + ch.len_utf8();
        } else {
            return 0;
        }
    }

    for (idx, ch) in chars {
        if ch.is_ascii_digit() {
            saw_digit = true;
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if !saw_digit {
        return 0;
    }

    trimmed[..end].parse::<i64>().unwrap_or(0)
}

/// Fallback handler corresponding to
/// `+[VLCFileDragRecognisingView handlePasteboardFromDragSessionAsPlayQueueItems:]`.
fn handle_pasteboard_from_drag_session_as_play_queue_items(
    pasteboard: &DraggingPasteboard,
    controller: &mut PlayQueueController,
) -> bool {
    let locations = pasteboard.extract_dragged_media_locations();
    if locations.is_empty() {
        return false;
    }
    for loc in locations {
        let id = controller.allocate_unique_id();
        let title = loc
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&loc)
            .to_string();
        let mut item = PlayQueueItem::new(id, title);
        if loc.contains("://") {
            item.url = Some(loc);
        } else {
            item.path = Some(loc);
        }
        let pos = controller.play_queue_model.number_of_play_queue_items();
        let _ = controller.add_input_item(item, pos, false);
    }
    true
}

/// Pure-Rust port of `VLCPlayQueueDataSource` (`NSTableViewDataSource`, `NSTableViewDelegate`).
#[derive(Debug, Default)]
pub struct VlcPlayQueueDataSource {
    pub table_view: TableViewState,
    pub drag_drop_view: DragDropViewState,
    pub counter_text_field: CounterTextFieldState,
    pub error_log: Vec<String>,
    controller: Option<Arc<Mutex<PlayQueueController>>>,
}

impl VlcPlayQueueDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCPlayQueueDataSource connectToPlayQueueController:]`.
    pub fn connect_to_play_queue_controller(
        &mut self,
        play_queue_controller: Arc<Mutex<PlayQueueController>>,
    ) {
        if let Ok(mut ctrl) = play_queue_controller.lock() {
            ctrl.data_source_connected = true;
        }
        self.controller = Some(play_queue_controller);
        self.table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;
        self.table_view
            .register_for_dragged_types(&REGISTERED_DRAG_TYPES);
        self.play_queue_updated();
    }

    /// Mirrors `@property (readonly) NSInteger selectedRow`.
    pub fn selected_row(&self) -> isize {
        self.table_view.selected_row
    }

    /// Mirrors `-[VLCPlayQueueDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.with_controller(|ctrl| ctrl.play_queue_model.number_of_play_queue_items())
            .unwrap_or(0)
    }

    /// Mirrors `-[VLCPlayQueueDataSource tableView:viewForTableColumn:row:]`.
    pub fn table_view_view_for_table_column_row(
        &mut self,
        _table_column: Option<&str>,
        row: isize,
    ) -> Option<PlayQueueTableCellView> {
        let mut cell_view = match self
            .table_view
            .make_view_with_identifier(VLC_PLAY_QUEUE_CELL_IDENTIFIER)
        {
            Some(reused) => reused,
            None => {
                if !self.table_view.nib_load_available {
                    self.error_log
                        .push("Failed to load nib file to show playlist items".to_string());
                    return None;
                }
                PlayQueueTableCellView {
                    identifier: VLC_PLAY_QUEUE_CELL_IDENTIFIER.to_string(),
                    represented_play_queue_item: None,
                    represents_current_play_queue_item: false,
                }
            }
        };

        let fetched = self.with_controller(|ctrl| {
            let item = ctrl.play_queue_model.play_queue_item_at_index(row).cloned();
            let current_raw = ctrl.current_play_queue_index_raw();
            (item, current_raw)
        });

        let (item, current_raw) = match fetched {
            Some((Some(item), current_raw)) => (item, current_raw),
            _ => {
                self.error_log
                    .push("playlist model did not return an item for representation".to_string());
                return Some(cell_view);
            }
        };

        cell_view.represented_play_queue_item = Some(item);
        cell_view.represents_current_play_queue_item =
            row >= 0 && current_raw == (row as usize);

        Some(cell_view)
    }

    /// Mirrors `-[VLCPlayQueueDataSource updateItemCount]`.
    pub fn update_item_count(&mut self) {
        let count = self.number_of_rows_in_table_view();
        self.drag_drop_view.hidden = count > 0;
        self.counter_text_field.integer_value = count as isize;
    }

    /// Mirrors `-[VLCPlayQueueDataSource playQueueUpdated]`.
    pub fn play_queue_updated(&mut self) {
        self.update_item_count();
        self.table_view.number_of_rows = self.number_of_rows_in_table_view();
        self.table_view.reload_data();
    }

    /// Mirrors `-[VLCPlayQueueDataSource playQueueItemsInsertedAtIndex:count:]`.
    pub fn play_queue_items_inserted_at_index(
        &mut self,
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        self.update_item_count();

        if count == 0 {
            return Ok(());
        }

        let number_of_items = self.number_of_rows_in_table_view();
        if count > number_of_items || index > number_of_items - count {
            return Err(VlcError::InvalidArg(
                "Inserted play queue rows must be within the model bounds".to_string(),
            ));
        }

        self.table_view.number_of_rows = number_of_items;
        let indexes = IndexSet::from_range(index, count);
        self.table_view
            .insert_rows_at_indexes(indexes, TableViewAnimationEffect::None);
        Ok(())
    }

    /// Mirrors `-[VLCPlayQueueDataSource playQueueItemsUpdatedAtIndex:count:]`.
    pub fn play_queue_items_updated_at_index(
        &mut self,
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }

        let number_of_items = self.number_of_rows_in_table_view();
        if count > number_of_items || index > number_of_items - count {
            return Err(VlcError::InvalidArg(
                "Updated play queue rows must be within the model bounds".to_string(),
            ));
        }

        let indexes = IndexSet::from_range(index, count);
        self.table_view
            .reload_data_for_row_indexes(indexes, IndexSet::from_index(0));
        Ok(())
    }

    /// Mirrors `-[VLCPlayQueueDataSource tableView:pasteboardWriterForRow:]`.
    pub fn table_view_pasteboard_writer_for_row(&self, row: isize) -> Option<PasteboardItem> {
        let item = self.with_controller(|ctrl| {
            ctrl.play_queue_model.play_queue_item_at_index(row).cloned()
        })??;

        let mut pboard_item = PasteboardItem::new();
        pboard_item.set_string(
            item.unique_id.to_string(),
            VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE,
        );
        Some(pboard_item)
    }

    /// Mirrors `-[VLCPlayQueueDataSource tableView:validateDrop:proposedRow:proposedDropOperation:]`.
    pub fn table_view_validate_drop(
        &mut self,
        _info: &DraggingInfo,
        mut row: isize,
        mut drop_operation: TableViewDropOperation,
    ) -> DragOperation {
        // Make drops at the end of the table go to the end.
        if row == -1 {
            row = self.table_view.number_of_rows as isize;
            drop_operation = TableViewDropOperation::Above;
            self.table_view.set_drop_row(row, drop_operation);
        }

        // We don't ever want to drop onto a row, only between rows.
        if drop_operation == TableViewDropOperation::On {
            self.table_view
                .set_drop_row(row + 1, TableViewDropOperation::Above);
        }

        DragOperation::Copy
    }

    /// Mirrors `-[VLCPlayQueueDataSource tableView:acceptDrop:row:dropOperation:]`.
    pub fn table_view_accept_drop(
        &mut self,
        info: &DraggingInfo,
        row: isize,
        _drop_operation: TableViewDropOperation,
    ) -> bool {
        if let Some(encoded_id) = info
            .dragging_pasteboard
            .string_for_type(VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE)
        {
            let unique_id = parse_objc_integer_value(encoded_id);
            let moved = self
                .with_controller_mut(|ctrl| ctrl.move_item_with_id(unique_id, row).is_ok())
                .unwrap_or(false);
            if moved {
                self.play_queue_updated();
            }
            return true;
        }

        // Collect library media items from all pasteboard items.
        // Table view drags create one NSPasteboardItem per selected row, so we
        // must iterate all of them to capture every dragged item.
        let mut all_media_items: Vec<MediaLibraryMediaItem> = Vec::new();
        for pboard_item in &info.dragging_pasteboard.pasteboard_items {
            if let Some(items) = pboard_item.media_items() {
                all_media_items.extend(items);
            }
        }

        // Collection view drags write a single aggregated payload directly on the
        // dragging pasteboard instead of creating one NSPasteboardItem per item.
        if all_media_items.is_empty() {
            if let Some(items) = info.dragging_pasteboard.direct_media_items() {
                all_media_items.extend(items);
            }
        }

        if !all_media_items.is_empty() {
            let mut insertion_index = if row < 0 { 0 } else { row as usize };
            let added = self
                .with_controller_mut(|ctrl| {
                    for media_item in &all_media_items {
                        let uid = ctrl.allocate_unique_id();
                        let pq_item = media_item.to_play_queue_item(uid);
                        let _ = ctrl.add_input_item(pq_item, insertion_index, false);
                        insertion_index += 1;
                    }
                    true
                })
                .unwrap_or(false);
            if added {
                self.play_queue_updated();
            }
            return true;
        }

        let handled = self
            .with_controller_mut(|ctrl| {
                handle_pasteboard_from_drag_session_as_play_queue_items(
                    &info.dragging_pasteboard,
                    ctrl,
                )
            })
            .unwrap_or(false);
        if handled {
            self.play_queue_updated();
        }
        handled
    }

    /// Mirrors `-[VLCPlayQueueDataSource tableView:rowActionsForRow:edge:]`.
    pub fn table_view_row_actions_for_row_edge(
        &self,
        row: isize,
        edge: TableRowActionEdge,
    ) -> Vec<TableRowAction> {
        if edge != TableRowActionEdge::Trailing {
            return Vec::new();
        }

        let has_item = self
            .with_controller(|ctrl| ctrl.play_queue_model.play_queue_item_at_index(row).is_some())
            .unwrap_or(false);

        if !has_item {
            return Vec::new();
        }

        vec![TableRowAction {
            style: TableRowActionStyle::Destructive,
            title: REMOVE_FROM_PLAY_QUEUE_TITLE.to_string(),
            row: row as usize,
        }]
    }

    /// Executes the block handler created by `tableView:rowActionsForRow:edge:`.
    pub fn execute_row_action(&mut self, action: &TableRowAction) {
        let indices = IndexSet::from_index(action.row);
        self.with_controller_mut(|ctrl| {
            ctrl.remove_items_at_indexes(&indices);
        });
        self.play_queue_updated();
    }

    /// Mirrors `-[VLCPlayQueueDataSource scrollToCurrentPlayQueueItem]`.
    pub fn scroll_to_current_play_queue_item(&mut self) {
        if let Some(current_row) = self.with_controller(|ctrl| ctrl.current_play_queue_index_raw())
        {
            self.table_view.scroll_row_to_visible(current_row);
        }
    }

    fn with_controller<R>(&self, f: impl FnOnce(&PlayQueueController) -> R) -> Option<R> {
        let arc = self.controller.as_ref()?;
        let guard = arc.lock().ok()?;
        Some(f(&guard))
    }

    fn with_controller_mut<R>(&self, f: impl FnOnce(&mut PlayQueueController) -> R) -> Option<R> {
        let arc = self.controller.as_ref()?;
        let mut guard = arc.lock().ok()?;
        Some(f(&mut guard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_connected_data_source(
        titles: &[&str],
        current_idx: Option<usize>,
    ) -> (VlcPlayQueueDataSource, Arc<Mutex<PlayQueueController>>) {
        let mut ctrl = PlayQueueController::new();
        for title in titles {
            let id = ctrl.allocate_unique_id();
            let _ = ctrl.add_input_item(PlayQueueItem::new(id, *title), usize::MAX, false);
        }
        ctrl.current_play_queue_index = current_idx;
        let shared = Arc::new(Mutex::new(ctrl));
        let mut ds = VlcPlayQueueDataSource::new();
        ds.connect_to_play_queue_controller(Arc::clone(&shared));
        (ds, shared)
    }

    #[test]
    fn connect_and_cell_rendering_track_current_item_and_counts() {
        let (mut ds, shared) = make_connected_data_source(&["Track A", "Track B"], Some(1));

        assert!(shared.lock().unwrap().data_source_connected);
        assert_eq!(ds.table_view.row_height, MEDIUM_TABLE_VIEW_ROW_HEIGHT);
        assert_eq!(ds.table_view.registered_dragged_types.len(), 6);
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
        assert!(ds.drag_drop_view.hidden);
        assert_eq!(ds.counter_text_field.integer_value, 2);

        let cell0 = ds
            .table_view_view_for_table_column_row(None, 0)
            .expect("cell 0");
        assert_eq!(cell0.identifier, VLC_PLAY_QUEUE_CELL_IDENTIFIER);
        assert!(!cell0.represents_current_play_queue_item);
        assert_eq!(
            cell0.represented_play_queue_item.as_ref().unwrap().title,
            "Track A"
        );

        let cell1 = ds
            .table_view_view_for_table_column_row(None, 1)
            .expect("cell 1");
        assert!(cell1.represents_current_play_queue_item);

        ds.scroll_to_current_play_queue_item();
        assert_eq!(ds.table_view.last_scrolled_row, Some(1));
    }

    #[test]
    fn validate_drop_and_internal_reorder_via_pasteboard_writer() {
        let (mut ds, shared) = make_connected_data_source(&["First", "Second", "Third"], Some(0));

        // Dropping at -1 snaps to end of table above.
        let empty_drag = DraggingInfo::default();
        let op = ds.table_view_validate_drop(&empty_drag, -1, TableViewDropOperation::On);
        assert_eq!(op, DragOperation::Copy);
        assert_eq!(
            ds.table_view.drop_row,
            Some((3, TableViewDropOperation::Above))
        );

        // Dropping onto row 1 adjusts to row 2 Above.
        let _ = ds.table_view_validate_drop(&empty_drag, 1, TableViewDropOperation::On);
        assert_eq!(
            ds.table_view.drop_row,
            Some((2, TableViewDropOperation::Above))
        );

        // Drag row 0 ("First") to position 3 (end).
        let writer = ds
            .table_view_pasteboard_writer_for_row(0)
            .expect("pasteboard writer for row 0");
        let mut pb = DraggingPasteboard::new();
        pb.pasteboard_items.push(writer);
        let drag_info = DraggingInfo::new(pb);
        assert!(ds.table_view_accept_drop(&drag_info, 3, TableViewDropOperation::Above));

        let titles: Vec<String> = shared
            .lock()
            .unwrap()
            .play_queue_model
            .play_queue_items()
            .iter()
            .map(|i| i.title.clone())
            .collect();
        assert_eq!(titles, vec!["Second", "Third", "First"]);
        assert_eq!(shared.lock().unwrap().current_play_queue_index, Some(2));
    }

    #[test]
    fn accept_drop_media_library_items_and_file_fallback() {
        let (mut ds, shared) = make_connected_data_source(&["Existing"], None);

        // Per-item pasteboard drag (table view drag).
        let mut item1 = PasteboardItem::new();
        item1.set_media_items(vec![MediaLibraryMediaItem::new(10, 100, "Lib One")]);
        let mut item2 = PasteboardItem::new();
        item2.set_media_items(vec![MediaLibraryMediaItem::new(11, 101, "Lib Two")]);

        let mut pb = DraggingPasteboard::new();
        pb.pasteboard_items.push(item1);
        pb.pasteboard_items.push(item2);
        assert!(ds.table_view_accept_drop(
            &DraggingInfo::new(pb),
            0,
            TableViewDropOperation::Above
        ));

        // Aggregated collection view drag payload (encoded bytes).
        let mut agg_pb = DraggingPasteboard::new();
        let encoded = MediaLibraryMediaItem::encode_pasteboard_data(&[
            MediaLibraryMediaItem::new(12, 102, "Lib Three"),
        ]);
        agg_pb.set_data(encoded, VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI);
        assert!(ds.table_view_accept_drop(
            &DraggingInfo::new(agg_pb),
            3,
            TableViewDropOperation::Above
        ));

        // File drag fallback.
        let mut file_pb = DraggingPasteboard::new();
        file_pb.set_filenames(vec!["/media/song.flac".to_string()]);
        assert!(ds.table_view_accept_drop(
            &DraggingInfo::new(file_pb),
            4,
            TableViewDropOperation::Above
        ));

        let titles: Vec<String> = shared
            .lock()
            .unwrap()
            .play_queue_model
            .play_queue_items()
            .iter()
            .map(|i| i.title.clone())
            .collect();
        assert_eq!(
            titles,
            vec!["Lib One", "Lib Two", "Existing", "Lib Three", "song.flac"]
        );
    }

    #[test]
    fn row_actions_and_incremental_insert_update_bounds() {
        let (mut ds, _shared) = make_connected_data_source(&["Alpha", "Beta"], None);

        assert!(ds
            .table_view_row_actions_for_row_edge(0, TableRowActionEdge::Leading)
            .is_empty());
        let actions = ds.table_view_row_actions_for_row_edge(0, TableRowActionEdge::Trailing);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].style, TableRowActionStyle::Destructive);
        assert_eq!(actions[0].title, REMOVE_FROM_PLAY_QUEUE_TITLE);

        ds.execute_row_action(&actions[0]);
        assert_eq!(ds.number_of_rows_in_table_view(), 1);
        assert_eq!(ds.counter_text_field.integer_value, 1);

        // Out-of-bounds incremental updates return InvalidArg instead of panicking.
        assert!(ds.play_queue_items_inserted_at_index(1, 2).is_err());
        assert!(ds.play_queue_items_updated_at_index(1, 1).is_err());
        assert!(ds.play_queue_items_updated_at_index(0, 1).is_ok());
    }

    #[test]
    fn replace_item_at_index_updates_in_bounds_and_rejects_out_of_bounds() {
        let mut model = PlayQueueModel::new();
        model.add_items(vec![PlayQueueItem::new(1, "Original")]);

        model
            .replace_item_at_index(0, PlayQueueItem::new(2, "Updated"))
            .expect("in-bounds replace succeeds");
        assert_eq!(
            model.play_queue_item_at_index(0).map(|i| i.title.as_str()),
            Some("Updated")
        );

        let err = model
            .replace_item_at_index(3, PlayQueueItem::new(3, "OutOfBounds"))
            .expect_err("out-of-bounds replace must fail");
        assert_eq!(
            err,
            VlcError::InvalidArg("replace index 3 out of bounds for length 1".to_string())
        );
    }
}
