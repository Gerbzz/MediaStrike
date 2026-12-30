//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/radio.c`.
//!
//! Online Radio Browser services discovery and `radio://` directory access module.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/radio.c`
//! - Copyright (C) 2025 the VideoLAN team
//! - Authors: Zyad M. Ayad <zyad.moh.1011@gmail.com>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::HashMap;
use std::io::{BufRead, Cursor};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Default Radio Browser API base URL (`DEFAULT_BASE_URL`).
pub const DEFAULT_BASE_URL: &str = "https://radio.videolan.org/";

/// MRL scheme prefix for country directory entries (`MRL_PREFIX`).
pub const MRL_PREFIX: &str = "radio://";

/// Maximum number of CSV fields accepted on a single line (`CSV_MAX_FIELDS`).
pub const CSV_MAX_FIELDS: usize = 100;

/// Number of stations requested per API page (`STATIONS_PAGE_SIZE`).
pub const STATIONS_PAGE_SIZE: usize = 1000;

/// VLC config variable name for the Radio Browser API base URL.
pub const RADIO_BROWSER_BASEURL_VAR: &str = "radio-browser-baseurl";

/// Short name registered by the upstream VLC module descriptor.
pub const MODULE_SHORTNAME: &str = "Radio";

/// Services discovery description (`N_("Radio Browser services discovery")`).
pub const MODULE_DESCRIPTION: &str = "Radio Browser services discovery";

/// Access submodule description (`N_("Radio Browser access")`).
pub const ACCESS_DESCRIPTION: &str = "Radio Browser access";

/// Services discovery probe name and human-readable label.
pub const SD_PROBE_NAME: &str = "radio";
pub const SD_PROBE_LONGNAME: &str = "Radio Browser";

/// Option help strings from `vlc_module_begin()`.
pub const BASE_URL_TEXT: &str = "Radio Browser Api Base URL";
pub const BASE_URL_LONGTEXT: &str =
    "Enter the base URL for the Radio Browser API. The default is https://radio.videolan.org/";

/// Indefinite duration sentinel for live radio streams (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Flag image base URL template (`https://flags.videolan.org/<iso>/flat/64.png`).
pub const FLAG_BASE_URL: &str = "https://flags.videolan.org/";

/// Metadata keys corresponding to `vlc_meta_type_t` fields used by `radio.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RadioMetaType {
    ArtworkUrl,
    Url,
    Genre,
    Language,
}

impl RadioMetaType {
    /// Returns the canonical `VlcMeta` key name for this metadata field.
    pub const fn as_meta_key(self) -> &'static str {
        match self {
            Self::ArtworkUrl => "artwork_url",
            Self::Url => "url",
            Self::Genre => "genre",
            Self::Language => "language",
        }
    }
}

/// Kind of item emitted by the Radio Browser SD or Access module.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RadioItemKind {
    /// Directory node (`input_item_NewDirectory(..., ITEM_NET)`).
    DirectoryNet,
    /// Indefinite-duration network stream (`input_item_NewStream(..., INPUT_DURATION_INDEFINITE)`).
    Stream,
}

/// Represents a discovered country directory or radio station item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioItem {
    pub kind: RadioItemKind,
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
}

impl RadioItem {
    /// Creates a new country directory item (`input_item_NewDirectory(..., ITEM_NET)`).
    pub fn new_directory(mrl: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind: RadioItemKind::DirectoryNet,
            mrl: mrl.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
        }
    }

    /// Creates a new stream item (`input_item_NewStream(..., INPUT_DURATION_INDEFINITE)`).
    pub fn new_stream(
        url: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            kind: RadioItemKind::Stream,
            mrl: url.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
        }
    }

    /// Sets a standard metadata field (`input_item_SetMeta`).
    pub fn set_meta(&mut self, meta_type: RadioMetaType, value: impl Into<String>) {
        self.meta.set(meta_type.as_meta_key(), value);
    }

    /// Retrieves a standard metadata field.
    pub fn get_meta(&self, meta_type: RadioMetaType) -> Option<&str> {
        self.meta.get(meta_type.as_meta_key())
    }

    /// Sets an extra metadata field (`input_item_SetMetaExtra`).
    pub fn set_meta_extra(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.extra_meta.insert(name.into(), value.into());
    }

    /// Retrieves an extra metadata field.
    pub fn get_meta_extra(&self, name: &str) -> Option<&str> {
        self.extra_meta.get(name).map(|s| s.as_str())
    }
}

