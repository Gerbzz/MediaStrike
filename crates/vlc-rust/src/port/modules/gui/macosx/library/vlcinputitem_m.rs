//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputItem.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCInputItem.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the macOS library input item wrapper (`VlcInputItem`), metadata getters/setters,
//! URI/MRL/local-path resolution, SYLT synchronized lyric parsing, radio flag country-code
//! extraction, parser/subtree notification state machine, and `common_input_item_data`
//! aggregation across multiple selected items.

use std::collections::HashMap;

use crate::prelude::*;

/// Notification emitted when asynchronous input item parsing finishes successfully.
pub const VLC_INPUT_ITEM_PARSING_SUCCEEDED: &str = "VLCInputItemParsingSucceeded";
/// Notification emitted when asynchronous input item parsing fails.
pub const VLC_INPUT_ITEM_PARSING_FAILED: &str = "VLCInputItemParsingFailed";
/// Notification emitted when a subtree of child input items is attached.
pub const VLC_INPUT_ITEM_SUBTREE_ADDED: &str = "VLCInputItemSubtreeAdded";
/// Placeholder string used by `common_input_item_data` when items disagree on a property.
pub const VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING: &str = "<differing>";

/// Special extra-metadata key storing serialized ID3 SYLT synchronized lyrics.
pub const VLC_INPUT_ITEM_SYLT_DATA_KEY: &str = "sylt-data";

const LYRIC_ENTRY_SEPARATOR: char = '\x1E';
const LYRIC_FIELD_SEPARATOR: char = '\x1F';

/// Standard metadata field keys stored inside `VlcMeta`.
pub mod meta_keys {
    pub const TITLE: &str = "title";
    pub const ARTIST: &str = "artist";
    pub const ALBUM: &str = "album";
    pub const TRACK_NUMBER: &str = "track_number";
    pub const GENRE: &str = "genre";
    pub const COPYRIGHT: &str = "copyright";
    pub const PUBLISHER: &str = "publisher";
    pub const NOW_PLAYING: &str = "now_playing";
    pub const LANGUAGE: &str = "language";
    pub const DATE: &str = "date";
    pub const DESCRIPTION: &str = "description";
    pub const ENCODED_BY: &str = "encoded_by";
    pub const TRACK_ID: &str = "track_id";
    pub const TRACK_TOTAL: &str = "track_total";
    pub const DIRECTOR: &str = "director";
    pub const SEASON: &str = "season";
    pub const EPISODE: &str = "episode";
    pub const SHOW_NAME: &str = "show_name";
    pub const ACTORS: &str = "actors";
    pub const DISC_NUMBER: &str = "disc_number";
    pub const DISC_TOTAL: &str = "disc_total";
    pub const ARTWORK_URL: &str = "artwork_url";
}

/// Core input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
    Number,
}

/// Synchronized lyric entry parsed from `sylt-data` (`VLCLyricEntry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LyricEntry {
    pub time_ms: i64,
    pub text: String,
}

impl LyricEntry {
    /// Creates a new lyric entry with millisecond timestamp and text.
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
    pub fn entries_from_sylt_data(data: Option<&str>) -> Vec<Self> {
        let Some(data) = data else {
            return Vec::new();
        };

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

/// Node in an `input_item_node_t` hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemNode {
    pub item: Option<CoreInputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node wrapping an optional `CoreInputItem`.
    pub fn new(item: Option<CoreInputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item node.
    pub fn append_item(&mut self, item: CoreInputItem) {
        self.children.push(Self::new(Some(item)));
    }

    /// Appends an already constructed child node.
    pub fn append_node(&mut self, node: InputItemNode) {
        self.children.push(node);
    }
}

/// Notification events emitted by `VlcInputItem` during parsing and subtree discovery.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemEvent {
    ParsingSucceeded,
    ParsingFailed,
    SubtreeAdded,
}

impl InputItemEvent {
    /// Returns the upstream macOS notification center name for this event.
    pub const fn notification_name(self) -> &'static str {
        match self {
            Self::ParsingSucceeded => VLC_INPUT_ITEM_PARSING_SUCCEEDED,
            Self::ParsingFailed => VLC_INPUT_ITEM_PARSING_FAILED,
            Self::SubtreeAdded => VLC_INPUT_ITEM_SUBTREE_ADDED,
        }
    }
}

