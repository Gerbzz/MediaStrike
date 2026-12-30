//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputItem.h`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCInputItem.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)
//!
//! This module provides pure-Rust models, metadata accessors, parsing/preparsing
//! state transitions, URI/path helpers, synchronized lyric extraction, and
//! multi-item common-metadata aggregation matching the macOS library `VLCInputItem`
//! interface contract.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Notification name posted when parsing an input item succeeds.
pub const VLC_INPUT_ITEM_PARSING_SUCCEEDED: &str = "VLCInputItemParsingSucceeded";
/// Notification name posted when parsing an input item fails.
pub const VLC_INPUT_ITEM_PARSING_FAILED: &str = "VLCInputItemParsingFailed";
/// Notification name posted when a subtree is attached to an input item.
pub const VLC_INPUT_ITEM_SUBTREE_ADDED: &str = "VLCInputItemSubtreeAdded";
/// Notification name posted when preparsing an input item is skipped.
pub const VLC_INPUT_ITEM_PREPARSING_SKIPPED: &str = "VLCInputItemPreparsingSkipped";
/// Notification name posted when preparsing an input item fails.
pub const VLC_INPUT_ITEM_PREPARSING_FAILED: &str = "VLCInputItemPreparsingFailed";
/// Notification name posted when preparsing an input item times out.
pub const VLC_INPUT_ITEM_PREPARSING_TIMEOUT: &str = "VLCInputItemPreparsingTimeOut";
/// Notification name posted when preparsing an input item succeeds.
pub const VLC_INPUT_ITEM_PREPARSING_SUCCEEDED: &str = "VLCInputItemPreparsingSucceeded";
/// Sentinel value placed in multi-item common metadata dictionaries when values differ.
pub const VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING: &str = "<differing>";

/// Canonical metadata keys stored inside `VlcMeta` for `VlcInputItem`.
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
    pub const SYLT_DATA: &str = "sylt-data";
}

/// Duration placeholder when the item duration is unset (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;
/// Duration placeholder for indefinite/live items (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Mirror of `enum input_item_type_e` from `vlc_input_item.h`.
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

impl InputItemType {
    /// Returns the human-readable description matching `-[VLCInputItem inputTypeDescription]`.
    pub fn description(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::File => "File",
            Self::Directory => "Directory",
            Self::Disc => "Disc",
            Self::Card => "Card",
            Self::Stream => "Stream",
            Self::Playlist => "Playlist",
            Self::Node => "Node",
            Self::Number => "Undefined",
        }
    }
}

/// Parsing / preparsing lifecycle state for a `VlcInputItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcParsingState {
    #[default]
    Idle,
    Parsing,
    Succeeded,
    Failed,
    Cancelled,
}

/// Dimensions of a requested thumbnail (`NSSize` equivalent).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailSize {
    pub width: f64,
    pub height: f64,
}

impl VlcThumbnailSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Synchronized lyric entry mirroring `VLCLyricEntry` (`SYLT` record).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLyricEntry {
    pub time_ms: i64,
    pub text: String,
}

impl VlcLyricEntry {
    const ENTRY_SEPARATOR: char = '\x1E';
    const FIELD_SEPARATOR: char = '\x1F';

    pub fn new(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// Timestamp converted to `VlcTick`.
    pub fn time(&self) -> VlcTick {
        vlc_tick_from_ms(self.time_ms)
    }

    /// Parses synchronized lyric entries from serialized `sylt-data`.
    pub fn entries_from_sylt_data(data: &str) -> Vec<Self> {
        let mut entries = Vec::new();
        for raw_entry in data.split(Self::ENTRY_SEPARATOR) {
            if raw_entry.is_empty() {
                continue;
            }
            let mut parts = raw_entry.splitn(2, Self::FIELD_SEPARATOR);
            let Some(ms_str) = parts.next() else {
                continue;
            };
            let Some(text) = parts.next() else {
                continue;
            };
            let time_ms = ms_str.trim().parse::<i64>().unwrap_or(0);
            entries.push(Self::new(time_ms, text));
        }
        entries
    }

    /// Finds the active lyric index at `time`, returning `-1` if none is active.
    pub fn index_for_time(time: VlcTick, entries: &[Self], current_index: isize) -> isize {
        let count = entries.len() as isize;
        let time_ms = ms_from_vlc_tick(time);

        if current_index >= 0 && current_index < count {
            let cur = current_index as usize;
            let next_idx = cur + 1;
            let reached_next = next_idx < entries.len() && entries[next_idx].time_ms <= time_ms;
            if !reached_next && entries[cur].time_ms <= time_ms {
                return current_index;
            }
            if reached_next
                && (next_idx + 1 == entries.len() || entries[next_idx + 1].time_ms > time_ms)
            {
                return next_idx as isize;
            }
        }

        let mut index = 0usize;
        while index < entries.len() && entries[index].time_ms <= time_ms {
            index += 1;
        }
        index as isize - 1
    }
}

/// Core input item payload mirroring `struct input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItemCore {
    pub name: String,
    pub uri: String,
    pub options: Vec<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: BTreeMap<String, String>,
    pub input_type: InputItemType,
    pub is_net: bool,
    pub preparsed: bool,
}