/// Directory tree node collecting discovered station items (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemNode {
    pub items: Vec<RadioItem>,
}

impl InputItemNode {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a station item (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: RadioItem) {
        self.items.push(item);
    }
}

/// Cooperative interrupt token mirroring `vlc_interrupt_t` and `vlc_killed()`.
#[derive(Debug, Clone, Default)]
pub struct InterruptToken {
    killed: Arc<AtomicBool>,
}

impl InterruptToken {
    pub fn new() -> Self {
        Self {
            killed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Marks the operation as interrupted (`vlc_interrupt_kill`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if interrupted (`vlc_killed`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Abstract stream returned by `vlc_stream_NewURL`.
pub trait RadioStream {
    /// Reads the next line without trailing `\n` or `\r\n` (`vlc_stream_ReadLine`).
    /// Returns `Ok(None)` at EOF.
    fn read_line(&mut self) -> VlcResult<Option<String>>;

    /// Returns the total stream size in bytes if known (`vlc_stream_GetSize`).
    fn size(&self) -> VlcResult<u64>;
}

/// Abstract URL opener replacing `vlc_stream_NewURL`.
pub trait RadioDataSource {
    fn open_url(&self, url: &str) -> VlcResult<Box<dyn RadioStream>>;
}

/// In-memory line stream implementing `RadioStream` for buffers and tests.
#[derive(Debug, Clone)]
pub struct MemoryRadioStream {
    reader: Cursor<Vec<u8>>,
    total_size: u64,
}

impl MemoryRadioStream {
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        let data = bytes.into();
        let total_size = data.len() as u64;
        Self {
            reader: Cursor::new(data),
            total_size,
        }
    }

    pub fn from_str_data(text: &str) -> Self {
        Self::from_bytes(text.as_bytes().to_vec())
    }
}

impl RadioStream for MemoryRadioStream {
    fn read_line(&mut self) -> VlcResult<Option<String>> {
        let mut line = String::new();
        let n = self
            .reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            return Ok(None);
        }
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn size(&self) -> VlcResult<u64> {
        Ok(self.total_size)
    }
}

/// In-memory URL map implementing `RadioDataSource` for deterministic testing and offline replay.
#[derive(Debug, Clone, Default)]
pub struct MemoryRadioDataSource {
    endpoints: HashMap<String, Vec<u8>>,
}

impl MemoryRadioDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, url: impl Into<String>, body: impl AsRef<[u8]>) {
        self.endpoints.insert(url.into(), body.as_ref().to_vec());
    }
}

impl RadioDataSource for MemoryRadioDataSource {
    fn open_url(&self, url: &str) -> VlcResult<Box<dyn RadioStream>> {
        match self.endpoints.get(url) {
            Some(bytes) => Ok(Box::new(MemoryRadioStream::from_bytes(bytes.clone()))),
            None => Err(VlcError::NotFound(format!("URL not found: {url}"))),
        }
    }
}

/// CSV line parser state machine states matching `parse_csv_line` in `radio.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum CsvParseState {
    Start,
    InField,
    InQuotedField,
}

/// Parses a single CSV line into fields, honoring quoted fields and `""` escapes.
///
/// Mirrors `parse_csv_line(char *line, char **fields, size_t max_fields)` in `radio.c`:
/// - Fails if the field count exceeds `max_fields` or a quoted field is unterminated.
/// - Unescapes doubled quotes (`""` -> `"`).
/// - Note: Like the upstream C implementation, a trailing comma at end-of-line stops
///   the loop cleanly without pushing an extra trailing empty field.
pub fn parse_csv_line(line: &str, max_fields: usize) -> VlcResult<Vec<String>> {
    let mut fields = Vec::new();
    let bytes = line.as_bytes();
    let mut pos = 0usize;
    let mut start = 0usize;
    let mut state = CsvParseState::Start;

    while pos < bytes.len() {
        if fields.len() >= max_fields {
            return Err(VlcError::InvalidArg(format!(
                "CSV line exceeded max_fields ({max_fields})"
            )));
        }

        match state {
            CsvParseState::Start => {
                if bytes[pos] == b'"' {
                    state = CsvParseState::InQuotedField;
                    pos += 1;
                    start = pos;
                } else if bytes[pos] == b',' {
                    fields.push(String::new());
                    pos += 1;
                } else {
                    state = CsvParseState::InField;
                    start = pos;
                }
            }
            CsvParseState::InField => {
                if let Some(rel_comma) = line[pos..].find(',') {
                    let comma_idx = pos + rel_comma;
                    fields.push(line[start..comma_idx].to_string());
                    pos = comma_idx + 1;
                    state = CsvParseState::Start;
                } else {
                    fields.push(line[start..].to_string());
                    pos = bytes.len();
                }
            }
            CsvParseState::InQuotedField => {
                let mut current = String::new();
                let mut scan = start;
                loop {
                    let Some(rel_quote) = line[scan..].find('"') else {
                        return Err(VlcError::InvalidArg(
                            "unterminated quoted field in CSV line".to_string(),
                        ));
                    };
                    let quote_idx = scan + rel_quote;
                    current.push_str(&line[scan..quote_idx]);

                    if quote_idx + 1 < bytes.len() && bytes[quote_idx + 1] == b'"' {
                        // Escaped quote (`""` -> `"`).
                        current.push('"');
                        scan = quote_idx + 2;
                    } else {
                        fields.push(current);
                        pos = quote_idx + 1;
                        state = CsvParseState::Start;
                        if pos < bytes.len() && bytes[pos] == b',' {
                            pos += 1;
                        }
                        break;
                    }
                }
            }
        }
    }

    if state == CsvParseState::InQuotedField {
        return Err(VlcError::InvalidArg(
            "unterminated quoted field in CSV line".to_string(),
        ));
    }

    Ok(fields)
}

/// Result of reading a data row from `CsvParser`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CsvReadStatus {
    /// Successfully parsed a row with exact header column count (`1` in C).
    Row,
    /// End of stream reached (`0` in C).
    Eof,
    /// Malformed line or mismatched column count (`-1` in C).
    MalformedLine,
}

