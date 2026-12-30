//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCInputItemTest.m`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/tests/VLCInputItemTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Self-contained pure-Rust port of the native macOS `VLCInputItem` test suite,
//! exercising core property mapping, SYLT synchronized lyrics updates, metadata
//! setters, default title fallback, parser cancellation, parsing/subtree
//! notifications, URL factory & radio flag country-code extraction, stream and
//! artwork state, thumbnail resolution, local file actions, malformed/missing URI
//! short-circuiting, stream metadata write rejection, and `common_input_item_data`
//! diff aggregation.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// VLC return status matching `VLC_SUCCESS`.
pub const VLC_SUCCESS: i32 = 0;
/// VLC return status matching `VLC_EGENERIC`.
pub const VLC_EGENERIC: i32 = -1;

/// Input item local flag matching `ITEM_LOCAL`.
pub const ITEM_LOCAL: i32 = 0;

/// Duration placeholder when the item duration is unset (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;
/// Duration placeholder for indefinite/live items (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Notification emitted when asynchronous input item parsing succeeds.
pub const VLC_INPUT_ITEM_PARSING_SUCCEEDED: &str = "VLCInputItemParsingSucceeded";
/// Notification emitted when asynchronous input item parsing fails.
pub const VLC_INPUT_ITEM_PARSING_FAILED: &str = "VLCInputItemParsingFailed";
/// Notification emitted when a subtree of child input items is attached.
pub const VLC_INPUT_ITEM_SUBTREE_ADDED: &str = "VLCInputItemSubtreeAdded";
/// Placeholder string used by `common_input_item_data` when items differ.
pub const VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING: &str = "<differing>";

/// Extra metadata key storing serialized ID3 SYLT synchronized lyrics.
pub const VLC_INPUT_ITEM_SYLT_DATA_KEY: &str = "sylt-data";

const LYRIC_ENTRY_SEPARATOR: char = '\x1E';
const LYRIC_FIELD_SEPARATOR: char = '\x1F';

/// Standard metadata keys stored inside `VlcMeta`.
pub mod meta_keys {
    pub const TITLE: &str = "title";
    pub const ARTIST: &str = "artist";
    pub const ALBUM: &str = "album";
    pub const TRACK_NUMBER: &str = "trackNumber";
    pub const GENRE: &str = "genre";
    pub const COPYRIGHT: &str = "copyright";
    pub const PUBLISHER: &str = "publisher";
    pub const NOW_PLAYING: &str = "nowPlaying";
    pub const LANGUAGE: &str = "language";
    pub const DATE: &str = "date";
    pub const DESCRIPTION: &str = "description";
    pub const ENCODED_BY: &str = "encodedBy";
    pub const TRACK_ID: &str = "trackID";
    pub const TRACK_TOTAL: &str = "trackTotal";
    pub const DIRECTOR: &str = "director";
    pub const SEASON: &str = "season";
    pub const EPISODE: &str = "episode";
    pub const SHOW_NAME: &str = "showName";
    pub const ACTORS: &str = "actors";
    pub const DISC_NUMBER: &str = "discNumber";
    pub const DISC_TOTAL: &str = "discTotal";
    pub const ARTWORK_URL: &str = "artworkURL";
}

/// Core input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
    Number = 8,
}

/// Synchronized lyric entry parsed from `sylt-data` (`VLCLyricEntry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LyricEntry {
    pub time_ms: i64,
    pub text: String,
}

impl LyricEntry {
    /// Creates a new lyric entry with millisecond timestamp and lyric text.
    pub fn new(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// Returns the lyric timestamp in VLC ticks (`VLC_TICK_FROM_MS`).
    pub const fn time(&self) -> VlcTick {
        vlc_tick_from_ms(self.time_ms)
    }

    /// Parses serialized SYLT lyric data (`\x1E`-separated entries, `\x1F`-separated fields).
    pub fn entries_from_sylt_data(data: &str) -> Vec<Self> {
        let mut entries = Vec::new();
        for raw_entry in data.split(LYRIC_ENTRY_SEPARATOR) {
            if raw_entry.is_empty() {
                continue;
            }
            let mut parts = raw_entry.splitn(2, LYRIC_FIELD_SEPARATOR);
            let Some(time_str) = parts.next() else {
                continue;
            };
            let Some(text) = parts.next() else {
                continue;
            };
            let time_ms = parse_c_long_long_prefix(time_str);
            entries.push(Self::new(time_ms, text));
        }
        entries
    }
}

/// Subtree node mirroring `input_item_node_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemNode {
    pub id: u64,
    pub item_uri: Option<String>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Mirrors `input_item_node_Create(p_item)`.
    pub fn create(id: u64, item: &InputItemCore) -> Self {
        Self {
            id,
            item_uri: item.uri.clone(),
            children: Vec::new(),
        }
    }
}

/// Lightweight image representation mirroring `NSImage` in `VLCInputItemTest`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestImage {
    pub width: f64,
    pub height: f64,
    pub tag: &'static str,
}

impl TestImage {
    pub const fn new(width: f64, height: f64, tag: &'static str) -> Self {
        Self { width, height, tag }
    }
}

/// Dimensions of a requested thumbnail (`NSSize` equivalent).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ThumbnailSize {
    pub width: f64,
    pub height: f64,
}