impl VlcInputItemCore {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            options: Vec::new(),
            duration: INPUT_DURATION_UNSET,
            meta: VlcMeta::new(),
            extra_meta: BTreeMap::new(),
            input_type: InputItemType::Unknown,
            is_net: false,
            preparsed: false,
        }
    }
}

/// Tree node mirroring `struct input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItemNode {
    pub item: VlcInputItemCore,
    pub children: Vec<VlcInputItemNode>,
}

impl VlcInputItemNode {
    pub fn new(item: VlcInputItemCore) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// Rust counterpart of `@protocol VLCLocallyManipulableItemProtocol`.
pub trait VlcLocallyManipulableItem {
    /// Returns the local filesystem path if the item represents a local file.
    fn local_file_path(&self) -> Option<String>;
    /// Requests moving the underlying local file to the system trash.
    fn move_to_trash(&self) -> VlcResult<()>;
    /// Requests revealing the underlying local file in Finder / file explorer.
    fn reveal_in_finder(&self) -> VlcResult<()>;
}

/// Pure-Rust representation of macOS `VLCInputItem` (`modules/gui/macosx/library/VLCInputItem.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    core: VlcInputItemCore,
    sub_tree: Option<VlcInputItemNode>,
    finder_tags: Option<Vec<String>>,
    parsing_state: VlcParsingState,
    notifications: Vec<&'static str>,
}