/// Outcome of initializing `CsvParser` from a URL stream.
pub enum CsvInitOutcome {
    Ready(CsvParser),
    /// The HTTP/stream response had 0 bytes (`empty == true` in `csv_parser_init`).
    Empty,
}

/// Streaming CSV parser mirroring `csv_parser` in `radio.c`.
pub struct CsvParser {
    stream: Box<dyn RadioStream>,
    header_fields: Vec<String>,
    fields: Vec<String>,
}

impl CsvParser {
    /// Opens `url` from `source`, reads and parses the CSV header row.
    ///
    /// Returns `CsvInitOutcome::Empty` if the stream has size 0 and no header line,
    /// matching `csv_parser_init(..., bool *empty)` in `radio.c`.
    pub fn init(
        source: &dyn RadioDataSource,
        url: &str,
        max_fields: usize,
    ) -> VlcResult<CsvInitOutcome> {
        let mut stream = source.open_url(url)?;
        let Some(header_line) = stream.read_line()? else {
            if let Ok(0) = stream.size() {
                return Ok(CsvInitOutcome::Empty);
            }
            return Err(VlcError::Eof);
        };

        let header_fields = parse_csv_line(&header_line, max_fields)?;
        Ok(CsvInitOutcome::Ready(Self {
            stream,
            header_fields,
            fields: Vec::new(),
        }))
    }