impl ThumbnailSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Recorded notification posted via `NotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Notification {
    pub name: String,
    pub object_id: u64,
}

/// Minimal synchronous notification dispatcher mirroring `NSNotificationCenter`.
#[derive(Debug, Default)]
pub struct NotificationCenter {
    notifications: Vec<Notification>,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn post(&mut self, name: &str, object_id: u64) {
        self.notifications.push(Notification {
            name: name.to_string(),
            object_id,
        });
    }

    pub fn all(&self) -> &[Notification] {
        &self.notifications
    }

    pub fn for_name_and_object(&self, name: &str, object_id: u64) -> Vec<&Notification> {
        self.notifications
            .iter()
            .filter(|n| n.name == name && n.object_id == object_id)
            .collect()
    }
}

/// Test-support state mirroring `VLCInputItemTestSupport.h`.
#[derive(Debug, Default)]
pub struct AppKitTestState {
    pub quick_look_image: Option<TestImage>,
    pub workspace_image: Option<TestImage>,
    pub did_reveal: bool,
    pub did_reload: bool,
    pub revealed_urls: Vec<String>,
    pub trashed_urls: Vec<String>,
}

impl AppKitTestState {
    /// Mirrors `VLCInputItemTestResetAppKitState()`.
    pub fn reset(&mut self) {
        self.quick_look_image = None;
        self.workspace_image = None;
        self.did_reveal = false;
        self.did_reload = false;
        self.revealed_urls.clear();
        self.trashed_urls.clear();
    }

    /// Mirrors `VLCInputItemTestSetQuickLookImage()`.
    pub fn set_quick_look_image(&mut self, image: Option<TestImage>) {
        self.quick_look_image = image;
    }

    /// Mirrors `VLCInputItemTestSetWorkspaceImage()`.
    pub fn set_workspace_image(&mut self, image: Option<TestImage>) {
        self.workspace_image = image;
    }
}

/// Pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemCore {
    pub uri: Option<String>,
    pub name: String,
    pub duration: VlcTick,
    pub is_net: bool,
    pub item_type: InputItemType,
    pub preparsed: bool,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
    pub options: Vec<String>,
}

impl InputItemCore {
    /// Mirrors `input_item_New(psz_uri, psz_name)`.
    pub fn new(uri: Option<&str>, name: Option<&str>) -> Self {
        let inferred_type = uri
            .map(infer_type_from_uri)
            .unwrap_or(InputItemType::Unknown);
        let is_net = matches!(inferred_type, InputItemType::Stream);
        Self {
            uri: uri.map(str::to_string),
            name: name.unwrap_or("").to_string(),
            duration: INPUT_DURATION_UNSET,
            is_net,
            item_type: inferred_type,
            preparsed: false,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            options: Vec::new(),
        }
    }

    /// Mirrors `input_item_NewFile(psz_uri, psz_name, i_duration, i_type)`.
    pub fn new_file(
        uri: Option<&str>,
        name: Option<&str>,
        duration: VlcTick,
        _local_flag: i32,
    ) -> Self {
        Self {
            uri: uri.map(str::to_string),
            name: name.unwrap_or("").to_string(),
            duration,
            is_net: false,
            item_type: InputItemType::File,
            preparsed: false,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            options: Vec::new(),
        }
    }

    /// Mirrors `input_item_NewStream(psz_uri, psz_name, i_duration)`.
    pub fn new_stream(uri: Option<&str>, name: Option<&str>, duration: VlcTick) -> Self {
        Self {
            uri: uri.map(str::to_string),
            name: name.unwrap_or("").to_string(),
            duration,
            is_net: true,
            item_type: InputItemType::Stream,
            preparsed: false,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            options: Vec::new(),
        }
    }

    pub fn set_title(&mut self, value: &str) {
        self.meta.set(meta_keys::TITLE, value);
    }

    pub fn set_artist(&mut self, value: &str) {
        self.meta.set(meta_keys::ARTIST, value);
    }

    pub fn set_album(&mut self, value: &str) {
        self.meta.set(meta_keys::ALBUM, value);
    }

    pub fn set_track_number(&mut self, value: &str) {
        self.meta.set(meta_keys::TRACK_NUMBER, value);
    }

    pub fn set_genre(&mut self, value: &str) {
        self.meta.set(meta_keys::GENRE, value);
    }

    pub fn set_copyright(&mut self, value: &str) {
        self.meta.set(meta_keys::COPYRIGHT, value);
    }

    pub fn set_publisher(&mut self, value: &str) {
        self.meta.set(meta_keys::PUBLISHER, value);
    }

    pub fn set_now_playing(&mut self, value: &str) {
        self.meta.set(meta_keys::NOW_PLAYING, value);
    }

    pub fn set_language(&mut self, value: &str) {
        self.meta.set(meta_keys::LANGUAGE, value);
    }

    pub fn set_date(&mut self, value: &str) {
        self.meta.set(meta_keys::DATE, value);
    }

    pub fn set_description(&mut self, value: &str) {
        self.meta.set(meta_keys::DESCRIPTION, value);
    }

    pub fn set_encoded_by(&mut self, value: &str) {
        self.meta.set(meta_keys::ENCODED_BY, value);
    }

    pub fn set_track_id(&mut self, value: &str) {
        self.meta.set(meta_keys::TRACK_ID, value);
    }

    pub fn set_track_total(&mut self, value: &str) {
        self.meta.set(meta_keys::TRACK_TOTAL, value);
    }

    pub fn set_director(&mut self, value: &str) {
        self.meta.set(meta_keys::DIRECTOR, value);
    }

    pub fn set_season(&mut self, value: &str) {
        self.meta.set(meta_keys::SEASON, value);
    }

    pub fn set_episode(&mut self, value: &str) {
        self.meta.set(meta_keys::EPISODE, value);
    }

    pub fn set_show_name(&mut self, value: &str) {
        self.meta.set(meta_keys::SHOW_NAME, value);
    }

    pub fn set_actors(&mut self, value: &str) {
        self.meta.set(meta_keys::ACTORS, value);
    }

    pub fn set_disc_number(&mut self, value: &str) {
        self.meta.set(meta_keys::DISC_NUMBER, value);
    }

    pub fn set_disc_total(&mut self, value: &str) {
        self.meta.set(meta_keys::DISC_TOTAL, value);
    }

    pub fn set_meta_extra(&mut self, key: &str, value: &str) {
        self.extra_meta.insert(key.to_string(), value.to_string());
    }

    pub fn add_option(&mut self, option: &str, _flags: u32) {
        self.options.push(option.to_string());
    }

    pub fn set_artwork_url(&mut self, url: Option<&str>) {
        match url {
            Some(u) => self.meta.set(meta_keys::ARTWORK_URL, u),
            None => {
                self.meta.fields.remove(meta_keys::ARTWORK_URL);
            }
        }
    }
}

/// Pure-Rust representation of `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub object_id: u64,
    pub core: InputItemCore,
    has_parser: bool,
    sub_tree: Option<InputItemNode>,
}

impl VlcInputItem {
    /// Mirrors `-[VLCInputItem initWithInputItem:]` (rejects `NULL`/`None`).
    pub fn from_core(core: Option<InputItemCore>, object_id: u64) -> Option<Self> {
        let core = core?;
        Some(Self {
            object_id,
            core,
            has_parser: false,
            sub_tree: None,
        })
    }