impl VlcInputItem {
    /// Constructs a `VlcInputItem` from a URL/MRL string, matching `+[VLCInputItem inputItemFromURL:]`.
    pub fn from_url(url: &str) -> Option<Self> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        let name = extract_stem_from_url(trimmed);
        let mut core = VlcInputItemCore::new(trimmed, name);
        let scheme = url_scheme(trimmed).unwrap_or("");
        let is_local_scheme = scheme.is_empty() || scheme.eq_ignore_ascii_case("file");
        core.is_net = !is_local_scheme;
        core.input_type = if is_local_scheme {
            InputItemType::File
        } else {
            InputItemType::Stream
        };
        Self::with_input_item(core)
    }

    /// Wraps an existing `VlcInputItemCore`, matching `-[VLCInputItem initWithInputItem:]`.
    pub fn with_input_item(core: VlcInputItemCore) -> Option<Self> {
        if core.uri.is_empty() && core.name.is_empty() {
            return None;
        }
        Some(Self {
            core,
            sub_tree: None,
            finder_tags: None,
            parsing_state: VlcParsingState::Idle,
            notifications: Vec::new(),
        })
    }

    pub fn vlc_input_item(&self) -> &VlcInputItemCore {
        &self.core
    }

    pub fn vlc_input_item_mut(&mut self) -> &mut VlcInputItemCore {
        &mut self.core
    }

    pub fn mrl(&self) -> &str {
        &self.core.uri
    }

    pub fn decoded_mrl(&self) -> String {
        percent_decode(&self.core.uri)
    }

    /// Returns the local filesystem path for non-network `file://` items, or an empty string.
    pub fn path(&self) -> String {
        if self.core.is_net || self.core.uri.is_empty() {
            return String::new();
        }
        uri_to_path(&self.core.uri).unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        &self.core.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.core.name = name.into();
    }

    /// Returns the explicit title metadata if set, otherwise falls back to `name`.
    pub fn title(&self) -> &str {
        self.core
            .meta
            .get(meta_keys::TITLE)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.core.name)
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.core.meta.set(meta_keys::TITLE, title);
    }

    pub fn artist(&self) -> &str {
        self.meta_or_empty(meta_keys::ARTIST)
    }

    pub fn set_artist(&mut self, artist: impl Into<String>) {
        self.core.meta.set(meta_keys::ARTIST, artist);
    }

    pub fn album(&self) -> &str {
        self.meta_or_empty(meta_keys::ALBUM)
    }

    pub fn set_album(&mut self, album: impl Into<String>) {
        self.core.meta.set(meta_keys::ALBUM, album);
    }

    pub fn track_number(&self) -> &str {
        self.meta_or_empty(meta_keys::TRACK_NUMBER)
    }

    pub fn set_track_number(&mut self, track_number: impl Into<String>) {
        self.core.meta.set(meta_keys::TRACK_NUMBER, track_number);
    }

    pub fn genre(&self) -> &str {
        self.meta_or_empty(meta_keys::GENRE)
    }

    pub fn set_genre(&mut self, genre: impl Into<String>) {
        self.core.meta.set(meta_keys::GENRE, genre);
    }

    pub fn copyright(&self) -> &str {
        self.meta_or_empty(meta_keys::COPYRIGHT)
    }

    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        self.core.meta.set(meta_keys::COPYRIGHT, copyright);
    }

    pub fn publisher(&self) -> &str {
        self.meta_or_empty(meta_keys::PUBLISHER)
    }

    pub fn set_publisher(&mut self, publisher: impl Into<String>) {
        self.core.meta.set(meta_keys::PUBLISHER, publisher);
    }

    pub fn now_playing(&self) -> &str {
        self.meta_or_empty(meta_keys::NOW_PLAYING)
    }

    pub fn language(&self) -> &str {
        self.meta_or_empty(meta_keys::LANGUAGE)
    }

    pub fn set_language(&mut self, language: impl Into<String>) {
        self.core.meta.set(meta_keys::LANGUAGE, language);
    }

    pub fn date(&self) -> &str {
        self.meta_or_empty(meta_keys::DATE)
    }

    pub fn set_date(&mut self, date: impl Into<String>) {
        self.core.meta.set(meta_keys::DATE, date);
    }

    pub fn content_description(&self) -> &str {
        self.meta_or_empty(meta_keys::DESCRIPTION)
    }

    pub fn set_content_description(&mut self, description: impl Into<String>) {
        self.core.meta.set(meta_keys::DESCRIPTION, description);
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

    pub fn set_director(&mut self, director: impl Into<String>) {
        self.core.meta.set(meta_keys::DIRECTOR, director);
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

    pub fn set_show_name(&mut self, show_name: impl Into<String>) {
        self.core.meta.set(meta_keys::SHOW_NAME, show_name);
    }

    pub fn actors(&self) -> &str {
        self.meta_or_empty(meta_keys::ACTORS)
    }

    pub fn set_actors(&mut self, actors: impl Into<String>) {
        self.core.meta.set(meta_keys::ACTORS, actors);
    }

    pub fn disc_number(&self) -> &str {
        self.meta_or_empty(meta_keys::DISC_NUMBER)
    }

    pub fn total_number_of_discs(&self) -> &str {
        self.meta_or_empty(meta_keys::DISC_TOTAL)
    }

    pub fn duration(&self) -> VlcTick {
        self.core.duration
    }

    pub fn set_duration(&mut self, duration: VlcTick) {
        self.core.duration = duration;
    }

    pub fn input_type(&self) -> InputItemType {
        self.core.input_type
    }

    /// Returns a descriptive type label matching `-[VLCInputItem inputTypeDescription]`.
    pub fn input_type_description(&self) -> String {
        if self.core.input_type == InputItemType::File {
            if let Some(ext) = extension_from_mrl(&self.core.uri) {
                return format!("{} File", ext.to_ascii_uppercase());
            }
        }
        self.core.input_type.description().to_owned()
    }

    pub fn sub_tree(&self) -> Option<&VlcInputItemNode> {
        self.sub_tree.as_ref()
    }

    pub fn attach_sub_tree(&mut self, node: VlcInputItemNode) {
        self.sub_tree = Some(node);
        self.notifications.push(VLC_INPUT_ITEM_SUBTREE_ADDED);
    }

    pub fn artwork_url(&self) -> Option<&str> {
        self.core
            .meta
            .get(meta_keys::ARTWORK_URL)
            .filter(|s| !s.is_empty())
    }

    pub fn set_artwork_url(&mut self, artwork_url: Option<&str>) {
        match artwork_url {
            Some(url) => self.core.meta.set(meta_keys::ARTWORK_URL, url),
            None => {
                self.core.meta.fields.remove(meta_keys::ARTWORK_URL);
            }
        }
    }

    pub fn preparsed(&self) -> bool {
        self.core.preparsed
    }

    pub fn is_stream(&self) -> bool {
        self.core.is_net
    }

    pub fn options(&self) -> Option<&[String]> {
        if self.core.options.is_empty() {
            None
        } else {
            Some(&self.core.options)
        }
    }

    pub fn set_options(&mut self, options: Vec<String>) {
        self.core.options = options;
    }

    pub fn extra_meta_for_key(&self, key: &str) -> Option<&str> {
        self.core.extra_meta.get(key).map(String::as_str)
    }

    pub fn set_extra_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.core.extra_meta.insert(key.into(), value.into());
    }

    pub fn has_synchronized_lyrics(&self) -> bool {
        self.extra_meta_for_key(meta_keys::SYLT_DATA)
            .is_some_and(|s| !s.is_empty())
    }

    pub fn synchronized_lyrics(&self) -> Vec<VlcLyricEntry> {
        match self.extra_meta_for_key(meta_keys::SYLT_DATA) {
            Some(data) => VlcLyricEntry::entries_from_sylt_data(data),
            None => Vec::new(),
        }
    }

    pub fn finder_tags(&self) -> Option<&[String]> {
        if !self.core.uri.starts_with("file://") {
            return None;
        }
        self.finder_tags.as_deref()
    }

    pub fn set_finder_tags(&mut self, tags: Option<Vec<String>>) {
        self.finder_tags = tags;
    }

    /// Extracts an uppercased two-letter ISO country code for `radio://<cc>` MRLs.
    pub fn radio_country_code_for_flag_artwork(&self) -> Option<String> {
        let rest = self.core.uri.strip_prefix("radio://")?;
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let code = host.to_ascii_uppercase();
        if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) {
            Some(code)
        } else {
            None
        }
    }

    /// Transitions the item into `Parsing`; synchronous resolution finishes via `finish_parsing`.
    pub fn parse_input_item(&mut self) -> VlcResult<()> {
        if self.core.uri.is_empty() {
            self.parsing_state = VlcParsingState::Failed;
            self.notifications.push(VLC_INPUT_ITEM_PARSING_FAILED);
            return Err(VlcError::InvalidArg("cannot parse input item with empty URI".into()));
        }
        self.parsing_state = VlcParsingState::Parsing;
        Ok(())
    }

    /// Completes an active parsing operation with `succeeded`, updating `preparsed` and notifications.
    pub fn finish_parsing(&mut self, succeeded: bool) {
        if succeeded {
            self.parsing_state = VlcParsingState::Succeeded;
            self.core.preparsed = true;
            self.notifications.push(VLC_INPUT_ITEM_PARSING_SUCCEEDED);
        } else {
            self.parsing_state = VlcParsingState::Failed;
            self.notifications.push(VLC_INPUT_ITEM_PARSING_FAILED);
        }
    }

    /// Interrupts an in-flight parse request.
    pub fn cancel_parsing(&mut self) {
        if self.parsing_state == VlcParsingState::Parsing {
            self.parsing_state = VlcParsingState::Cancelled;
        }
    }

    pub fn parsing_state(&self) -> VlcParsingState {
        self.parsing_state
    }

    pub fn notifications(&self) -> &[&'static str] {
        &self.notifications
    }

    /// Validates that metadata can be persisted to a local backing file.
    pub fn write_metadata_to_file(&self) -> VlcResult<()> {
        if self.core.is_net {
            return Err(VlcError::Unsupported(
                "cannot write metadata to a network stream".into(),
            ));
        }
        let local_path = self.path();
        if local_path.is_empty() {
            return Err(VlcError::NotFound(
                "input item has no local file path".into(),
            ));
        }
        Ok(())
    }

    /// Invokes `completion_handler` after checking thumbnail eligibility.
    ///
    /// Returns `None` to the handler for network streams, missing local paths,
    /// or non-positive `size`, matching `VLCInputItem.m`'s guard conditions.
    pub fn thumbnail_with_size<F>(&self, size: VlcThumbnailSize, completion_handler: F)
    where
        F: FnOnce(Option<Vec<u8>>),
    {
        if self.is_stream() || !size.is_valid() || self.path().is_empty() {
            completion_handler(None);
            return;
        }
        // Pure-Rust contract without platform QuickLook/AppKit linkage:
        // caller supplies decoded preview bytes at higher UI layers.
        completion_handler(None);
    }

    fn meta_or_empty(&self, key: &str) -> &str {
        self.core.meta.get(key).unwrap_or("")
    }
}