    /// Returns the number of columns declared in the CSV header.
    pub fn fields_count(&self) -> usize {
        self.header_fields.len()
    }

    /// Returns the header field names.
    pub fn header_fields(&self) -> &[String] {
        &self.header_fields
    }

    /// Returns the current row's parsed fields.
    pub fn fields(&self) -> &[String] {
        &self.fields
    }

    /// Finds the 0-based column index for `field_name` (`csv_parser_get_field_index`).
    pub fn get_field_index(&self, field_name: &str) -> Option<usize> {
        self.header_fields.iter().position(|h| h == field_name)
    }

    /// Reads and parses the next CSV line (`csv_parser_read_line`).
    pub fn read_line(&mut self) -> CsvReadStatus {
        self.fields.clear();
        let line = match self.stream.read_line() {
            Ok(Some(l)) => l,
            Ok(None) | Err(_) => return CsvReadStatus::Eof,
        };

        match parse_csv_line(&line, self.header_fields.len()) {
            Ok(parsed) if parsed.len() == self.header_fields.len() => {
                self.fields = parsed;
                CsvReadStatus::Row
            }
            _ => CsvReadStatus::MalformedLine,
        }
    }

    /// Radio Browser's CSV API serializes missing optional values as `"null"`.
    /// Mirrors `FieldHasValue(csv_parser *parser, int index)`.
    pub fn field_has_value(&self, index: Option<usize>) -> bool {
        let Some(idx) = index else {
            return false;
        };
        let Some(val) = self.fields.get(idx) else {
            return false;
        };
        !val.is_empty() && val != "null"
    }

    /// Returns the field value if `field_has_value(index)` is true.
    pub fn field_value(&self, index: Option<usize>) -> Option<&str> {
        if !self.field_has_value(index) {
            return None;
        }
        index.and_then(|i| self.fields.get(i).map(|s| s.as_str()))
    }

    /// Sets `meta_type` on `item` when `index` holds a non-empty, non-`"null"` value.
    pub fn set_meta_from_field(
        &self,
        item: &mut RadioItem,
        index: Option<usize>,
        meta_type: RadioMetaType,
    ) {
        if let Some(val) = self.field_value(index) {
            item.set_meta(meta_type, val);
        }
    }

    /// Sets extra metadata `name` on `item` when `index` holds a non-empty, non-`"null"` value.
    pub fn set_meta_extra_from_field(
        &self,
        item: &mut RadioItem,
        index: Option<usize>,
        name: &str,
    ) {
        if let Some(val) = self.field_value(index) {
            item.set_meta_extra(name, val);
        }
    }
}

/// Parsed `radio://` access location (`<code>` or `<code>?offset=<n>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RadioLocation {
    pub country_code: String,
    pub offset: usize,
    pub single_page: bool,
}

/// Parses a `radio://` location string according to `ReadDirectory` rules in `radio.c`.
///
/// Valid formats:
/// - `<CC>` where `<CC>` is two ASCII alphabetic characters (fetches all pages from offset 0)
/// - `<CC>?offset=<n>` where `<n>` is a non-negative base-10 integer fitting in `usize`
pub fn parse_radio_location(location: &str) -> VlcResult<RadioLocation> {
    let bytes = location.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || !bytes[1].is_ascii_alphabetic() {
        return Err(VlcError::Generic(
            "radio location must begin with a 2-letter country code".to_string(),
        ));
    }

    let country_code = location[..2].to_string();
    if bytes.len() == 2 {
        return Ok(RadioLocation {
            country_code,
            offset: 0,
            single_page: false,
        });
    }

    if bytes[2] != b'?' {
        return Err(VlcError::Generic(
            "unexpected trailing characters after country code".to_string(),
        ));
    }

    let query = &location[3..];
    let Some(offset_str) = query.strip_prefix("offset=") else {
        return Err(VlcError::Generic(
            "expected 'offset=<n>' query parameter".to_string(),
        ));
    };

    if offset_str.is_empty() || !offset_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::Generic(
            "offset parameter must be a non-negative decimal integer".to_string(),
        ));
    }

    let offset = offset_str
        .parse::<usize>()
        .map_err(|_| VlcError::Generic("offset parameter out of range".to_string()))?;

    Ok(RadioLocation {
        country_code,
        offset,
        single_page: true,
    })
}