    /// Mirrors `+[VLCInputItem inputItemFromURL:]`.
    pub fn input_item_from_url(url: &str, object_id: u64) -> Option<Self> {
        if !is_valid_url_string(url) {
            return None;
        }
        let name = url_stem_name(url);
        let core = InputItemCore::new(Some(url), Some(&name));
        Self::from_core(Some(core), object_id)
    }

    pub fn mrl(&self) -> &str {
        self.core.uri.as_deref().unwrap_or("")
    }

    pub fn decoded_mrl(&self) -> String {
        match self.core.uri.as_deref() {
            Some(uri) => decode_percent_uri(uri),
            None => String::new(),
        }
    }

    pub fn path(&self) -> String {
        if self.core.is_net {
            return String::new();
        }
        let Some(uri) = self.core.uri.as_deref() else {
            return String::new();
        };
        uri_to_local_path(uri).unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        &self.core.name
    }

    pub fn set_name(&mut self, name: &str) {
        self.core.name = name.to_string();
    }

    /// Returns metadata title, falling back to `name` when unset.
    pub fn title(&self) -> &str {
        self.core
            .meta
            .get(meta_keys::TITLE)
            .unwrap_or(&self.core.name)
    }

    pub fn set_title(&mut self, title: &str) {
        self.core.set_title(title);
    }

    fn meta_or_empty(&self, key: &str) -> &str {
        self.core.meta.get(key).unwrap_or("")
    }

    pub fn artist(&self) -> &str {
        self.meta_or_empty(meta_keys::ARTIST)
    }
    pub fn set_artist(&mut self, v: &str) {
        self.core.set_artist(v);
    }

    pub fn album(&self) -> &str {
        self.meta_or_empty(meta_keys::ALBUM)
    }
    pub fn set_album(&mut self, v: &str) {
        self.core.set_album(v);
    }

    pub fn track_number(&self) -> &str {
        self.meta_or_empty(meta_keys::TRACK_NUMBER)
    }
    pub fn set_track_number(&mut self, v: &str) {
        self.core.set_track_number(v);
    }

    pub fn genre(&self) -> &str {
        self.meta_or_empty(meta_keys::GENRE)
    }
    pub fn set_genre(&mut self, v: &str) {
        self.core.set_genre(v);
    }

    pub fn copyright(&self) -> &str {
        self.meta_or_empty(meta_keys::COPYRIGHT)
    }
    pub fn set_copyright(&mut self, v: &str) {
        self.core.set_copyright(v);
    }

    pub fn publisher(&self) -> &str {
        self.meta_or_empty(meta_keys::PUBLISHER)
    }
    pub fn set_publisher(&mut self, v: &str) {
        self.core.set_publisher(v);
    }

    pub fn now_playing(&self) -> &str {
        self.meta_or_empty(meta_keys::NOW_PLAYING)
    }

    pub fn language(&self) -> &str {
        self.meta_or_empty(meta_keys::LANGUAGE)
    }
    pub fn set_language(&mut self, v: &str) {
        self.core.set_language(v);
    }

    pub fn date(&self) -> &str {
        self.meta_or_empty(meta_keys::DATE)
    }
    pub fn set_date(&mut self, v: &str) {
        self.core.set_date(v);
    }

    pub fn content_description(&self) -> &str {
        self.meta_or_empty(meta_keys::DESCRIPTION)
    }
    pub fn set_content_description(&mut self, v: &str) {
        self.core.set_description(v);
    }

    pub fn encoded_by(&self) -> &str {
        self.meta_or_empty(meta_keys::ENCODED_BY)
    }

    pub fn track_id(&self) -> &str {
        self.meta_or_empty(meta_keys::TRACK_ID)
    }

    pub fn track_total(&self) -> &str {
        self.meta_or_empty(meta_keys::TRACK_TOTAL)
    }

    pub fn director(&self) -> &str {
        self.meta_or_empty(meta_keys::DIRECTOR)
    }
    pub fn set_director(&mut self, v: &str) {
        self.core.set_director(v);
    }

    pub fn season(&self) -> &str {
        self.meta_or_empty(meta_keys::SEASON)
    }

    pub fn episode(&self) -> &str {
        self.meta_or_empty(meta_keys::EPISODE)
    }

    pub fn show_name(&self) -> &str {
        self.meta_or_empty(meta_keys::SHOW_NAME)
    }
    pub fn set_show_name(&mut self, v: &str) {
        self.core.set_show_name(v);
    }

    pub fn actors(&self) -> &str {
        self.meta_or_empty(meta_keys::ACTORS)
    }
    pub fn set_actors(&mut self, v: &str) {
        self.core.set_actors(v);
    }

    pub fn disc_number(&self) -> &str {
        self.meta_or_empty(meta_keys::DISC_NUMBER)
    }

    pub fn total_number_of_discs(&self) -> &str {
        self.meta_or_empty(meta_keys::DISC_TOTAL)
    }

    pub const fn duration(&self) -> VlcTick {
        self.core.duration
    }

    pub const fn input_type(&self) -> InputItemType {
        self.core.item_type
    }

    pub const fn is_stream(&self) -> bool {
        self.core.is_net
    }

    pub const fn preparsed(&self) -> bool {
        self.core.preparsed
    }

    pub fn options(&self) -> &[String] {
        &self.core.options
    }

    pub fn extra_meta_for_key(&self, key: &str) -> &str {
        self.core.extra_meta.get(key).map_or("", String::as_str)
    }

    pub fn has_synchronized_lyrics(&self) -> bool {
        !self.extra_meta_for_key(VLC_INPUT_ITEM_SYLT_DATA_KEY).is_empty()
    }

    pub fn synchronized_lyrics(&self) -> Vec<LyricEntry> {
        let data = self.extra_meta_for_key(VLC_INPUT_ITEM_SYLT_DATA_KEY);
        LyricEntry::entries_from_sylt_data(data)
    }

    pub fn artwork_url(&self) -> Option<&str> {
        self.core.meta.get(meta_keys::ARTWORK_URL)
    }

    pub fn set_artwork_url(&mut self, url: Option<&str>) {
        self.core.set_artwork_url(url);
    }

    /// Mirrors `-[VLCInputItem finderTags]`: returns `None` for non-file or malformed URIs.
    pub fn finder_tags(&self) -> Option<Vec<String>> {
        let mrl = self.mrl();
        if !mrl.starts_with("file://") || uri_to_local_path(mrl).is_none() {
            return None;
        }
        // In pure-Rust non-AppKit environments without xattr tags, no tags are attached.
        None
    }