/// Asynchronous parser lifecycle state corresponding to `_p_parserID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ParserState {
    #[default]
    Idle,
    Parsing {
        id: u64,
        interrupted: bool,
    },
    Ended {
        status: i32,
    },
}

/// Pure-Rust representation of `struct input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreInputItem {
    pub name: String,
    pub uri: String,
    pub options: Vec<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
    pub item_type: InputItemType,
    pub is_net: bool,
    pub preparsed: bool,
}

impl Default for CoreInputItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            uri: String::new(),
            options: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            item_type: InputItemType::Unknown,
            is_net: false,
            preparsed: false,
        }
    }
}

impl CoreInputItem {
    /// Creates a new `CoreInputItem` with a URI and display name (`input_item_New`).
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        let uri_str = uri.into();
        let is_net = infer_is_net(&uri_str);
        let item_type = if is_net {
            InputItemType::Stream
        } else if uri_str.starts_with("file://") {
            InputItemType::File
        } else {
            InputItemType::Unknown
        };
        Self {
            name: name.into(),
            uri: uri_str,
            item_type,
            is_net,
            ..Self::default()
        }
    }
}

/// macOS library wrapper around a VLC `CoreInputItem` (`VLCInputItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputItem {
    input_item: CoreInputItem,
    sub_tree: Option<InputItemNode>,
    parser_state: ParserState,
    next_parser_id: u64,
    events: Vec<InputItemEvent>,
    finder_tags: Option<Vec<String>>,
}