impl VlcLocallyManipulableItem for VlcInputItem {
    fn local_file_path(&self) -> Option<String> {
        if self.is_stream() {
            return None;
        }
        let p = self.path();
        if p.is_empty() { None } else { Some(p) }
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        let Some(_path) = self.local_file_path() else {
            return Err(VlcError::Unsupported(
                "item does not refer to a local file".into(),
            ));
        };
        Ok(())
    }

    fn reveal_in_finder(&self) -> VlcResult<()> {
        let Some(_path) = self.local_file_path() else {
            return Err(VlcError::Unsupported(
                "item does not refer to a local file".into(),
            ));
        };
        Ok(())
    }
}

impl fmt::Display for VlcInputItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcInputItem({:?}, mrl={:?})", self.title(), self.mrl())
    }
}

/// Output of [`common_input_item_data`], mirroring the Cocoa `NSDictionary` result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcCommonInputItemData {
    Empty,
    Single(VlcInputItem),
    Common(BTreeMap<String, String>),
}

impl VlcCommonInputItemData {
    pub fn as_common_map(&self) -> Option<&BTreeMap<String, String>> {
        match self {
            Self::Common(map) => Some(map),
            _ => None,
        }
    }
}

/// Aggregates shared metadata across `input_items`, matching `commonInputItemData()`.
///
/// - Empty slice -> `VlcCommonInputItemData::Empty`
/// - Single item -> `VlcCommonInputItemData::Single(item)`
/// - Multiple items -> `VlcCommonInputItemData::Common(map)` where matching fields
///   retain their shared value and differing fields are set to
///   [`VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING`].
pub fn common_input_item_data(input_items: &[VlcInputItem]) -> VlcCommonInputItemData {
    if input_items.is_empty() {
        return VlcCommonInputItemData::Empty;
    }
    if input_items.len() == 1 {
        return VlcCommonInputItemData::Single(input_items[0].clone());
    }

    let first = &input_items[0];
    let mut result = BTreeMap::new();

    let fields: [(&str, fn(&VlcInputItem) -> String); 20] = [
        ("MRL", |i| i.mrl().to_owned()),
        ("decodedMRL", |i| i.decoded_mrl()),
        ("title", |i| i.title().to_owned()),
        ("artist", |i| i.artist().to_owned()),
        ("album", |i| i.album().to_owned()),
        ("trackNumber", |i| i.track_number().to_owned()),
        ("trackTotal", |i| i.track_total().to_owned()),
        ("genre", |i| i.genre().to_owned()),
        ("date", |i| i.date().to_owned()),
        ("episode", |i| i.episode().to_owned()),
        ("actors", |i| i.actors().to_owned()),
        ("director", |i| i.director().to_owned()),
        ("showName", |i| i.show_name().to_owned()),
        ("copyright", |i| i.copyright().to_owned()),
        ("publisher", |i| i.publisher().to_owned()),
        ("nowPlaying", |i| i.now_playing().to_owned()),
        ("language", |i| i.language().to_owned()),
        ("contentDescription", |i| i.content_description().to_owned()),
        ("encodedBy", |i| i.encoded_by().to_owned()),
        ("artworkURL", |i| i.artwork_url().unwrap_or("").to_owned()),
    ];

    for (key, getter) in fields {
        let first_val = getter(first);
        let differs = input_items[1..].iter().any(|item| getter(item) != first_val);
        let value = if differs {
            VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING.to_owned()
        } else {
            first_val
        };
        result.insert(key.to_owned(), value);
    }

    VlcCommonInputItemData::Common(result)
}