/// Builds the countries CSV endpoint URL (`<base_url>csv/countries`).
pub fn build_countries_endpoint(base_url: &str) -> String {
    format!("{base_url}csv/countries")
}

/// Builds the stations-by-country CSV endpoint URL for `ReadDirectory`.
pub fn build_stations_endpoint(
    base_url: &str,
    country_code: &str,
    limit: usize,
    offset: usize,
) -> String {
    format!(
        "{base_url}csv/stations/bycountrycodeexact/{country_code}?hidebroken=true&order=votes&reverse=true&limit={limit}&offset={offset}"
    )
}

/// Builds the MRL (`radio://<iso_3166_1>`) for a country node.
pub fn build_country_mrl(iso_3166_1: &str) -> String {
    format!("{MRL_PREFIX}{iso_3166_1}")
}

/// Builds the country flag artwork URL (`https://flags.videolan.org/<iso>/flat/64.png`).
pub fn build_country_flag_url(iso_3166_1: &str) -> String {
    format!("{FLAG_BASE_URL}{iso_3166_1}/flat/64.png")
}

/// Sink for items emitted during services discovery (`services_discovery_AddItem`).
pub trait ServicesDiscoverySink {
    fn add_item(&mut self, item: RadioItem);
}

impl ServicesDiscoverySink for Vec<RadioItem> {
    fn add_item(&mut self, item: RadioItem) {
        self.push(item);
    }
}

/// Services discovery state (`services_discovery_sys_t`) and `Open`/`Run`/`Close` logic.
#[derive(Debug, Clone)]
pub struct RadioServicesDiscovery {
    pub description: String,
    pub base_url: String,
    pub interrupt: InterruptToken,
}

impl RadioServicesDiscovery {
    /// Opens the services discovery instance (`Open` in `radio.c`).
    pub fn open(base_url: Option<&str>) -> Self {
        Self {
            description: "Radio".to_string(),
            base_url: base_url.unwrap_or(DEFAULT_BASE_URL).to_string(),
            interrupt: InterruptToken::new(),
        }
    }

    /// Signals cancellation (`Close` -> `vlc_interrupt_kill`).
    pub fn close(&self) {
        self.interrupt.kill();
    }

    /// Runs the country discovery logic (`Run` in `radio.c`) synchronously against `source`.
    pub fn run(
        &self,
        source: &dyn RadioDataSource,
        sink: &mut dyn ServicesDiscoverySink,
    ) -> VlcResult<usize> {
        let countries_endpoint = build_countries_endpoint(&self.base_url);
        let mut parser = match CsvParser::init(source, &countries_endpoint, CSV_MAX_FIELDS)? {
            CsvInitOutcome::Ready(p) => p,
            CsvInitOutcome::Empty => {
                return Err(VlcError::Generic(
                    "Failed to initialize CSV parser for countries".to_string(),
                ));
            }
        };

        let name_index = parser.get_field_index("name");
        let iso_3166_1_index = parser.get_field_index("iso_3166_1");
        let stationcount_index = parser.get_field_index("stationcount");

        let (Some(name_idx), Some(iso_idx)) = (name_index, iso_3166_1_index) else {
            return Err(VlcError::Generic(
                "Missing required fields in country data".to_string(),
            ));
        };

        let mut added = 0usize;
        loop {
            let status = parser.read_line();
            if status == CsvReadStatus::Eof || self.interrupt.is_killed() {
                break;
            }
            if status == CsvReadStatus::MalformedLine {
                continue;
            }

            let name = parser.fields()[name_idx].clone();
            let iso = parser.fields()[iso_idx].clone();
            if name.is_empty() || iso.len() != 2 {
                continue;
            }

            let mrl = build_country_mrl(&iso);
            let mut country_node = RadioItem::new_directory(mrl, name);
            country_node.set_meta(RadioMetaType::ArtworkUrl, build_country_flag_url(&iso));
            parser.set_meta_extra_from_field(
                &mut country_node,
                stationcount_index,
                "stationcount",
            );

            sink.add_item(country_node);
            added += 1;
        }

        Ok(added)
    }
}