impl VlcInputItem {
    /// Constructs a `VlcInputItem` from a URL string (`+inputItemFromURL:`).
    ///
    /// Derives the initial item name from the URL's last path component without its
    /// file extension, matching `[url.lastPathComponent stringByDeletingPathExtension]`.
    pub fn from_url(url: &str) -> VlcResult<Self> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".to_string()));
        }
        let derived_name = last_path_component_without_extension(trimmed);
        let core = CoreInputItem::new(trimmed, derived_name);
        Ok(Self::with_input_item(core))
    }

    /// Wraps an existing `CoreInputItem` (`-initWithInputItem:`).
    pub fn with_input_item(input_item: CoreInputItem) -> Self {
        Self {
            input_item,
            sub_tree: None,
            parser_state: ParserState::Idle,
            next_parser_id: 1,
            events: Vec::new(),
            finder_tags: None,
        }
    }

    /// Returns a shared reference to the underlying `CoreInputItem`.
    pub fn vlc_input_item(&self) -> &CoreInputItem {
        &self.input_item
    }

    /// Returns a mutable reference to the underlying `CoreInputItem`.
    pub fn vlc_input_item_mut(&mut self) -> &mut CoreInputItem {
        &mut self.input_item
    }

    fn string_metadata(&self, key: &str) -> &str {
        self.input_item.meta.get(key).unwrap_or("")
    }

    fn set_string_metadata(&mut self, key: &str, value: impl Into<String>) {
        self.input_item.meta.set(key, value);
    }

    /// Returns the raw item name (`_vlcInputItem->psz_name`).
    pub fn name(&self) -> &str {
        &self.input_item.name
    }

    /// Sets the item name (`input_item_SetName`).
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.input_item.name = name.into();
    }

    /// Returns the title metadata, falling back to `name()` if no title is set.
    pub fn title(&self) -> &str {
        match self.input_item.meta.get(meta_keys::TITLE) {
            Some(t) if !t.is_empty() => t,
            Some(_) => "",
            None => self.name(),
        }
    }

    /// Sets the title metadata (`input_item_SetTitle`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.set_string_metadata(meta_keys::TITLE, title);
    }

    pub fn artist(&self) -> &str {
        self.string_metadata(meta_keys::ARTIST)
    }

    pub fn set_artist(&mut self, artist: impl Into<String>) {
        self.set_string_metadata(meta_keys::ARTIST, artist);
    }

    pub fn album(&self) -> &str {
        self.string_metadata(meta_keys::ALBUM)
    }

    pub fn set_album(&mut self, album_name: impl Into<String>) {
        self.set_string_metadata(meta_keys::ALBUM, album_name);
    }

    pub fn track_number(&self) -> &str {
        self.string_metadata(meta_keys::TRACK_NUMBER)
    }

    pub fn set_track_number(&mut self, track_number: impl Into<String>) {
        self.set_string_metadata(meta_keys::TRACK_NUMBER, track_number);
    }

    pub fn genre(&self) -> &str {
        self.string_metadata(meta_keys::GENRE)
    }

    pub fn set_genre(&mut self, genre: impl Into<String>) {
        self.set_string_metadata(meta_keys::GENRE, genre);
    }

    pub fn copyright(&self) -> &str {
        self.string_metadata(meta_keys::COPYRIGHT)
    }

    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        self.set_string_metadata(meta_keys::COPYRIGHT, copyright);
    }

    pub fn publisher(&self) -> &str {
        self.string_metadata(meta_keys::PUBLISHER)
    }

    pub fn set_publisher(&mut self, publisher: impl Into<String>) {
        self.set_string_metadata(meta_keys::PUBLISHER, publisher);
    }

    pub fn now_playing(&self) -> &str {
        self.string_metadata(meta_keys::NOW_PLAYING)
    }

    pub fn language(&self) -> &str {
        self.string_metadata(meta_keys::LANGUAGE)
    }

    pub fn set_language(&mut self, language: impl Into<String>) {
        self.set_string_metadata(meta_keys::LANGUAGE, language);
    }

    pub fn date(&self) -> &str {
        self.string_metadata(meta_keys::DATE)
    }

    pub fn set_date(&mut self, date: impl Into<String>) {
        self.set_string_metadata(meta_keys::DATE, date);
    }

    pub fn content_description(&self) -> &str {
        self.string_metadata(meta_keys::DESCRIPTION)
    }

    pub fn set_content_description(&mut self, content_description: impl Into<String>) {
        self.set_string_metadata(meta_keys::DESCRIPTION, content_description);
    }

    pub fn encoded_by(&self) -> &str {
        self.string_metadata(meta_keys::ENCODED_BY)
    }

    pub fn track_id(&self) -> &str {
        self.string_metadata(meta_keys::TRACK_ID)
    }

    pub fn track_total(&self) -> &str {
        self.string_metadata(meta_keys::TRACK_TOTAL)
    }

    pub fn director(&self) -> &str {
        self.string_metadata(meta_keys::DIRECTOR)
    }

    pub fn set_director(&mut self, director: impl Into<String>) {
        self.set_string_metadata(meta_keys::DIRECTOR, director);
    }

    pub fn season(&self) -> &str {
        self.string_metadata(meta_keys::SEASON)
    }

    pub fn episode(&self) -> &str {
        self.string_metadata(meta_keys::EPISODE)
    }

    pub fn show_name(&self) -> &str {
        self.string_metadata(meta_keys::SHOW_NAME)
    }

    pub fn set_show_name(&mut self, show_name: impl Into<String>) {
        self.set_string_metadata(meta_keys::SHOW_NAME, show_name);
    }

    pub fn actors(&self) -> &str {
        self.string_metadata(meta_keys::ACTORS)
    }

    pub fn set_actors(&mut self, actors: impl Into<String>) {
        self.set_string_metadata(meta_keys::ACTORS, actors);
    }

    pub fn disc_number(&self) -> &str {
        self.string_metadata(meta_keys::DISC_NUMBER)
    }

    pub fn total_number_of_discs(&self) -> &str {
        self.string_metadata(meta_keys::DISC_TOTAL)
    }

    /// Returns the raw MRL (`_vlcInputItem->psz_uri`).
    pub fn mrl(&self) -> &str {
        &self.input_item.uri
    }

    /// Returns the percent-decoded MRL (`vlc_uri_decode`), or `""` on failure.
    pub fn decoded_mrl(&self) -> String {
        if self.input_item.uri.is_empty() {
            return String::new();
        }
        vlc_uri_decode(&self.input_item.uri).unwrap_or_default()
    }

    /// Returns the local filesystem path for non-network items (`vlc_uri2path`), or `""`.
    pub fn path(&self) -> String {
        if self.input_item.is_net || self.input_item.uri.is_empty() {
            return String::new();
        }
        vlc_uri2path(&self.input_item.uri).unwrap_or_default()
    }

    /// Looks up an extra metadata field by key (`input_item_GetMetaExtra`).
    pub fn extra_meta_for_key(&self, key: &str) -> Option<&str> {
        self.input_item.extra_meta.get(key).map(|s| s.as_str())
    }

    /// Sets an extra metadata field.
    pub fn set_extra_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.input_item.extra_meta.insert(key.into(), value.into());
    }

    /// Returns the raw `"sylt-data"` extra metadata string if present.
    pub fn synchronized_lyrics_data(&self) -> Option<&str> {
        self.extra_meta_for_key(VLC_INPUT_ITEM_SYLT_DATA_KEY)
    }

    /// Returns `true` when non-empty synchronized lyric data is present.
    pub fn has_synchronized_lyrics(&self) -> bool {
        self.synchronized_lyrics_data()
            .is_some_and(|s| !s.is_empty())
    }

    /// Parses and returns all synchronized lyric entries from `sylt-data`.
    pub fn synchronized_lyrics(&self) -> Vec<LyricEntry> {
        LyricEntry::entries_from_sylt_data(self.synchronized_lyrics_data())
    }

    /// Returns the item duration in VLC ticks.
    pub const fn duration(&self) -> VlcTick {
        self.input_item.duration
    }

    /// Returns the input item type (`enum input_item_type_e`).
    pub const fn input_type(&self) -> InputItemType {
        self.input_item.item_type
    }

    /// Returns a human-readable description of `input_type()`.
    ///
    /// Mirrors `-[VLCInputItem inputTypeDescription]` including extension-derived
    /// descriptions for `InputItemType::File`.
    pub fn input_type_description(&self) -> String {
        match self.input_type() {
            InputItemType::Unknown => "Unknown".to_string(),
            InputItemType::File => file_type_description(self.mrl()),
            InputItemType::Directory => "Directory".to_string(),
            InputItemType::Disc => "Disc".to_string(),
            InputItemType::Card => "Card".to_string(),
            InputItemType::Stream => "Stream".to_string(),
            InputItemType::Playlist => "Playlist".to_string(),
            InputItemType::Node => "Node".to_string(),
            InputItemType::Number => "Undefined".to_string(),
        }
    }

    /// Returns the artwork URL string if set.
    pub fn artwork_url(&self) -> Option<&str> {
        self.input_item
            .meta
            .get(meta_keys::ARTWORK_URL)
            .filter(|s| !s.is_empty())
    }

    /// Sets or clears the artwork URL metadata (`input_item_SetArtworkURL`).
    pub fn set_artwork_url(&mut self, artwork_url: Option<&str>) {
        match artwork_url {
            Some(url) if !url.is_empty() => {
                self.input_item.meta.set(meta_keys::ARTWORK_URL, url);
            }
            _ => {
                self.input_item.meta.fields.remove(meta_keys::ARTWORK_URL);
            }
        }
    }

    /// Extracts an uppercase ISO 3166-1 alpha-2 country code from `radio://<CC>` MRLs
    /// when a valid regional-indicator flag emoji can be formed.
    pub fn radio_country_code_for_flag_artwork(&self) -> Option<String> {
        let (scheme, rest) = self.mrl().split_once("://")?;
        if !scheme.eq_ignore_ascii_case("radio") {
            return None;
        }
        let authority = rest.split(['/', '?', '#']).next()?;
        let host = authority
            .rsplit('@')
            .next()?
            .split(':')
            .next()?;
        let upper = host.to_ascii_uppercase();
        if flag_emoji_string_for_country_code(&upper).is_some() {
            Some(upper)
        } else {
            None
        }
    }

    /// Begins or restarts asynchronous parsing (`parseInputItem`), returning the parser ID.
    pub fn parse_input_item(&mut self) -> u64 {
        let id = self.next_parser_id;
        self.next_parser_id = self.next_parser_id.saturating_add(1);
        self.parser_state = ParserState::Parsing {
            id,
            interrupted: false,
        };
        id
    }

    /// Interrupts an active parse if one is running (`cancelParsing`).
    pub fn cancel_parsing(&mut self) -> bool {
        if let ParserState::Parsing { interrupted, .. } = &mut self.parser_state {
            *interrupted = true;
            true
        } else {
            false
        }
    }

    /// Handles parser completion (`parsingEnded:`), recording the corresponding event
    /// and releasing the active parser ID.
    pub fn parsing_ended(&mut self, status: i32) {
        let event = if status != 0 {
            self.input_item.preparsed = true;
            InputItemEvent::ParsingSucceeded
        } else {
            InputItemEvent::ParsingFailed
        };
        self.events.push(event);
        self.parser_state = ParserState::Ended { status };
    }

    /// Returns the current parser state.
    pub const fn parser_state(&self) -> ParserState {
        self.parser_state
    }

    /// Returns whether this item has been preparsed (`input_item_IsPreparsed`).
    pub const fn preparsed(&self) -> bool {
        self.input_item.preparsed
    }

    /// Returns whether this item represents a network stream (`b_net`).
    pub const fn is_stream(&self) -> bool {
        self.input_item.is_net
    }

    /// Attaches a discovered child subtree (`subTreeAdded:`) and records `SubtreeAdded`.
    pub fn sub_tree_added(&mut self, node: InputItemNode) {
        self.sub_tree = Some(node);
        self.events.push(InputItemEvent::SubtreeAdded);
    }

    /// Returns the currently attached subtree, if any.
    pub fn sub_tree(&self) -> Option<&InputItemNode> {
        self.sub_tree.as_ref()
    }

    /// Returns all notification events recorded by this item.
    pub fn events(&self) -> &[InputItemEvent] {
        &self.events
    }

    /// Drains and returns recorded notification events.
    pub fn take_events(&mut self) -> Vec<InputItemEvent> {
        std::mem::take(&mut self.events)
    }

    /// Validates that metadata can be written for this item (`writeMetadataToFile`).
    pub fn write_metadata_to_file(&self) -> VlcResult<()> {
        if self.is_stream() {
            return Err(VlcError::Unsupported(
                "cannot write metadata to a network stream".to_string(),
            ));
        }
        if self.path().is_empty() {
            return Err(VlcError::NotFound(
                "item has no local filesystem path".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns a local `file://` URL if this item is non-stream and has a non-empty path.
    pub fn local_file_url(&self) -> Option<String> {
        if self.is_stream() {
            return None;
        }
        let path = self.path();
        if path.is_empty() {
            return None;
        }
        Some(path_to_file_url(&path))
    }

    /// Returns the configured input options (`_vlcInputItem->ppsz_options`).
    pub fn options(&self) -> &[String] {
        &self.input_item.options
    }

    /// Sets macOS Finder tags associated with a local `file://` item.
    pub fn set_finder_tags(&mut self, tags: Option<Vec<String>>) {
        self.finder_tags = tags;
    }

    /// Returns macOS Finder tags if the MRL has a `file://` scheme (`finderTags`).
    pub fn finder_tags(&self) -> Option<&[String]> {
        if !self.mrl().starts_with("file://") {
            return None;
        }
        self.finder_tags.as_deref()
    }
}

/// Result of `common_input_item_data`, mirroring the Obj-C `NSDictionary<NSString *, id>`
/// return shapes for 0, 1, or 2+ input items.
#[derive(Debug, Clone, PartialEq)]
pub enum CommonInputItemData {
    /// Empty input slice -> `@{}`.
    Empty,
    /// Single item -> `@{@"inputItem": firstInputItem}`.
    Single(VlcInputItem),
    /// Multiple items -> map of common property values or `"<differing>"`.
    Multiple(HashMap<String, String>),
}

/// Computes shared metadata across a slice of `VlcInputItem`s (`commonInputItemData`).
///
/// - 0 items: returns `CommonInputItemData::Empty`.
/// - 1 item: returns `CommonInputItemData::Single(item.clone())`.
/// - 2+ items: compares all 20 inspected properties; identical properties keep their value
///   (empty string if unset), while differing properties receive
///   `VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING` (`"<differing>"`).
pub fn common_input_item_data(input_items: &[VlcInputItem]) -> CommonInputItemData {
    if input_items.is_empty() {
        return CommonInputItemData::Empty;
    }
    if input_items.len() == 1 {
        return CommonInputItemData::Single(input_items[0].clone());
    }

    let first = &input_items[0];
    let rest = &input_items[1..];
    let mut common_data = HashMap::with_capacity(20);

    merge_string_prop(&mut common_data, "MRL", first.mrl(), rest, |it| it.mrl());
    merge_owned_prop(
        &mut common_data,
        "decodedMRL",
        first.decoded_mrl(),
        rest,
        |it| it.decoded_mrl(),
    );
    merge_string_prop(&mut common_data, "title", first.title(), rest, |it| {
        it.title()
    });
    merge_string_prop(&mut common_data, "artist", first.artist(), rest, |it| {
        it.artist()
    });
    merge_string_prop(&mut common_data, "album", first.album(), rest, |it| {
        it.album()
    });
    merge_string_prop(
        &mut common_data,
        "trackNumber",
        first.track_number(),
        rest,
        |it| it.track_number(),
    );
    merge_string_prop(
        &mut common_data,
        "trackTotal",
        first.track_total(),
        rest,
        |it| it.track_total(),
    );
    merge_string_prop(&mut common_data, "genre", first.genre(), rest, |it| {
        it.genre()
    });
    merge_string_prop(&mut common_data, "date", first.date(), rest, |it| it.date());
    merge_string_prop(&mut common_data, "episode", first.episode(), rest, |it| {
        it.episode()
    });
    merge_string_prop(&mut common_data, "actors", first.actors(), rest, |it| {
        it.actors()
    });
    merge_string_prop(&mut common_data, "director", first.director(), rest, |it| {
        it.director()
    });
    merge_string_prop(&mut common_data, "showName", first.show_name(), rest, |it| {
        it.show_name()
    });
    merge_string_prop(
        &mut common_data,
        "copyright",
        first.copyright(),
        rest,
        |it| it.copyright(),
    );
    merge_string_prop(
        &mut common_data,
        "publisher",
        first.publisher(),
        rest,
        |it| it.publisher(),
    );
    merge_string_prop(
        &mut common_data,
        "nowPlaying",
        first.now_playing(),
        rest,
        |it| it.now_playing(),
    );
    merge_string_prop(&mut common_data, "language", first.language(), rest, |it| {
        it.language()
    });
    merge_string_prop(
        &mut common_data,
        "contentDescription",
        first.content_description(),
        rest,
        |it| it.content_description(),
    );
    merge_string_prop(
        &mut common_data,
        "encodedBy",
        first.encoded_by(),
        rest,
        |it| it.encoded_by(),
    );

    let first_artwork = first.artwork_url();
    let artwork_differs = rest.iter().any(|it| it.artwork_url() != first_artwork);
    common_data.insert(
        "artworkURL".to_string(),
        if artwork_differs {
            VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING.to_string()
        } else {
            first_artwork.unwrap_or("").to_string()
        },
    );

    CommonInputItemData::Multiple(common_data)
}

fn merge_string_prop<'a, F>(
    out: &mut HashMap<String, String>,
    key: &str,
    first_val: &'a str,
    rest: &'a [VlcInputItem],
    getter: F,
) where
    F: Fn(&'a VlcInputItem) -> &'a str,
{
    let differs = rest.iter().any(|item| getter(item) != first_val);
    out.insert(
        key.to_string(),
        if differs {
            VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING.to_string()
        } else {
            first_val.to_string()
        },
    );
}

fn merge_owned_prop<F>(
    out: &mut HashMap<String, String>,
    key: &str,
    first_val: String,
    rest: &[VlcInputItem],
    getter: F,
) where
    F: Fn(&VlcInputItem) -> String,
{
    let differs = rest.iter().any(|item| getter(item) != first_val);
    out.insert(
        key.to_string(),
        if differs {
            VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING.to_string()
        } else {
            first_val
        },
    );
}

/// Converts an ISO 3166-1 alpha-2 country code into its Unicode flag emoji.
pub fn flag_emoji_string_for_country_code(country_code: &str) -> Option<String> {
    let bytes = country_code.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let mut out = String::with_capacity(8);
    for &b in bytes {
        let upper = b.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return None;
        }
        let scalar = 0x1F1E6_u32 + u32::from(upper - b'A');
        let ch = char::from_u32(scalar)?;
        out.push(ch);
    }
    Some(out)
}

/// Percent-decodes a URI string in UTF-8 (`vlc_uri_decode`).
pub fn vlc_uri_decode(uri: &str) -> Option<String> {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let decoded = (hi << 4) | lo;
                if decoded == 0 {
                    // C strings terminate at NUL; reject embedded NUL bytes.
                    return None;
                }
                out.push(decoded);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Converts a `file://` URI into a local filesystem path (`vlc_uri2path`).
pub fn vlc_uri2path(url: &str) -> Option<String> {
    if url.len() < 7 || !url[..7].eq_ignore_ascii_case("file://") {
        return None;
    }
    let without_scheme = &url[7..];
    let before_query_or_frag = without_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or(without_scheme);

    let path_part = if before_query_or_frag.starts_with('/') {
        before_query_or_frag
    } else if let Some(rest) = strip_ascii_prefix_ignore_case(before_query_or_frag, "localhost/") {
        // Keep leading '/'
        let slash_offset = before_query_or_frag.len() - rest.len() - 1;
        &before_query_or_frag[slash_offset..]
    } else if before_query_or_frag.eq_ignore_ascii_case("localhost") {
        "/"
    } else {
        return None;
    };

    vlc_uri_decode(path_part)
}

fn path_to_file_url(path: &str) -> String {
    let mut out = String::from("file://");
    if !path.starts_with('/') {
        out.push('/');
    }
    for byte in path.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(*byte as char);
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn infer_is_net(uri: &str) -> bool {
    let Some((scheme, _)) = uri.split_once("://") else {
        return false;
    };
    !scheme.eq_ignore_ascii_case("file")
}

fn last_path_component_without_extension(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let trimmed = without_query.trim_end_matches('/');
    let component = trimmed.rsplit('/').next().unwrap_or("");
    if component.is_empty() {
        return String::new();
    }
    match component.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => stem.to_string(),
        _ => component.to_string(),
    }
}

fn file_type_description(mrl: &str) -> String {
    let without_query = mrl.split(['?', '#']).next().unwrap_or(mrl);
    let component = without_query.rsplit('/').next().unwrap_or("");
    let Some((stem, ext)) = component.rsplit_once('.') else {
        return "File".to_string();
    };
    if stem.is_empty() || ext.is_empty() {
        return "File".to_string();
    }
    let lower = ext.to_ascii_lowercase();
    let capitalized = capitalize_ascii(&lower);
    format!("{capitalized} File")
}

fn capitalize_ascii(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    out.push(first.to_ascii_uppercase());
    for c in chars {
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn strip_ascii_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn parse_c_long_long_prefix(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, b) in trimmed.bytes().enumerate() {
        if idx == 0 && (b == b'-' || b == b'+') {
            end = 1;
        } else if b.is_ascii_digit() {
            end = idx + 1;
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_url_and_path_decode_behave_like_vlc() {
        let item = VlcInputItem::from_url("file:///Users/alice/My%20Videos/clip%2001.mp4").unwrap();
        assert_eq!(item.name(), "clip%2001");
        assert_eq!(item.title(), "clip%2001");
        assert_eq!(
            item.decoded_mrl(),
            "file:///Users/alice/My Videos/clip 01.mp4"
        );
        assert_eq!(item.path(), "/Users/alice/My Videos/clip 01.mp4");
        assert!(!item.is_stream());
        assert_eq!(item.input_type(), InputItemType::File);
        assert_eq!(item.input_type_description(), "Mp4 File");
        assert_eq!(
            item.local_file_url().as_deref(),
            Some("file:///Users/alice/My%20Videos/clip%2001.mp4")
        );
    }

    #[test]
    fn title_fallback_and_sylt_lyrics_parsing() {
        let mut item = VlcInputItem::from_url("file:///music/track.flac").unwrap();
        assert_eq!(item.title(), "track");

        item.set_title("Midnight City");
        assert_eq!(item.title(), "Midnight City");

        let sylt = format!(
            "1250{}Line one{}3500{}Line two{}",
            LYRIC_FIELD_SEPARATOR,
            LYRIC_ENTRY_SEPARATOR,
            LYRIC_FIELD_SEPARATOR,
            LYRIC_ENTRY_SEPARATOR
        );
        assert!(!item.has_synchronized_lyrics());
        item.set_extra_meta(VLC_INPUT_ITEM_SYLT_DATA_KEY, sylt);
        assert!(item.has_synchronized_lyrics());

        let lyrics = item.synchronized_lyrics();
        assert_eq!(lyrics.len(), 2);
        assert_eq!(lyrics[0].time_ms, 1250);
        assert_eq!(lyrics[0].time(), vlc_tick_from_ms(1250));
        assert_eq!(lyrics[0].text, "Line one");
        assert_eq!(lyrics[1].time_ms, 3500);
        assert_eq!(lyrics[1].text, "Line two");
    }

    #[test]
    fn radio_country_code_and_parser_state_machine() {
        let mut radio = VlcInputItem::from_url("radio://de.example/stream").unwrap();
        assert!(radio.is_stream());
        assert_eq!(radio.path(), "");
        assert_eq!(radio.local_file_url(), None);
        assert_eq!(radio.radio_country_code_for_flag_artwork(), None);

        let flag_radio = VlcInputItem::from_url("radio://de/station").unwrap();
        assert_eq!(
            flag_radio.radio_country_code_for_flag_artwork().as_deref(),
            Some("DE")
        );

        let pid = radio.parse_input_item();
        assert_eq!(
            radio.parser_state(),
            ParserState::Parsing {
                id: pid,
                interrupted: false
            }
        );
        assert!(radio.cancel_parsing());
        assert_eq!(
            radio.parser_state(),
            ParserState::Parsing {
                id: pid,
                interrupted: true
            }
        );
        radio.parsing_ended(1);
        assert!(radio.preparsed());

        let mut node = InputItemNode::new(None);
        node.append_item(CoreInputItem::new("https://example.org/a.mp3", "A"));
        radio.sub_tree_added(node);
        assert_eq!(radio.sub_tree().unwrap().children.len(), 1);
        assert_eq!(
            radio.events(),
            &[
                InputItemEvent::ParsingSucceeded,
                InputItemEvent::SubtreeAdded
            ]
        );
    }

    #[test]
    fn common_input_item_data_handles_empty_single_and_multiple() {
        assert_eq!(common_input_item_data(&[]), CommonInputItemData::Empty);

        let mut item1 = VlcInputItem::from_url("file:///a.mp3").unwrap();
        item1.set_artist("Same Artist");
        item1.set_album("Album A");
        item1.set_artwork_url(Some("https://example.com/cover.jpg"));

        assert!(matches!(
            common_input_item_data(std::slice::from_ref(&item1)),
            CommonInputItemData::Single(_)
        ));

        let mut item2 = VlcInputItem::from_url("file:///b.mp3").unwrap();
        item2.set_artist("Same Artist");
        item2.set_album("Album B");
        item2.set_artwork_url(Some("https://example.com/cover.jpg"));

        let CommonInputItemData::Multiple(map) = common_input_item_data(&[item1, item2]) else {
            panic!("expected Multiple variant");
        };
        assert_eq!(map.get("artist").map(String::as_str), Some("Same Artist"));
        assert_eq!(
            map.get("album").map(String::as_str),
            Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING)
        );
        assert_eq!(
            map.get("MRL").map(String::as_str),
            Some(VLC_INPUT_ITEM_COMMON_DATA_DIFFERING_FLAG_STRING)
        );
        assert_eq!(
            map.get("artworkURL").map(String::as_str),
            Some("https://example.com/cover.jpg")
        );
    }
}