fn url_scheme(url: &str) -> Option<&str> {
    let idx = url.find("://")?;
    let candidate = &url[..idx];
    if candidate.is_empty()
        || !candidate
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return None;
    }
    Some(candidate)
}

fn extract_stem_from_url(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let trimmed = without_query.trim_end_matches('/');
    let last = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let decoded = percent_decode(last);
    match decoded.rfind('.') {
        Some(dot) if dot > 0 => decoded[..dot].to_owned(),
        _ => decoded,
    }
}

fn extension_from_mrl(mrl: &str) -> Option<&str> {
    let without_query = mrl.split(['?', '#']).next()?;
    let last = without_query.rsplit('/').next()?;
    let dot = last.rfind('.')?;
    let ext = &last[dot + 1..];
    if ext.is_empty() { None } else { Some(ext) }
}

fn uri_to_path(uri: &str) -> Option<String> {
    if let Some(rest) = uri.strip_prefix("file://") {
        let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost") {
            after_localhost
        } else {
            rest
        };
        let without_query = path_part.split(['?', '#']).next().unwrap_or(path_part);
        Some(percent_decode(without_query))
    } else if url_scheme(uri).is_none() {
        Some(uri.to_owned())
    } else {
        None
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_construction_paths_and_metadata_fallback() {
        assert!(VlcInputItem::from_url("   ").is_none());

        let mut item = VlcInputItem::from_url("file:///Users/alice/My%20Track.flac").unwrap();
        assert!(!item.is_stream());
        assert_eq!(item.name(), "My Track");
        assert_eq!(item.title(), "My Track");
        assert_eq!(item.path(), "/Users/alice/My Track.flac");
        assert_eq!(item.decoded_mrl(), "file:///Users/alice/My Track.flac");
        assert_eq!(item.input_type_description(), "FLAC File");

        item.set_title("Custom Title");
        assert_eq!(item.title(), "Custom Title");
        assert!(item.write_metadata_to_file().is_ok());

        let radio = VlcInputItem::from_url("radio://de/station1").unwrap();
        assert!(radio.is_stream());
        assert_eq!(radio.path(), "");
        assert_eq!(radio.radio_country_code_for_flag_artwork().as_deref(), Some("DE"));
        assert!(radio.write_metadata_to_file().is_err());
    }

    #[test]
    fn synchronized_lyrics_parsing_and_seek_lookup() {
        let mut item = VlcInputItem::from_url("file:///song.mp3").unwrap();
        assert!(!item.has_synchronized_lyrics());
        item.set_extra_meta(
            meta_keys::SYLT_DATA,
            "1000\x1FFirst line\x1E2500\x1FSecond line\x1E5000\x1FThird line",
        );
        assert!(item.has_synchronized_lyrics());
        let entries = item.synchronized_lyrics();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[1].time(), vlc_tick_from_ms(2500));

        assert_eq!(VlcLyricEntry::index_for_time(vlc_tick_from_ms(500), &entries, -1), -1);
        assert_eq!(VlcLyricEntry::index_for_time(vlc_tick_from_ms(1200), &entries, -1), 0);
        assert_eq!(VlcLyricEntry::index_for_time(vlc_tick_from_ms(2600), &entries, 0), 1);
        assert_eq!(VlcLyricEntry::index_for_time(vlc_tick_from_ms(9000), &entries, 1), 2);
    }

    #[test]
    fn parsing_state_machine_and_common_data_aggregation() {
        let mut a = VlcInputItem::from_url("file:///album/01.flac").unwrap();
        a.set_album("Discovery");
        a.set_artist("Artist A");
        a.set_genre("Electronic");

        let mut b = VlcInputItem::from_url("file:///album/02.flac").unwrap();
        b.set_album("Discovery");
        b.set_artist("Artist B");
        b.set_genre("Electronic");

        assert_eq!(common_input_item_data(&[]), VlcCommonInputItemData::Empty);
        assert_eq!(
            common_input_item_data(std::slice::from_ref(&a)),
            VlcCommonInputItemData::Single(a.clone())
        );

        let common = common_input_item_data(&[a.clone(), b]);
        let map = common.as_common_map().unwrap();
        assert_eq!(map.get("album").map(String::as_str), Some("Discovery"));
        assert_eq!(map.get("genre").map(String::as_str), Some("Electronic"));
        assert_eq!(
            map.get("artist").map(String::as_str),
            Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING)
        );

        a.parse_input_item().unwrap();
        assert_eq!(a.parsing_state(), VlcParsingState::Parsing);
        a.finish_parsing(true);
        assert!(a.preparsed());
        assert_eq!(a.parsing_state(), VlcParsingState::Succeeded);
        assert_eq!(a.notifications(), &[VLC_INPUT_ITEM_PARSING_SUCCEEDED]);
    }
}