    /// Mirrors `-[VLCInputItem radioCountryCodeForFlagArtwork]`.
    pub fn radio_country_code_for_flag_artwork(&self) -> Option<String> {
        let mrl = self.mrl();
        let rest = mrl.strip_prefix("radio://")?;
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host.len() == 2 && host.bytes().all(|b| b.is_ascii_alphabetic()) {
            Some(host.to_ascii_uppercase())
        } else {
            None
        }
    }

    /// Mirrors `-[VLCInputItem cancelParsing]`.
    pub fn cancel_parsing(&mut self) {
        self.has_parser = false;
    }

    /// Mirrors `-[VLCInputItem parsingEnded:]`.
    pub fn parsing_ended(&mut self, status: i32, center: &mut NotificationCenter) {
        if status != 0 {
            center.post(VLC_INPUT_ITEM_PARSING_SUCCEEDED, self.object_id);
        } else {
            center.post(VLC_INPUT_ITEM_PARSING_FAILED, self.object_id);
        }
        self.has_parser = false;
    }

    /// Mirrors `-[VLCInputItem subTreeAdded:]`.
    pub fn sub_tree_added(&mut self, node: InputItemNode, center: &mut NotificationCenter) {
        self.sub_tree = Some(node);
        center.post(VLC_INPUT_ITEM_SUBTREE_ADDED, self.object_id);
    }

    pub fn sub_tree(&self) -> Option<&InputItemNode> {
        self.sub_tree.as_ref()
    }

    /// Mirrors `-[VLCInputItem thumbnailWithSize:completionHandler:]`.
    pub fn thumbnail_with_size(
        &self,
        _size: ThumbnailSize,
        appkit: &AppKitTestState,
    ) -> Option<TestImage> {
        if self.is_stream() {
            return None;
        }
        let uri = self.core.uri.as_deref()?;
        let _path = uri_to_local_path(uri)?;

        if let Some(ql) = &appkit.quick_look_image {
            return Some(ql.clone());
        }
        if let Some(ws) = &appkit.workspace_image {
            return Some(ws.clone());
        }
        None
    }

    fn local_file_url(&self) -> Option<String> {
        if self.is_stream() {
            return None;
        }
        let path = self.path();
        if path.is_empty() {
            return None;
        }
        Some(format!("file://{path}"))
    }

    /// Mirrors `-[VLCInputItem moveToTrash]`.
    pub fn move_to_trash(&self, appkit: &mut AppKitTestState) {
        let Some(url) = self.local_file_url() else {
            return;
        };
        appkit.trashed_urls.push(url);
        appkit.did_reload = true;
    }

    /// Mirrors `-[VLCInputItem revealInFinder]`.
    pub fn reveal_in_finder(&self, appkit: &mut AppKitTestState) {
        let Some(url) = self.local_file_url() else {
            return;
        };
        appkit.revealed_urls.push(url);
        appkit.did_reveal = true;
    }

    /// Mirrors `-[VLCInputItem writeMetadataToFile]`.
    pub fn write_metadata_to_file(&self) -> i32 {
        if self.is_stream() || self.path().is_empty() {
            return VLC_EGENERIC;
        }
        VLC_SUCCESS
    }
}

/// Output of `common_input_item_data`, mirroring the ObjC `NSDictionary` return value.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CommonInputItemData {
    Empty,
    SingleItem(VlcInputItem),
    Properties(BTreeMap<String, String>),
}

/// Mirrors `commonInputItemData(NSArray<VLCInputItem *> * const inputItems)`.
pub fn common_input_item_data(input_items: &[&VlcInputItem]) -> CommonInputItemData {
    if input_items.is_empty() {
        return CommonInputItemData::Empty;
    }
    if input_items.len() == 1 {
        return CommonInputItemData::SingleItem(input_items[0].clone());
    }

    let first = input_items[0];
    let first_props = extract_common_string_properties(first);

    let mut differing = [false; COMMON_PROPERTY_NAMES.len()];
    for item in &input_items[1..] {
        let item_props = extract_common_string_properties(item);
        for (idx, ((_, first_val), (_, item_val))) in
            first_props.iter().zip(item_props.iter()).enumerate()
        {
            if first_val != item_val {
                differing[idx] = true;
            }
        }
    }

    let mut result = BTreeMap::new();
    for (idx, (key, first_val)) in first_props.into_iter().enumerate() {
        let val = if differing[idx] {
            VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING.to_string()
        } else {
            first_val.unwrap_or_default()
        };
        result.insert(key.to_string(), val);
    }

    CommonInputItemData::Properties(result)
}

const COMMON_PROPERTY_NAMES: [&str; 20] = [
    "MRL",
    "decodedMRL",
    "title",
    "artist",
    "album",
    "trackNumber",
    "trackTotal",
    "genre",
    "date",
    "episode",
    "actors",
    "director",
    "showName",
    "copyright",
    "publisher",
    "nowPlaying",
    "language",
    "contentDescription",
    "encodedBy",
    "artworkURL",
];