/// Access module state (`access_sys_t`) and `OpenAccess`/`ReadDirectory`/`CloseAccess` logic.
#[derive(Debug, Clone)]
pub struct RadioAccess {
    pub base_url: String,
    pub interrupt: InterruptToken,
}

impl RadioAccess {
    /// Opens the `radio://` directory access instance (`OpenAccess` in `radio.c`).
    pub fn open(base_url: Option<&str>) -> VlcResult<Self> {
        let resolved = base_url.ok_or_else(|| {
            VlcError::Generic("missing radio-browser-baseurl configuration".to_string())
        })?;
        Ok(Self {
            base_url: resolved.to_string(),
            interrupt: InterruptToken::new(),
        })
    }

    /// Opens the access instance using `DEFAULT_BASE_URL` when no override is configured.
    pub fn open_default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            interrupt: InterruptToken::new(),
        }
    }

    /// Closes the access instance (`CloseAccess`).
    pub fn close(self) {
        self.interrupt.kill();
    }

    /// Lists stations for a `radio://` location into `node` (`ReadDirectory` in `radio.c`).
    pub fn read_directory(
        &self,
        location: &str,
        source: &dyn RadioDataSource,
        node: &mut InputItemNode,
    ) -> VlcResult<()> {
        let parsed_loc = parse_radio_location(location)?;
        let mut offset = parsed_loc.offset;
        let single_page = parsed_loc.single_page;
        let mut first_page = true;

        loop {
            let stations_endpoint = build_stations_endpoint(
                &self.base_url,
                &parsed_loc.country_code,
                STATIONS_PAGE_SIZE,
                offset,
            );

            let mut parser = match CsvParser::init(source, &stations_endpoint, CSV_MAX_FIELDS) {
                Ok(CsvInitOutcome::Ready(p)) => p,
                Ok(CsvInitOutcome::Empty) => {
                    // An empty answer is a page past the last station, not a failure.
                    return Ok(());
                }
                Err(e) => {
                    return if first_page { Err(e) } else { Ok(()) };
                }
            };

            let name_index = parser.get_field_index("name");
            let url_index = parser.get_field_index("url");
            let favicon_index = parser.get_field_index("favicon");
            let homepage_index = parser.get_field_index("homepage");
            let tags_index = parser.get_field_index("tags");
            let language_index = parser.get_field_index("language");
            let codec_index = parser.get_field_index("codec");
            let bitrate_index = parser.get_field_index("bitrate");
            let votes_index = parser.get_field_index("votes");
            let clickcount_index = parser.get_field_index("clickcount");
            let state_index = parser.get_field_index("state");
            let countrycode_index = parser.get_field_index("countrycode");

            let (Some(name_idx), Some(url_idx)) = (name_index, url_index) else {
                return if first_page {
                    Err(VlcError::Generic(
                        "Missing required fields in station data".to_string(),
                    ))
                } else {
                    Ok(())
                };
            };

            let mut rows = 0usize;
            let mut killed = false;
            loop {
                let status = parser.read_line();
                if status == CsvReadStatus::Eof {
                    break;
                }
                if self.interrupt.is_killed() {
                    killed = true;
                    break;
                }
                // `rows` counts every server record, including malformed/skipped ones.
                rows += 1;
                if status == CsvReadStatus::MalformedLine {
                    continue;
                }

                let station_name = parser.fields()[name_idx].clone();
                let station_url = parser.fields()[url_idx].clone();
                if station_name.is_empty() || station_url.is_empty() {
                    continue;
                }

                let mut station_item =
                    RadioItem::new_stream(station_url, station_name, INPUT_DURATION_INDEFINITE);

                parser.set_meta_from_field(&mut station_item, favicon_index, RadioMetaType::ArtworkUrl);
                parser.set_meta_from_field(&mut station_item, homepage_index, RadioMetaType::Url);
                parser.set_meta_from_field(&mut station_item, tags_index, RadioMetaType::Genre);
                parser.set_meta_from_field(&mut station_item, language_index, RadioMetaType::Language);

                parser.set_meta_extra_from_field(&mut station_item, codec_index, "codec");
                parser.set_meta_extra_from_field(&mut station_item, bitrate_index, "bitrate");
                parser.set_meta_extra_from_field(&mut station_item, votes_index, "votes");
                parser.set_meta_extra_from_field(&mut station_item, clickcount_index, "clickcount");
                parser.set_meta_extra_from_field(&mut station_item, state_index, "state");
                parser.set_meta_extra_from_field(&mut station_item, countrycode_index, "countrycode");

                node.append_item(station_item);
            }

            if single_page || killed || rows < STATIONS_PAGE_SIZE {
                break;
            }
            offset += rows;
            first_page = false;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_csv_line_quotes_escapes_and_empty_fields() {
        let fields = parse_csv_line(r#"alpha,"beta, gamma","delta ""quoted""",,"end""#, CSV_MAX_FIELDS)
            .expect("valid CSV line should parse");
        assert_eq!(
            fields,
            vec![
                "alpha".to_string(),
                "beta, gamma".to_string(),
                "delta \"quoted\"".to_string(),
                "".to_string(),
                "end".to_string(),
            ]
        );

        assert!(parse_csv_line("\"unterminated", CSV_MAX_FIELDS).is_err());
        assert!(parse_csv_line("\"", CSV_MAX_FIELDS).is_err());
        assert!(parse_csv_line("a,b,c", 2).is_err());
    }

    #[test]
    fn test_memory_radio_stream_clone_and_read_lines() {
        let mut stream = MemoryRadioStream::from_str_data("first\r\nsecond\nthird");
        assert_eq!(stream.size().unwrap(), 19);
        assert_eq!(stream.read_line().unwrap().as_deref(), Some("first"));

        let mut cloned = stream.clone();
        assert_eq!(stream.read_line().unwrap().as_deref(), Some("second"));
        assert_eq!(cloned.read_line().unwrap().as_deref(), Some("second"));
        assert_eq!(cloned.read_line().unwrap().as_deref(), Some("third"));
        assert_eq!(cloned.read_line().unwrap(), None);
    }

    #[test]
    fn test_parse_radio_location_variants() {
        let all_pages = parse_radio_location("FR").expect("valid 2-char country code");
        assert_eq!(
            all_pages,
            RadioLocation {
                country_code: "FR".to_string(),
                offset: 0,
                single_page: false,
            }
        );

        let paged = parse_radio_location("DE?offset=2000").expect("valid paged location");
        assert_eq!(
            paged,
            RadioLocation {
                country_code: "DE".to_string(),
                offset: 2000,
                single_page: true,
            }
        );

        assert!(parse_radio_location("").is_err());
        assert!(parse_radio_location("1A").is_err());
        assert!(parse_radio_location("USA").is_err());
        assert!(parse_radio_location("US?limit=10").is_err());
        assert!(parse_radio_location("US?offset=-5").is_err());
        assert!(parse_radio_location("US?offset=10abc").is_err());
    }

    #[test]
    fn test_services_discovery_countries_run() {
        let csv = concat!(
            "name,iso_3166_1,stationcount\n",
            "\"France\",FR,1234\n",
            "\"Invalid\",USA,10\n",
            ",DE,55\n",
            "\"Germany\",DE,null\n"
        );
        let mut source = MemoryRadioDataSource::new();
        source.insert("https://radio.videolan.org/csv/countries", csv);

        let sd = RadioServicesDiscovery::open(None);
        let mut items = Vec::new();
        let count = sd.run(&source, &mut items).expect("country discovery should succeed");

        assert_eq!(count, 2);
        assert_eq!(items[0].kind, RadioItemKind::DirectoryNet);
        assert_eq!(items[0].mrl, "radio://FR");
        assert_eq!(items[0].name, "France");
        assert_eq!(
            items[0].get_meta(RadioMetaType::ArtworkUrl),
            Some("https://flags.videolan.org/FR/flat/64.png")
        );
        assert_eq!(items[0].get_meta_extra("stationcount"), Some("1234"));

        assert_eq!(items[1].mrl, "radio://DE");
        assert_eq!(items[1].get_meta_extra("stationcount"), None);
    }

    #[test]
    fn test_read_directory_stations_and_pagination_and_null_filtering() {
        let page0_header = "name,url,favicon,homepage,tags,language,codec,bitrate,votes,clickcount,state,countrycode\n";
        let mut page0 = String::from(page0_header);
        for i in 0..STATIONS_PAGE_SIZE {
            if i == 0 {
                page0.push_str(
                    "\"Radio One\",https://stream.example/one.mp3,https://img/1.png,https://one.example,\"rock,pop\",english,MP3,128,500,900,null,GB\n",
                );
            } else {
                // Record with missing URL: skipped from output, still counted toward page size.
                page0.push_str("Unnamed,,null,null,null,null,null,0,0,0,null,GB\n");
            }
        }

        let page1 = concat!(
            "name,url,favicon,homepage,tags,language,codec,bitrate,votes,clickcount,state,countrycode\n",
            "Radio Two,https://stream.example/two.aac,null,null,jazz,french,AAC,64,120,40,Paris,FR\n"
        );

        let mut source = MemoryRadioDataSource::new();
        source.insert(
            build_stations_endpoint(DEFAULT_BASE_URL, "GB", STATIONS_PAGE_SIZE, 0),
            page0,
        );
        source.insert(
            build_stations_endpoint(DEFAULT_BASE_URL, "GB", STATIONS_PAGE_SIZE, STATIONS_PAGE_SIZE),
            page1,
        );
        source.insert(
            build_stations_endpoint(DEFAULT_BASE_URL, "GB", STATIONS_PAGE_SIZE, 2000),
            "",
        );

        let access = RadioAccess::open_default();
        let mut node = InputItemNode::new();
        access
            .read_directory("GB", &source, &mut node)
            .expect("multi-page read_directory should succeed");

        assert_eq!(node.items.len(), 2);
        assert_eq!(node.items[0].name, "Radio One");
        assert_eq!(node.items[0].duration, INPUT_DURATION_INDEFINITE);
        assert_eq!(node.items[0].get_meta(RadioMetaType::Genre), Some("rock,pop"));
        assert_eq!(node.items[0].get_meta_extra("codec"), Some("MP3"));
        assert_eq!(node.items[0].get_meta_extra("state"), None);

        assert_eq!(node.items[1].name, "Radio Two");
        assert_eq!(node.items[1].get_meta(RadioMetaType::ArtworkUrl), None);
        assert_eq!(node.items[1].get_meta_extra("state"), Some("Paris"));

        // Single-page empty response past the end succeeds with an empty node.
        let mut empty_node = InputItemNode::new();
        access
            .read_directory("GB?offset=2000", &source, &mut empty_node)
            .expect("empty response should be treated as success");
        assert!(empty_node.items.is_empty());
    }
}