fn extract_common_string_properties(item: &VlcInputItem) -> [(&'static str, Option<String>); 20] {
    [
        ("MRL", Some(item.mrl().to_string())),
        ("decodedMRL", Some(item.decoded_mrl())),
        ("title", Some(item.title().to_string())),
        ("artist", Some(item.artist().to_string())),
        ("album", Some(item.album().to_string())),
        ("trackNumber", Some(item.track_number().to_string())),
        ("trackTotal", Some(item.track_total().to_string())),
        ("genre", Some(item.genre().to_string())),
        ("date", Some(item.date().to_string())),
        ("episode", Some(item.episode().to_string())),
        ("actors", Some(item.actors().to_string())),
        ("director", Some(item.director().to_string())),
        ("showName", Some(item.show_name().to_string())),
        ("copyright", Some(item.copyright().to_string())),
        ("publisher", Some(item.publisher().to_string())),
        ("nowPlaying", Some(item.now_playing().to_string())),
        ("language", Some(item.language().to_string())),
        (
            "contentDescription",
            Some(item.content_description().to_string()),
        ),
        ("encodedBy", Some(item.encoded_by().to_string())),
        ("artworkURL", item.artwork_url().map(str::to_string)),
    ]
}

fn infer_type_from_uri(uri: &str) -> InputItemType {
    if uri.starts_with("file://") {
        InputItemType::File
    } else if uri.contains("://") {
        InputItemType::Stream
    } else {
        InputItemType::Unknown
    }
}

fn is_valid_url_string(url: &str) -> bool {
    let Some(scheme_end) = url.find("://") else {
        return false;
    };
    let scheme = &url[..scheme_end];
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
    {
        return false;
    }
    let after_scheme = &url[scheme_end + 3..];
    !after_scheme.contains('[') && !after_scheme.contains(']')
}

fn url_stem_name(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let last_segment = without_query.rsplit('/').next().unwrap_or("");
    let decoded = decode_percent_uri(last_segment);
    match decoded.rsplit_once('.') {
        Some((stem, _ext)) if !stem.is_empty() => stem.to_string(),
        _ => decoded,
    }
}

fn decode_percent_uri(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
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

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn uri_to_local_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    if rest.contains('[') || rest.contains(']') {
        return None;
    }
    let path_part = if rest.starts_with('/') {
        rest
    } else if let Some(after_host) = rest.strip_prefix("localhost") {
        if !after_host.starts_with('/') {
            return None;
        }
        after_host
    } else {
        return None;
    };
    let path_without_query = path_part.split(['?', '#']).next().unwrap_or(path_part);
    Some(decode_percent_uri(path_without_query))
}

fn parse_c_long_long_prefix(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, b) in trimmed.bytes().enumerate() {
        if idx == 0 && (b == b'+' || b == b'-') {
            end = 1;
        } else if b.is_ascii_digit() {
            end = idx + 1;
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
}

/// Ported `VLCInputItemTest` fixture and test runner.
#[derive(Debug, Default)]
pub struct VlcInputItemTestSuite;

impl VlcInputItemTestSuite {
    /// Mirrors `-[VLCInputItemTest newFileInputItem]`.
    pub fn new_file_input_item() -> InputItemCore {
        InputItemCore::new_file(
            Some("file:///tmp/VLC%20Test.mp4"),
            Some("Original Name"),
            vlc_tick_from_sec(123),
            ITEM_LOCAL,
        )
    }

    /// Runs every ported `VLCInputItemTest` method and returns `Ok(())` if all pass.
    pub fn run_all() -> VlcResult<()> {
        Self::test_initialization_maps_core_properties()?;
        Self::test_synchronized_lyrics_follow_metadata_changes()?;
        Self::test_metadata_setters_update_core_item()?;
        Self::test_default_values_and_title_fallback()?;
        Self::test_cancel_parsing_without_parser()?;
        Self::test_parsing_ended_posts_success_and_failure_notifications()?;
        Self::test_subtree_replacement_posts_notifications()?;
        Self::test_url_factory_and_radio_country_code()?;
        Self::test_stream_and_artwork_state()?;
        Self::test_stream_thumbnail_completes_without_image()?;
        Self::test_local_thumbnail_completes()?;
        Self::test_local_file_operations_use_their_application_services()?;
        Self::test_missing_uri_short_circuits_local_operations()?;
        Self::test_malformed_local_uri_produces_no_finder_tags()?;
        Self::test_writing_metadata_for_stream_fails_without_touching_the_filesystem()?;
        Self::test_common_input_item_data()?;
        Self::test_common_input_item_data_marks_every_differing_string_property()?;
        Self::test_rejects_nil_input_item()?;
        Ok(())
    }

    fn check(cond: bool, msg: &str) -> VlcResult<()> {
        if cond {
            Ok(())
        } else {
            Err(VlcError::Generic(msg.to_string()))
        }
    }

    pub fn test_initialization_maps_core_properties() -> VlcResult<()> {
        let mut core_item = Self::new_file_input_item();
        core_item.set_title("Metadata Title");
        core_item.set_artist("Artist");
        core_item.set_album("Album");
        core_item.set_track_number("4");
        core_item.set_genre("Genre");
        core_item.set_copyright("Copyright");
        core_item.set_publisher("Publisher");
        core_item.set_language("en");
        core_item.set_date("2026");
        core_item.set_description("Description");
        core_item.set_encoded_by("Encoder");
        core_item.set_track_id("track-id");
        core_item.set_track_total("10");
        core_item.set_director("Director");
        core_item.set_season("2");
        core_item.set_episode("3");
        core_item.set_show_name("Show");
        core_item.set_actors("Actor");
        core_item.set_disc_number("1");
        core_item.set_disc_total("2");
        core_item.set_meta_extra("custom", "value");
        core_item.add_option("network-caching=1000", 0);
        core_item.add_option("http-referrer=https://example.com", 0);
        core_item.set_artwork_url(Some("https://example.com/art.jpg"));

        let item = VlcInputItem::from_core(Some(core_item), 1)
            .ok_or_else(|| VlcError::Generic("expected non-nil VlcInputItem".into()))?;

        Self::check(item.mrl() == "file:///tmp/VLC%20Test.mp4", "MRL mismatch")?;
        Self::check(
            item.decoded_mrl() == "file:///tmp/VLC Test.mp4",
            "decodedMRL mismatch",
        )?;
        Self::check(item.path() == "/tmp/VLC Test.mp4", "path mismatch")?;
        Self::check(item.name() == "Original Name", "name mismatch")?;
        Self::check(item.title() == "Metadata Title", "title mismatch")?;
        Self::check(item.artist() == "Artist", "artist mismatch")?;
        Self::check(item.album() == "Album", "album mismatch")?;
        Self::check(item.track_number() == "4", "trackNumber mismatch")?;
        Self::check(item.genre() == "Genre", "genre mismatch")?;
        Self::check(item.copyright() == "Copyright", "copyright mismatch")?;
        Self::check(item.publisher() == "Publisher", "publisher mismatch")?;
        Self::check(item.language() == "en", "language mismatch")?;
        Self::check(item.date() == "2026", "date mismatch")?;
        Self::check(
            item.content_description() == "Description",
            "contentDescription mismatch",
        )?;
        Self::check(item.encoded_by() == "Encoder", "encodedBy mismatch")?;
        Self::check(item.track_id() == "track-id", "trackID mismatch")?;
        Self::check(item.track_total() == "10", "trackTotal mismatch")?;
        Self::check(item.director() == "Director", "director mismatch")?;
        Self::check(item.season() == "2", "season mismatch")?;
        Self::check(item.episode() == "3", "episode mismatch")?;
        Self::check(item.show_name() == "Show", "showName mismatch")?;
        Self::check(item.actors() == "Actor", "actors mismatch")?;
        Self::check(item.disc_number() == "1", "discNumber mismatch")?;
        Self::check(
            item.total_number_of_discs() == "2",
            "totalNumberOfDiscs mismatch",
        )?;
        Self::check(item.duration() == vlc_tick_from_sec(123), "duration mismatch")?;
        Self::check(item.input_type() == InputItemType::File, "inputType mismatch")?;
        Self::check(!item.is_stream(), "isStream mismatch")?;
        Self::check(!item.preparsed(), "preparsed mismatch")?;
        Self::check(
            item.options()
                == [
                    "network-caching=1000".to_string(),
                    "http-referrer=https://example.com".to_string(),
                ],
            "options mismatch",
        )?;
        Self::check(
            item.extra_meta_for_key("custom") == "value",
            "extraMetaForKey mismatch",
        )?;
        Self::check(
            item.artwork_url() == Some("https://example.com/art.jpg"),
            "artworkURL mismatch",
        )?;
        Self::check(item.finder_tags().is_none(), "finderTags mismatch")?;
        Ok(())
    }

    pub fn test_synchronized_lyrics_follow_metadata_changes() -> VlcResult<()> {
        let mut item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 2)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;

        Self::check(!item.has_synchronized_lyrics(), "expected no lyrics initially")?;
        Self::check(item.synchronized_lyrics().is_empty(), "expected 0 lyrics")?;

        item.core.set_meta_extra(
            VLC_INPUT_ITEM_SYLT_DATA_KEY,
            "1000\x1FFirst\x1E2000\x1FSecond",
        );
        Self::check(item.has_synchronized_lyrics(), "expected lyrics")?;
        let entries = item.synchronized_lyrics();
        Self::check(entries.len() == 2, "expected 2 lyric entries")?;
        Self::check(entries[0].text == "First", "first lyric text mismatch")?;
        Self::check(entries[1].text == "Second", "second lyric text mismatch")?;

        item.core.set_meta_extra(VLC_INPUT_ITEM_SYLT_DATA_KEY, "");
        Self::check(!item.has_synchronized_lyrics(), "expected cleared lyrics")?;
        Self::check(
            item.synchronized_lyrics().is_empty(),
            "expected empty lyrics after clear",
        )?;
        Ok(())
    }

    pub fn test_metadata_setters_update_core_item() -> VlcResult<()> {
        let mut item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 3)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;

        item.set_name("New Name");
        item.set_title("New Title");
        item.set_artist("New Artist");
        item.set_album("New Album");
        item.set_track_number("8");
        item.set_genre("New Genre");
        item.set_copyright("New Copyright");
        item.set_publisher("New Publisher");
        item.set_language("fr");
        item.set_date("2027");
        item.set_content_description("New Description");
        item.set_director("New Director");
        item.set_show_name("New Show");
        item.set_actors("New Actor");

        Self::check(item.name() == "New Name", "name setter")?;
        Self::check(item.title() == "New Title", "title setter")?;
        Self::check(item.artist() == "New Artist", "artist setter")?;
        Self::check(item.album() == "New Album", "album setter")?;
        Self::check(item.track_number() == "8", "trackNumber setter")?;
        Self::check(item.genre() == "New Genre", "genre setter")?;
        Self::check(item.copyright() == "New Copyright", "copyright setter")?;
        Self::check(item.publisher() == "New Publisher", "publisher setter")?;
        Self::check(item.language() == "fr", "language setter")?;
        Self::check(item.date() == "2027", "date setter")?;
        Self::check(
            item.content_description() == "New Description",
            "contentDescription setter",
        )?;
        Self::check(item.director() == "New Director", "director setter")?;
        Self::check(item.show_name() == "New Show", "showName setter")?;
        Self::check(item.actors() == "New Actor", "actors setter")?;
        Ok(())
    }

    pub fn test_default_values_and_title_fallback() -> VlcResult<()> {
        let item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 4)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;

        Self::check(item.title() == "Original Name", "title fallback")?;
        Self::check(item.options().is_empty(), "default options")?;
        Self::check(item.extra_meta_for_key("missing").is_empty(), "missing extra meta")?;
        Self::check(item.finder_tags().is_none(), "default finderTags")?;
        Ok(())
    }

    pub fn test_cancel_parsing_without_parser() -> VlcResult<()> {
        let mut item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 5)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;
        item.cancel_parsing();
        Ok(())
    }

    pub fn test_parsing_ended_posts_success_and_failure_notifications() -> VlcResult<()> {
        let mut item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 6)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;
        let mut center = NotificationCenter::new();

        item.parsing_ended(1, &mut center);
        item.parsing_ended(0, &mut center);

        let all = center.all();
        Self::check(all.len() == 2, "expected 2 parsing notifications")?;
        Self::check(
            all[0].name == VLC_INPUT_ITEM_PARSING_SUCCEEDED,
            "first notification should be ParsingSucceeded",
        )?;
        Self::check(
            all[1].name == VLC_INPUT_ITEM_PARSING_FAILED,
            "second notification should be ParsingFailed",
        )?;
        Ok(())
    }

    pub fn test_subtree_replacement_posts_notifications() -> VlcResult<()> {
        let mut item = VlcInputItem::from_core(Some(Self::new_file_input_item()), 7)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;
        let first_subtree = InputItemNode::create(100, &item.core);
        let second_subtree = InputItemNode::create(200, &item.core);

        let mut center = NotificationCenter::new();
        item.sub_tree_added(first_subtree.clone(), &mut center);
        Self::check(item.sub_tree() == Some(&first_subtree), "first subtree")?;

        item.sub_tree_added(second_subtree.clone(), &mut center);
        Self::check(item.sub_tree() == Some(&second_subtree), "second subtree")?;

        let notes = center.for_name_and_object(VLC_INPUT_ITEM_SUBTREE_ADDED, item.object_id);
        Self::check(notes.len() == 2, "expected 2 subtree notifications")?;
        Self::check(notes[0].object_id == item.object_id, "note 0 object")?;
        Self::check(notes[1].object_id == item.object_id, "note 1 object")?;
        Ok(())
    }

    pub fn test_url_factory_and_radio_country_code() -> VlcResult<()> {
        let input_item =
            VlcInputItem::input_item_from_url("file:///tmp/Example%20Video.mkv", 8)
                .ok_or_else(|| VlcError::Generic("expected file item".into()))?;
        Self::check(
            input_item.mrl() == "file:///tmp/Example%20Video.mkv",
            "file URL MRL",
        )?;
        Self::check(input_item.name() == "Example Video", "file URL name")?;
        Self::check(
            input_item.radio_country_code_for_flag_artwork().is_none(),
            "non-radio country code should be None",
        )?;

        let radio_item = VlcInputItem::input_item_from_url("radio://us/station", 9)
            .ok_or_else(|| VlcError::Generic("expected radio item".into()))?;
        Self::check(
            radio_item.radio_country_code_for_flag_artwork().as_deref() == Some("US"),
            "valid radio country code",
        )?;

        let invalid_radio = VlcInputItem::input_item_from_url("radio://u1/station", 10)
            .ok_or_else(|| VlcError::Generic("expected invalid radio item".into()))?;
        Self::check(
            invalid_radio.radio_country_code_for_flag_artwork().is_none(),
            "invalid radio country code should be None",
        )?;
        Ok(())
    }

    pub fn test_stream_and_artwork_state() -> VlcResult<()> {
        let core = InputItemCore::new_stream(
            Some("https://example.com/live"),
            Some("Live stream"),
            INPUT_DURATION_INDEFINITE,
        );
        let mut item = VlcInputItem::from_core(Some(core), 11)
            .ok_or_else(|| VlcError::Generic("expected stream item".into()))?;

        Self::check(item.is_stream(), "stream flag")?;
        Self::check(
            item.input_type() == InputItemType::Stream,
            "stream inputType",
        )?;
        Self::check(
            item.decoded_mrl() == "https://example.com/live",
            "stream decodedMRL",
        )?;
        Self::check(item.path().is_empty(), "stream path should be empty")?;
        Self::check(item.options().is_empty(), "stream options should be empty")?;
        Self::check(item.finder_tags().is_none(), "stream finderTags")?;

        item.set_artwork_url(Some("https://example.com/live.jpg"));
        Self::check(
            item.artwork_url() == Some("https://example.com/live.jpg"),
            "set artworkURL",
        )?;

        item.set_artwork_url(None);
        Self::check(item.artwork_url().is_none(), "cleared artworkURL")?;
        Ok(())
    }

    pub fn test_stream_thumbnail_completes_without_image() -> VlcResult<()> {
        let core = InputItemCore::new_stream(
            Some("https://example.com/live"),
            Some("Live stream"),
            INPUT_DURATION_INDEFINITE,
        );
        let item = VlcInputItem::from_core(Some(core), 12)
            .ok_or_else(|| VlcError::Generic("expected stream item".into()))?;
        let appkit = AppKitTestState::default();
        let thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(thumb.is_none(), "stream thumbnail should be None")?;
        Ok(())
    }

    pub fn test_local_thumbnail_completes() -> VlcResult<()> {
        let mut appkit = AppKitTestState::default();
        appkit.reset();

        let core = InputItemCore::new_file(
            Some("file:///tmp/VLCInputItemThumbnailTest.txt"),
            Some("Thumbnail Test"),
            INPUT_DURATION_UNSET,
            ITEM_LOCAL,
        );
        let item = VlcInputItem::from_core(Some(core), 13)
            .ok_or_else(|| VlcError::Generic("expected local file item".into()))?;

        let test_image = TestImage::new(1.0, 1.0, "test_image");
        appkit.set_workspace_image(Some(test_image.clone()));
        let ws_thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(
            ws_thumb.as_ref() == Some(&test_image),
            "workspace thumbnail mismatch",
        )?;

        appkit.set_workspace_image(None);
        appkit.set_quick_look_image(Some(test_image.clone()));
        let ql_thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(
            ql_thumb.as_ref() == Some(&test_image),
            "Quick Look thumbnail mismatch",
        )?;

        appkit.set_quick_look_image(None);
        let empty_thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(empty_thumb.is_none(), "empty thumbnail should be None")?;

        appkit.reset();
        Ok(())
    }

    pub fn test_local_file_operations_use_their_application_services() -> VlcResult<()> {
        let mut appkit = AppKitTestState::default();
        appkit.reset();

        let item = VlcInputItem::input_item_from_url("file:///tmp/VLCInputItemTest.mkv", 14)
            .ok_or_else(|| VlcError::Generic("expected file item".into()))?;

        item.move_to_trash(&mut appkit);
        Self::check(appkit.did_reload, "move_to_trash should trigger reload")?;

        item.reveal_in_finder(&mut appkit);
        Self::check(appkit.did_reveal, "reveal_in_finder should trigger reveal")?;

        appkit.reset();
        Ok(())
    }

    pub fn test_missing_uri_short_circuits_local_operations() -> VlcResult<()> {
        let core = InputItemCore::new(None, Some("No URI"));
        let item = VlcInputItem::from_core(Some(core), 15)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;

        Self::check(item.path().is_empty(), "missing URI path should be empty")?;
        Self::check(item.finder_tags().is_none(), "missing URI finderTags")?;

        let appkit = AppKitTestState::default();
        let thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(thumb.is_none(), "missing URI thumbnail should be None")?;
        Ok(())
    }

    pub fn test_malformed_local_uri_produces_no_finder_tags() -> VlcResult<()> {
        let core = InputItemCore::new_file(
            Some("file://["),
            Some("Malformed"),
            INPUT_DURATION_UNSET,
            ITEM_LOCAL,
        );
        let item = VlcInputItem::from_core(Some(core), 16)
            .ok_or_else(|| VlcError::Generic("expected item".into()))?;

        Self::check(item.path().is_empty(), "malformed URI path should be empty")?;
        Self::check(item.finder_tags().is_none(), "malformed URI finderTags")?;

        let appkit = AppKitTestState::default();
        let thumb = item.thumbnail_with_size(ThumbnailSize::new(128.0, 128.0), &appkit);
        Self::check(thumb.is_none(), "malformed URI thumbnail should be None")?;
        Ok(())
    }

    pub fn test_writing_metadata_for_stream_fails_without_touching_the_filesystem() -> VlcResult<()>
    {
        let core = InputItemCore::new_stream(
            Some("https://example.com/live"),
            Some("Live stream"),
            INPUT_DURATION_INDEFINITE,
        );
        let item = VlcInputItem::from_core(Some(core), 17)
            .ok_or_else(|| VlcError::Generic("expected stream item".into()))?;

        Self::check(
            item.write_metadata_to_file() != VLC_SUCCESS,
            "write_metadata_to_file on stream must not return VLC_SUCCESS",
        )?;
        Ok(())
    }

    pub fn test_common_input_item_data() -> VlcResult<()> {
        Self::check(
            common_input_item_data(&[]) == CommonInputItemData::Empty,
            "empty input should yield Empty",
        )?;

        let first = VlcInputItem::from_core(Some(Self::new_file_input_item()), 18)
            .ok_or_else(|| VlcError::Generic("expected first item".into()))?;
        Self::check(
            common_input_item_data(&[&first]) == CommonInputItemData::SingleItem(first.clone()),
            "single item should yield SingleItem",
        )?;

        let mut second = VlcInputItem::from_core(Some(Self::new_file_input_item()), 19)
            .ok_or_else(|| VlcError::Generic("expected second item".into()))?;

        let CommonInputItemData::Properties(common_data) =
            common_input_item_data(&[&first, &second])
        else {
            return Err(VlcError::Generic("expected Properties map".into()));
        };
        Self::check(
            common_data.get("MRL").map(String::as_str) == Some(first.mrl()),
            "common MRL mismatch",
        )?;
        Self::check(
            common_data.get("title").map(String::as_str) == Some(first.title()),
            "common title mismatch",
        )?;
        Self::check(
            common_data.get("artist").map(String::as_str) == Some(""),
            "common empty artist mismatch",
        )?;
        Self::check(
            common_data.get("artworkURL").map(String::as_str) == Some(""),
            "common empty artworkURL mismatch",
        )?;

        second.set_artist("Different artist");
        second.set_artwork_url(Some("https://example.com/art.jpg"));
        let CommonInputItemData::Properties(common_data) =
            common_input_item_data(&[&first, &second])
        else {
            return Err(VlcError::Generic("expected Properties map".into()));
        };
        Self::check(
            common_data.get("artist").map(String::as_str)
                == Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING),
            "differing artist mismatch",
        )?;
        Self::check(
            common_data.get("artworkURL").map(String::as_str)
                == Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING),
            "differing artworkURL mismatch",
        )?;
        Ok(())
    }

    pub fn test_common_input_item_data_marks_every_differing_string_property() -> VlcResult<()> {
        let first = VlcInputItem::from_core(Some(Self::new_file_input_item()), 20)
            .ok_or_else(|| VlcError::Generic("expected first item".into()))?;

        let mut second_core = InputItemCore::new_file(
            Some("file:///tmp/Other.mp4"),
            Some("Other Name"),
            vlc_tick_from_sec(123),
            ITEM_LOCAL,
        );
        second_core.set_title("Other Title");
        second_core.set_artist("Other Artist");
        second_core.set_album("Other Album");
        second_core.set_track_number("9");
        second_core.set_track_total("11");
        second_core.set_genre("Other Genre");
        second_core.set_date("2027");
        second_core.set_episode("4");
        second_core.set_actors("Other Actor");
        second_core.set_director("Other Director");
        second_core.set_show_name("Other Show");
        second_core.set_copyright("Other Copyright");
        second_core.set_publisher("Other Publisher");
        second_core.set_now_playing("Other Now Playing");
        second_core.set_language("de");
        second_core.set_description("Other Description");
        second_core.set_encoded_by("Other Encoder");
        second_core.set_artwork_url(Some("https://example.com/other-art.jpg"));
        second_core.set_track_id("other-track-id");

        let second = VlcInputItem::from_core(Some(second_core), 21)
            .ok_or_else(|| VlcError::Generic("expected second item".into()))?;

        let CommonInputItemData::Properties(common_data) =
            common_input_item_data(&[&first, &second, &second])
        else {
            return Err(VlcError::Generic("expected Properties map".into()));
        };

        for property in COMMON_PROPERTY_NAMES {
            Self::check(
                common_data.get(property).map(String::as_str)
                    == Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING),
                property,
            )?;
        }
        Ok(())
    }

    pub fn test_rejects_nil_input_item() -> VlcResult<()> {
        Self::check(
            VlcInputItem::from_core(None, 22).is_none(),
            "nil input item must return None",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_metadata_and_lyrics_tests() {
        VlcInputItemTestSuite::test_initialization_maps_core_properties().unwrap();
        VlcInputItemTestSuite::test_synchronized_lyrics_follow_metadata_changes().unwrap();
        VlcInputItemTestSuite::test_metadata_setters_update_core_item().unwrap();
        VlcInputItemTestSuite::test_default_values_and_title_fallback().unwrap();
        VlcInputItemTestSuite::test_rejects_nil_input_item().unwrap();
    }

    #[test]
    fn parsing_notifications_and_subtree_tests() {
        VlcInputItemTestSuite::test_cancel_parsing_without_parser().unwrap();
        VlcInputItemTestSuite::test_parsing_ended_posts_success_and_failure_notifications()
            .unwrap();
        VlcInputItemTestSuite::test_subtree_replacement_posts_notifications().unwrap();
    }

    #[test]
    fn url_stream_thumbnails_and_local_ops_tests() {
        VlcInputItemTestSuite::test_url_factory_and_radio_country_code().unwrap();
        VlcInputItemTestSuite::test_stream_and_artwork_state().unwrap();
        VlcInputItemTestSuite::test_stream_thumbnail_completes_without_image().unwrap();
        VlcInputItemTestSuite::test_local_thumbnail_completes().unwrap();
        VlcInputItemTestSuite::test_local_file_operations_use_their_application_services().unwrap();
        VlcInputItemTestSuite::test_missing_uri_short_circuits_local_operations().unwrap();
        VlcInputItemTestSuite::test_malformed_local_uri_produces_no_finder_tags().unwrap();
        VlcInputItemTestSuite::test_writing_metadata_for_stream_fails_without_touching_the_filesystem()
            .unwrap();
    }

    #[test]
    fn common_input_item_data_and_full_suite_tests() {
        VlcInputItemTestSuite::test_common_input_item_data().unwrap();
        VlcInputItemTestSuite::test_common_input_item_data_marks_every_differing_string_property()
            .unwrap();
        VlcInputItemTestSuite::run_all().unwrap();
    }
}
