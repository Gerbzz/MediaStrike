//! Pure-Rust port of `videolan/vlc` `modules/control/cli/playlist.c`.
//!
//! Remote-control stdin/stdout playlist commands (`playlist`, `sort`, `play`,
//! `stop`, `clear`, `prev`, `next`, `add`, `repeat`, `loop`, `random`,
//! `enqueue`, `goto`, `move`, `info`) and MRL/option parsing.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/control/cli/playlist.c` (~588 LOC)
//! - Copyright (C) 2004-2009 the VideoLAN team
//! - Authors: Peter Surda, Jean-Paul Saman
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later codebase)

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Sentinel duration indicating an indefinite or live stream (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Option flag indicating a trusted input option (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x01;

/// Maximum formatted buffer size hint from VLC (`MSTRTIME_MAX_SIZE`).
pub const MSTRTIME_MAX_SIZE: usize = 22;

/// Number of standard metadata fields (`VLC_META_TYPE_COUNT`).
pub const VLC_META_TYPE_COUNT: usize = 26;

/// Standard VLC metadata keys (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum MetaType {
    Title = 0,
    Artist = 1,
    Genre = 2,
    Copyright = 3,
    Album = 4,
    TrackNumber = 5,
    Description = 6,
    Rating = 7,
    Date = 8,
    Setting = 9,
    Url = 10,
    Language = 11,
    NowPlaying = 12,
    Publisher = 13,
    EncodedBy = 14,
    ArtworkUrl = 15,
    TrackId = 16,
    TrackTotal = 17,
    Director = 18,
    Season = 19,
    Episode = 20,
    ShowName = 21,
    Actors = 22,
    AlbumArtist = 23,
    DiscNumber = 24,
    DiscTotal = 25,
}

impl MetaType {
    /// All standard metadata types in upstream `vlc_meta_type_t` order.
    pub const ALL: [MetaType; VLC_META_TYPE_COUNT] = [
        MetaType::Title,
        MetaType::Artist,
        MetaType::Genre,
        MetaType::Copyright,
        MetaType::Album,
        MetaType::TrackNumber,
        MetaType::Description,
        MetaType::Rating,
        MetaType::Date,
        MetaType::Setting,
        MetaType::Url,
        MetaType::Language,
        MetaType::NowPlaying,
        MetaType::Publisher,
        MetaType::EncodedBy,
        MetaType::ArtworkUrl,
        MetaType::TrackId,
        MetaType::TrackTotal,
        MetaType::Director,
        MetaType::Season,
        MetaType::Episode,
        MetaType::ShowName,
        MetaType::Actors,
        MetaType::AlbumArtist,
        MetaType::DiscNumber,
        MetaType::DiscTotal,
    ];

    /// Converts a metadata type to its human-readable label (`vlc_meta_TypeToString`).
    pub const fn as_str(self) -> &'static str {
        match self {
            MetaType::Title => "title",
            MetaType::Artist => "artist",
            MetaType::Genre => "genre",
            MetaType::Copyright => "copyright",
            MetaType::Album => "album",
            MetaType::TrackNumber => "track_number",
            MetaType::Description => "description",
            MetaType::Rating => "rating",
            MetaType::Date => "date",
            MetaType::Setting => "setting",
            MetaType::Url => "url",
            MetaType::Language => "language",
            MetaType::NowPlaying => "now_playing",
            MetaType::Publisher => "publisher",
            MetaType::EncodedBy => "encoded_by",
            MetaType::ArtworkUrl => "artwork_url",
            MetaType::TrackId => "track_id",
            MetaType::TrackTotal => "track_total",
            MetaType::Director => "director",
            MetaType::Season => "season",
            MetaType::Episode => "episode",
            MetaType::ShowName => "show_name",
            MetaType::Actors => "actors",
            MetaType::AlbumArtist => "album_artist",
            MetaType::DiscNumber => "disc_number",
            MetaType::DiscTotal => "disc_total",
        }
    }
}

/// Single key/value stream info entry (`info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InfoEntry {
    pub name: String,
    pub value: String,
}

impl InfoEntry {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Grouped stream information category (`info_category_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InfoCategory {
    pub name: String,
    pub hidden: bool,
    pub infos: Vec<InfoEntry>,
}

impl InfoCategory {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            hidden: false,
            infos: Vec::new(),
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
}

/// Input media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub options: Vec<(String, u32)>,
    pub standard_meta: BTreeMap<MetaType, String>,
    pub extra_meta: VlcMeta,
    pub categories: Vec<InfoCategory>,
}

impl InputItem {
    /// Creates a new `InputItem` mirroring `input_item_New(psz_uri, psz_name)`.
    pub fn new(uri: impl Into<String>, name: Option<&str>) -> Self {
        let uri_str = uri.into();
        let display_name = match name {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => default_name_from_uri(&uri_str),
        };
        Self {
            uri: uri_str,
            name: display_name,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            standard_meta: BTreeMap::new(),
            extra_meta: VlcMeta::new(),
            categories: Vec::new(),
        }
    }

    /// Appends an input option (`input_item_AddOption`).
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) -> VlcResult<()> {
        let opt = option.into();
        if opt.is_empty() {
            return Err(VlcError::InvalidArg("empty input option".to_owned()));
        }
        self.options.push((opt, flags));
        Ok(())
    }

    /// Sets a standard metadata field.
    pub fn set_meta(&mut self, kind: MetaType, value: impl Into<String>) {
        self.standard_meta.insert(kind, value.into());
    }

    /// Gets a standard metadata field (`vlc_meta_Get`).
    pub fn get_meta(&self, kind: MetaType) -> Option<&str> {
        self.standard_meta.get(&kind).map(String::as_str)
    }

    /// Sets an extra metadata field.
    pub fn set_extra_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.extra_meta.set(key, value);
    }

    /// Returns sorted extra metadata names (`vlc_meta_CopyExtraNames`).
    pub fn extra_meta_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.extra_meta.fields.keys().cloned().collect();
        names.sort();
        names
    }

    /// Gets an extra metadata value (`vlc_meta_GetExtra`).
    pub fn get_extra_meta(&self, key: &str) -> Option<&str> {
        self.extra_meta.get(key)
    }
}

fn default_name_from_uri(uri: &str) -> String {
    if let Some(pos) = uri.rfind('/') {
        let tail = &uri[pos + 1..];
        if !tail.is_empty() {
            return tail.to_owned();
        }
    }
    uri.to_owned()
}

/// Converts a local filesystem path to a `file://` URI (`vlc_path2uri`).
///
/// If `path` is empty, returns `None`. If `scheme` is `None`, defaults to `"file"`.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    if path.contains("://") {
        return Some(path.to_owned());
    }
    let scheme = scheme.unwrap_or("file");
    let normalized = path.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 16);
    encoded.push_str(scheme);
    encoded.push_str("://");

    let bytes = normalized.as_bytes();
    let is_windows_drive =
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    if is_windows_drive {
        encoded.push('/');
    } else if !normalized.starts_with('/') {
        encoded.push('/');
    }

    for &b in bytes {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'/'
            | b':' => encoded.push(b as char),
            _ => {
                encoded.push('%');
                let hi = b >> 4;
                let lo = b & 0x0f;
                encoded.push(hex_upper(hi));
                encoded.push(hex_upper(lo));
            }
        }
    }

    Some(encoded)
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

/// Formats a `VlcTick` duration into `HH:MM:SS` (`vlc_tick_to_str`).
pub fn vlc_tick_to_str(duration: VlcTick) -> String {
    let total_secs = sec_from_vlc_tick(duration).max(0);
    let hours = total_secs / 3600;
    let mins = (total_secs / 60) % 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

/// Parses a simplified MRL string into an `InputItem` (`parse_MRL` in `playlist.c`).
///
/// Format: `"simplified-mrl [:option-name[=option-value]]"`
/// Spaces or tabs preceding `:` (or `" :` / `' :`) separate options from the MRL.
/// Outer matching `"` or `'` quotes around tokens are stripped.
pub fn parse_mrl(mrl: &str) -> Option<InputItem> {
    if mrl.is_empty() {
        return None;
    }

    let bytes = mrl.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    let mut item_mrl: Option<String> = None;
    let mut options: Vec<String> = Vec::new();

    while pos < len {
        while pos < len && (bytes[pos] == b' ' || bytes[pos] == b'\t') {
            pos += 1;
        }
        if pos >= len {
            break;
        }

        let start = pos;
        while pos < len {
            let b = bytes[pos];
            if (b == b' ' || b == b'\t') && pos + 1 < len && bytes[pos + 1] == b':' {
                break;
            }
            if (b == b' ' || b == b'\t')
                && pos + 2 < len
                && (bytes[pos + 1] == b'"' || bytes[pos + 1] == b'\'')
                && bytes[pos + 2] == b':'
            {
                break;
            }
            pos += 1;
        }

        let mut token = &mrl[start..pos];
        if pos < len {
            pos += 1;
        }

        token = token.trim_end_matches([' ', '\t']);

        if token.len() >= 2 && token.starts_with('"') && token.ends_with('"') {
            token = &token[1..token.len() - 1];
        }
        if token.len() >= 2 && token.starts_with('\'') && token.ends_with('\'') {
            token = &token[1..token.len() - 1];
        }

        if item_mrl.is_none() {
            let resolved = if token.contains("://") {
                Some(token.to_owned())
            } else {
                vlc_path2uri(token, None)
            };
            match resolved {
                Some(uri) => item_mrl = Some(uri),
                None => return None,
            }
        } else if !token.is_empty() {
            let opt = token.strip_prefix(':').unwrap_or(token);
            if !opt.is_empty() {
                options.push(opt.to_owned());
            }
        }
    }

    let uri = item_mrl?;
    let mut item = InputItem::new(uri, None);
    for opt in options {
        let _ = item.add_option(opt, VLC_INPUT_OPTION_TRUSTED);
    }
    Some(item)
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playlist sort key (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistSortKey {
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
}

/// Playlist sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Playlist sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistSortCriterion {
    pub key: PlaylistSortKey,
    pub order: PlaylistSortOrder,
}

/// Playlist entry wrapping an `InputItem` (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItem {
    id: u64,
    media: InputItem,
}

impl PlaylistItem {
    /// Returns the underlying media item (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &InputItem {
        &self.media
    }

    /// Returns a mutable reference to the underlying media item.
    pub fn media_mut(&mut self) -> &mut InputItem {
        &mut self.media
    }

    /// Returns the stable internal playlist item ID.
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// Mutable state protected by `Playlist`'s internal mutex.
#[derive(Debug, Default)]
pub struct PlaylistState {
    items: Vec<PlaylistItem>,
    current_index: Option<usize>,
    playing: bool,
    repeat: PlaybackRepeat,
    order: PlaybackOrder,
    next_id: u64,
}

impl PlaylistState {
    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn get(&self, index: usize) -> Option<&PlaylistItem> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut PlaylistItem> {
        self.items.get_mut(index)
    }

    pub fn playback_repeat(&self) -> PlaybackRepeat {
        self.repeat
    }

    pub fn set_playback_repeat(&mut self, mode: PlaybackRepeat) {
        self.repeat = mode;
    }

    pub fn playback_order(&self) -> PlaybackOrder {
        self.order
    }

    pub fn set_playback_order(&mut self, order: PlaybackOrder) {
        self.order = order;
    }

    pub fn start(&mut self) -> VlcResult<()> {
        if self.items.is_empty() {
            return Err(VlcError::NotFound("playlist is empty".to_owned()));
        }
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
        self.playing = true;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.current_index = None;
        self.playing = false;
    }

    pub fn prev(&mut self) -> VlcResult<()> {
        let count = self.items.len();
        if count == 0 {
            return Err(VlcError::NotFound("playlist is empty".to_owned()));
        }
        match self.current_index {
            Some(idx) if idx > 0 => {
                self.current_index = Some(idx - 1);
                self.playing = true;
                Ok(())
            }
            Some(0) if self.repeat == PlaybackRepeat::All => {
                self.current_index = Some(count - 1);
                self.playing = true;
                Ok(())
            }
            Some(_) => Err(VlcError::NotFound("already at first playlist item".to_owned())),
            None => {
                self.current_index = Some(0);
                self.playing = true;
                Ok(())
            }
        }
    }

    pub fn next(&mut self) -> VlcResult<()> {
        let count = self.items.len();
        if count == 0 {
            return Err(VlcError::NotFound("playlist is empty".to_owned()));
        }
        match self.current_index {
            Some(idx) if idx + 1 < count => {
                self.current_index = Some(idx + 1);
                self.playing = true;
                Ok(())
            }
            Some(_) if self.repeat == PlaybackRepeat::All => {
                self.current_index = Some(0);
                self.playing = true;
                Ok(())
            }
            Some(_) => Err(VlcError::NotFound("no next playlist item".to_owned())),
            None => {
                self.current_index = Some(0);
                self.playing = true;
                Ok(())
            }
        }
    }

    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index < self.items.len() {
            self.current_index = Some(index);
            self.playing = true;
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "playlist index {index} out of bounds (count {})",
                self.items.len()
            )))
        }
    }

    pub fn insert_one(&mut self, index: usize, media: InputItem) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} exceeds length {}",
                self.items.len()
            )));
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.items.insert(index, PlaylistItem { id, media });
        if let Some(cur) = self.current_index {
            if index <= cur {
                self.current_index = Some(cur + 1);
            }
        }
        Ok(())
    }

    pub fn move_items(&mut self, from: usize, count: usize, target: usize) -> VlcResult<()> {
        let len = self.items.len();
        if count == 0 {
            return Ok(());
        }
        if from.saturating_add(count) > len || target >= len || target.saturating_add(count) > len {
            return Err(VlcError::NotFound(
                "move range out of playlist bounds".to_owned(),
            ));
        }

        let current_id = self.current_index.and_then(|i| self.items.get(i).map(|x| x.id));
        let drained: Vec<PlaylistItem> = self.items.drain(from..from + count).collect();
        let insert_at = target.min(self.items.len());
        self.items.splice(insert_at..insert_at, drained);

        if let Some(cid) = current_id {
            self.current_index = self.items.iter().position(|item| item.id == cid);
        }
        Ok(())
    }

    pub fn sort(&mut self, criteria: &[PlaylistSortCriterion]) -> VlcResult<()> {
        if criteria.is_empty() {
            return Ok(());
        }
        let current_id = self.current_index.and_then(|i| self.items.get(i).map(|x| x.id));

        self.items.sort_by(|a, b| {
            for c in criteria {
                let ord = compare_items(a.media(), b.media(), c.key);
                if ord != Ordering::Equal {
                    return match c.order {
                        PlaylistSortOrder::Ascending => ord,
                        PlaylistSortOrder::Descending => ord.reverse(),
                    };
                }
            }
            Ordering::Equal
        });

        if let Some(cid) = current_id {
            self.current_index = self.items.iter().position(|item| item.id == cid);
        }
        Ok(())
    }
}

fn compare_items(a: &InputItem, b: &InputItem, key: PlaylistSortKey) -> Ordering {
    match key {
        PlaylistSortKey::Title => {
            let sa = a.get_meta(MetaType::Title).unwrap_or(&a.name);
            let sb = b.get_meta(MetaType::Title).unwrap_or(&b.name);
            sa.cmp(sb)
        }
        PlaylistSortKey::Duration => a.duration.cmp(&b.duration),
        PlaylistSortKey::Artist => cmp_opt_str(a.get_meta(MetaType::Artist), b.get_meta(MetaType::Artist)),
        PlaylistSortKey::Album => cmp_opt_str(a.get_meta(MetaType::Album), b.get_meta(MetaType::Album)),
        PlaylistSortKey::AlbumArtist => cmp_opt_str(
            a.get_meta(MetaType::AlbumArtist),
            b.get_meta(MetaType::AlbumArtist),
        ),
        PlaylistSortKey::Genre => cmp_opt_str(a.get_meta(MetaType::Genre), b.get_meta(MetaType::Genre)),
        PlaylistSortKey::Date => cmp_opt_str(a.get_meta(MetaType::Date), b.get_meta(MetaType::Date)),
        PlaylistSortKey::TrackNumber => {
            cmp_opt_str(a.get_meta(MetaType::TrackNumber), b.get_meta(MetaType::TrackNumber))
        }
        PlaylistSortKey::DiscNumber => {
            cmp_opt_str(a.get_meta(MetaType::DiscNumber), b.get_meta(MetaType::DiscNumber))
        }
        PlaylistSortKey::Url => a.uri.cmp(&b.uri),
        PlaylistSortKey::Rating => cmp_opt_str(a.get_meta(MetaType::Rating), b.get_meta(MetaType::Rating)),
    }
}

fn cmp_opt_str(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => sa.cmp(sb),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Thread-safe VLC playlist handle (`vlc_playlist_t`).
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    inner: Arc<Mutex<PlaylistState>>,
}

impl Playlist {
    pub fn new() -> Self {
        Self::default()
    }

    /// Executes `f` while holding the playlist lock (`vlc_playlist_Lock` / `vlc_playlist_Unlock`).
    pub fn with_lock<R>(&self, f: impl FnOnce(&mut PlaylistState) -> R) -> R {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut guard)
    }

    pub fn count(&self) -> usize {
        self.with_lock(|pl| pl.count())
    }

    pub fn current_index(&self) -> Option<usize> {
        self.with_lock(|pl| pl.current_index())
    }
}

/// CLI client context (`struct cli_client`), capturing emitted lines (`cli_printf`).
#[derive(Debug, Default)]
pub struct CliClient {
    lines: Vec<String>,
}

impl CliClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a formatted line to the client output (`cli_printf`).
    pub fn printf(&mut self, msg: impl Into<String>) {
        self.lines.push(msg.into());
    }

    /// Returns all lines written to this client.
    pub fn output(&self) -> &[String] {
        &self.lines
    }

    /// Clears captured output lines.
    pub fn clear_output(&mut self) {
        self.lines.clear();
    }
}

fn cli_ngettext(singular: &str, plural: &str, count: usize) -> String {
    if count == 1 {
        singular.to_owned()
    } else {
        plural.to_owned()
    }
}

fn print_playlist(cl: &mut CliClient, playlist: &PlaylistState) {
    let count = playlist.count();
    let current = playlist.current_index();

    for i in 0..count {
        let Some(plitem) = playlist.get(i) else {
            continue;
        };
        let item = plitem.media();
        let len = item.duration;
        let selected = if current == Some(i) { '*' } else { ' ' };

        if len != INPUT_DURATION_INDEFINITE && len != VLC_TICK_INVALID {
            let buf = vlc_tick_to_str(len);
            cl.printf(format!("| {selected}{i} {} ({buf})", item.name));
        } else {
            cl.printf(format!("| {selected}{i} {}", item.name));
        }
    }
}

fn playlist_do_void(
    _cl: &mut CliClient,
    playlist: &Playlist,
    cb: fn(&mut PlaylistState) -> VlcResult<()>,
) -> VlcResult<()> {
    playlist.with_lock(cb)
}

/// CLI handler for `"prev"`.
pub fn playlist_prev(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, PlaylistState::prev)
}

/// CLI handler for `"next"`.
pub fn playlist_next(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, PlaylistState::next)
}

/// CLI handler for `"play"`.
pub fn playlist_play(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, PlaylistState::start)
}

fn playlist_do_stop(playlist: &mut PlaylistState) -> VlcResult<()> {
    playlist.stop();
    Ok(())
}

/// CLI handler for `"stop"`.
pub fn playlist_stop(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, playlist_do_stop)
}

fn playlist_do_clear(playlist: &mut PlaylistState) -> VlcResult<()> {
    playlist.stop();
    playlist.clear();
    Ok(())
}

/// CLI handler for `"clear"`.
pub fn playlist_clear(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, playlist_do_clear)
}

fn playlist_do_sort(playlist: &mut PlaylistState) -> VlcResult<()> {
    let criteria = [PlaylistSortCriterion {
        key: PlaylistSortKey::Artist,
        order: PlaylistSortOrder::Ascending,
    }];
    playlist.sort(&criteria)
}

/// CLI handler for `"sort"`.
pub fn playlist_sort(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_do_void(cl, playlist, playlist_do_sort)
}

/// CLI handler for `"playlist"`.
pub fn playlist_list(cl: &mut CliClient, _args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    cl.printf("+----[ Playlist ]");
    playlist.with_lock(|pl| print_playlist(cl, pl));
    cl.printf("+----[ End of playlist ]");
    Ok(())
}

fn playlist_repeat_common(
    _cl: &mut CliClient,
    args: &[&str],
    playlist: &Playlist,
    on_mode: PlaybackRepeat,
) -> VlcResult<()> {
    playlist.with_lock(|pl| {
        let cur_mode = pl.playback_repeat();
        let mut new_mode = if cur_mode == on_mode {
            PlaybackRepeat::None
        } else {
            on_mode
        };

        if let Some(&arg1) = args.get(1) {
            if arg1 == "on" {
                new_mode = on_mode;
            }
            if arg1 == "off" {
                new_mode = PlaybackRepeat::None;
            }
        }

        if new_mode != cur_mode {
            pl.set_playback_repeat(new_mode);
        }
    });
    Ok(())
}

/// CLI handler for `"repeat"`.
pub fn playlist_repeat(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_repeat_common(cl, args, playlist, PlaybackRepeat::Current)
}

/// CLI handler for `"loop"`.
pub fn playlist_loop(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_repeat_common(cl, args, playlist, PlaybackRepeat::All)
}

/// CLI handler for `"random"`.
pub fn playlist_random(
    _cl: &mut CliClient,
    args: &[&str],
    playlist: &Playlist,
) -> VlcResult<()> {
    playlist.with_lock(|pl| {
        let cur_mode = pl.playback_order();
        let mut new_mode = if cur_mode == PlaybackOrder::Random {
            PlaybackOrder::Normal
        } else {
            PlaybackOrder::Random
        };

        if let Some(&arg1) = args.get(1) {
            if arg1 == "on" {
                new_mode = PlaybackOrder::Random;
            }
            if arg1 == "off" {
                new_mode = PlaybackOrder::Normal;
            }
        }

        if new_mode != cur_mode {
            pl.set_playback_order(new_mode);
        }
    });
    Ok(())
}

fn parse_c_atoll_to_usize(s: &str) -> usize {
    let trimmed = s.trim_start();
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    let val = digits.parse::<i64>().unwrap_or(i64::MAX);
    let signed = if neg { val.saturating_neg() } else { val };
    if signed < 0 {
        usize::MAX
    } else {
        signed as usize
    }
}

fn parse_c_strtoul_auto(s: &str) -> usize {
    let trimmed = s.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        usize::from_str_radix(hex, 16).unwrap_or(0)
    } else if trimmed.starts_with('0') && trimmed.len() > 1 {
        usize::from_str_radix(&trimmed[1..], 8).unwrap_or(0)
    } else {
        trimmed.parse::<usize>().unwrap_or(0)
    }
}

/// CLI handler for `"goto"`.
pub fn playlist_goto(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    let arg = args.get(1).copied().unwrap_or("");
    let index = parse_c_atoll_to_usize(arg);

    playlist.with_lock(|pl| {
        let res = pl.play_at(index);
        if res.is_err() {
            let count = pl.count();
            let msg = cli_ngettext(
                &format!("Playlist has only {count} element"),
                &format!("Playlist has only {count} elements"),
                count,
            );
            cl.printf(msg);
        }
        res
    })
}

fn playlist_add_common(
    cl: &mut CliClient,
    args: &[&str],
    playlist: &Playlist,
    play: bool,
) -> VlcResult<()> {
    playlist.with_lock(|pl| {
        let mut count = pl.count();

        if args.len() > 2 {
            let mut i = 1usize;
            while i < args.len() {
                let raw = args[i];
                let mut item = if raw.contains("://") {
                    Some(InputItem::new(raw, None))
                } else {
                    vlc_path2uri(raw, None).map(|url| InputItem::new(url, None))
                };
                i += 1;

                while i < args.len() && args[i].starts_with(':') {
                    if let Some(ref mut it) = item {
                        if it.add_option(&args[i][1..], VLC_INPUT_OPTION_TRUSTED).is_err() {
                            item = None;
                        }
                    }
                    i += 1;
                }

                let Some(valid_item) = item else {
                    return Err(VlcError::NoMem);
                };

                if pl.insert_one(count, valid_item).is_ok() {
                    if play {
                        let _ = pl.play_at(count);
                    }
                    count += 1;
                }
            }
            return Ok(());
        }

        let arg = args.get(1).copied().unwrap_or("");
        if let Some(item) = parse_mrl(arg) {
            let verb = if play { "add" } else { "enqueue" };
            cl.printf(format!("Trying to {verb} {arg} to playlist."));

            if pl.insert_one(count, item).is_ok() && play {
                let _ = pl.play_at(count);
            }
        }
        Ok(())
    })
}

/// CLI handler for `"add"`.
pub fn playlist_add(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_add_common(cl, args, playlist, true)
}

/// CLI handler for `"enqueue"`.
pub fn playlist_enqueue(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    playlist_add_common(cl, args, playlist, false)
}

/// CLI handler for `"move"`.
pub fn playlist_move(cl: &mut CliClient, args: &[&str], playlist: &Playlist) -> VlcResult<()> {
    if args.len() != 3 {
        let cmd = args.first().copied().unwrap_or("move");
        cl.printf(format!("{cmd} expects two parameters"));
        return Err(VlcError::InvalidArg(format!("{cmd} expects two parameters")));
    }

    let from = parse_c_strtoul_auto(args[1]);
    let to = parse_c_strtoul_auto(args[2]);

    playlist.with_lock(|pl| {
        let size = pl.count();
        if from < size && to < size {
            pl.move_items(from, 1, to)
        } else {
            let msg = cli_ngettext(
                &format!("Playlist has only {size} element"),
                &format!("Playlist has only {size} elements"),
                size,
            );
            cl.printf(msg);
            Err(VlcError::NotFound(format!(
                "move index out of bounds (from={from}, to={to}, size={size})"
            )))
        }
    })
}

fn item_print(cl: &mut CliClient, item: &InputItem) {
    cl.printf("+----[ Meta data ]");
    cl.printf("| ");

    for kind in MetaType::ALL {
        if let Some(s) = item.get_meta(kind) {
            cl.printf(format!("| {}: {s}", kind.as_str()));
        }
    }

    for name in item.extra_meta_names() {
        if let Some(val) = item.get_extra_meta(&name) {
            cl.printf(format!("| {name}: {val}"));
        }
    }

    cl.printf("| ");

    for category in &item.categories {
        if category.is_hidden() {
            continue;
        }
        cl.printf(format!("+----[ {} ]", category.name));
        cl.printf("| ");
        for info in &category.infos {
            cl.printf(format!("| {}: {}", info.name, info.value));
        }
        cl.printf("| ");
    }

    cl.printf("+----[ end of stream info ]");
}

/// CLI handler for `"info"`.
pub fn playlist_item_info(
    cl: &mut CliClient,
    args: &[&str],
    playlist: &Playlist,
) -> VlcResult<()> {
    playlist.with_lock(|pl| {
        let idx = if args.len() >= 2 {
            parse_c_atoll_to_usize(args[1])
        } else {
            pl.current_index().unwrap_or(usize::MAX)
        };

        if let Some(plitem) = pl.get(idx) {
            item_print(cl, plitem.media());
            Ok(())
        } else {
            cl.printf("no input");
            Err(VlcError::NotFound("no input".to_owned()))
        }
    })
}

/// Callback signature for registered CLI commands (`cli_callback`).
pub type CliCallback = fn(&mut CliClient, &[&str], &Playlist) -> VlcResult<()>;

/// Command descriptor (`struct cli_handler`).
#[derive(Debug, Copy, Clone)]
pub struct CliHandler {
    pub name: &'static str,
    pub callback: CliCallback,
}

/// Static table of all playlist CLI commands (`cmds[]` in `playlist.c`).
pub const PLAYLIST_CMDS: &[CliHandler] = &[
    CliHandler {
        name: "playlist",
        callback: playlist_list,
    },
    CliHandler {
        name: "sort",
        callback: playlist_sort,
    },
    CliHandler {
        name: "play",
        callback: playlist_play,
    },
    CliHandler {
        name: "stop",
        callback: playlist_stop,
    },
    CliHandler {
        name: "clear",
        callback: playlist_clear,
    },
    CliHandler {
        name: "prev",
        callback: playlist_prev,
    },
    CliHandler {
        name: "next",
        callback: playlist_next,
    },
    CliHandler {
        name: "add",
        callback: playlist_add,
    },
    CliHandler {
        name: "repeat",
        callback: playlist_repeat,
    },
    CliHandler {
        name: "loop",
        callback: playlist_loop,
    },
    CliHandler {
        name: "random",
        callback: playlist_random,
    },
    CliHandler {
        name: "enqueue",
        callback: playlist_enqueue,
    },
    CliHandler {
        name: "goto",
        callback: playlist_goto,
    },
    CliHandler {
        name: "move",
        callback: playlist_move,
    },
    CliHandler {
        name: "info",
        callback: playlist_item_info,
    },
];

/// CLI command registry (`intf_thread_t` handler table equivalent).
#[derive(Debug, Clone)]
pub struct CliRegistry {
    playlist: Playlist,
    handlers: Vec<CliHandler>,
}

impl CliRegistry {
    pub fn new(playlist: Playlist) -> Self {
        Self {
            playlist,
            handlers: Vec::new(),
        }
    }

    /// Registers a slice of handlers (`RegisterHandlers`).
    pub fn register_handlers(&mut self, handlers: &[CliHandler]) {
        self.handlers.extend_from_slice(handlers);
    }

    /// Returns the registered handlers.
    pub fn handlers(&self) -> &[CliHandler] {
        &self.handlers
    }

    /// Returns the bound playlist.
    pub fn playlist(&self) -> &Playlist {
        &self.playlist
    }

    /// Dispatches a tokenized CLI command line (`args[0]` is command name).
    pub fn dispatch(&self, cl: &mut CliClient, args: &[&str]) -> VlcResult<()> {
        let Some(&cmd) = args.first() else {
            return Err(VlcError::InvalidArg("empty command".to_owned()));
        };
        let Some(handler) = self.handlers.iter().find(|h| h.name == cmd) else {
            return Err(VlcError::NotFound(format!("unknown command: {cmd}")));
        };
        (handler.callback)(cl, args, &self.playlist)
    }
}

/// Registers all playlist CLI commands (`RegisterPlaylist` in `playlist.c`).
pub fn register_playlist(registry: &mut CliRegistry) {
    registry.register_handlers(PLAYLIST_CMDS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mrl_extracts_uri_and_options() {
        let item = parse_mrl("  \"https://example.com/stream.mp4\" :no-audio :start-time=12  ")
            .expect("MRL should parse");
        assert_eq!(item.uri, "https://example.com/stream.mp4");
        assert_eq!(item.name, "stream.mp4");
        assert_eq!(
            item.options,
            vec![
                ("no-audio".to_owned(), VLC_INPUT_OPTION_TRUSTED),
                ("start-time=12".to_owned(), VLC_INPUT_OPTION_TRUSTED),
            ]
        );

        let local = parse_mrl("C:\\Media\\my song.flac :loop").expect("local path should parse");
        assert_eq!(local.uri, "file:///C:/Media/my%20song.flac");
        assert_eq!(local.options, vec![("loop".to_owned(), VLC_INPUT_OPTION_TRUSTED)]);
        assert!(parse_mrl("").is_none());
    }

    #[test]
    fn playlist_navigation_and_modes() {
        let playlist = Playlist::new();
        let mut reg = CliRegistry::new(playlist.clone());
        register_playlist(&mut reg);
        assert_eq!(reg.handlers().len(), 15);

        let mut cl = CliClient::new();
        reg.dispatch(&mut cl, &["add", "https://example.com/a.mp3"])
            .unwrap();
        reg.dispatch(&mut cl, &["enqueue", "https://example.com/b.mp3"])
            .unwrap();
        assert_eq!(playlist.count(), 2);
        assert_eq!(playlist.current_index(), Some(0));

        reg.dispatch(&mut cl, &["next"]).unwrap();
        assert_eq!(playlist.current_index(), Some(1));

        // Wrap around when loop ("repeat all") is enabled
        reg.dispatch(&mut cl, &["loop", "on"]).unwrap();
        reg.dispatch(&mut cl, &["next"]).unwrap();
        assert_eq!(playlist.current_index(), Some(0));

        reg.dispatch(&mut cl, &["prev"]).unwrap();
        assert_eq!(playlist.current_index(), Some(1));

        // Toggle repeat current & random
        reg.dispatch(&mut cl, &["repeat", "on"]).unwrap();
        assert_eq!(
            playlist.with_lock(|p| p.playback_repeat()),
            PlaybackRepeat::Current
        );
        reg.dispatch(&mut cl, &["repeat"]).unwrap();
        assert_eq!(
            playlist.with_lock(|p| p.playback_repeat()),
            PlaybackRepeat::None
        );

        reg.dispatch(&mut cl, &["random", "on"]).unwrap();
        assert_eq!(
            playlist.with_lock(|p| p.playback_order()),
            PlaybackOrder::Random
        );
        reg.dispatch(&mut cl, &["random", "off"]).unwrap();
        assert_eq!(
            playlist.with_lock(|p| p.playback_order()),
            PlaybackOrder::Normal
        );
    }

    #[test]
    fn playlist_move_goto_sort_and_clear() {
        let playlist = Playlist::new();
        playlist.with_lock(|pl| {
            let mut i1 = InputItem::new("https://example.com/1.mp3", Some("Track 1"));
            i1.set_meta(MetaType::Artist, "Zed");
            i1.duration = vlc_tick_from_sec(125);
            let mut i2 = InputItem::new("https://example.com/2.mp3", Some("Track 2"));
            i2.set_meta(MetaType::Artist, "Alpha");
            pl.insert_one(0, i1).unwrap();
            pl.insert_one(1, i2).unwrap();
        });

        let mut reg = CliRegistry::new(playlist.clone());
        register_playlist(&mut reg);
        let mut cl = CliClient::new();

        // Invalid move parameter count
        assert!(reg.dispatch(&mut cl, &["move", "0"]).is_err());
        // Out of bounds goto
        assert!(reg.dispatch(&mut cl, &["goto", "99"]).is_err());
        assert!(cl.output().last().unwrap().contains("2 elements"));

        // Valid goto & move
        reg.dispatch(&mut cl, &["goto", "1"]).unwrap();
        assert_eq!(playlist.current_index(), Some(1));
        reg.dispatch(&mut cl, &["move", "1", "0"]).unwrap();
        assert_eq!(playlist.current_index(), Some(0));

        // Sort by artist ascending ("Alpha" then "Zed")
        reg.dispatch(&mut cl, &["sort"]).unwrap();
        playlist.with_lock(|pl| {
            assert_eq!(pl.get(0).unwrap().media().get_meta(MetaType::Artist), Some("Alpha"));
            assert_eq!(pl.get(1).unwrap().media().get_meta(MetaType::Artist), Some("Zed"));
        });

        // List output formatting
        cl.clear_output();
        reg.dispatch(&mut cl, &["playlist"]).unwrap();
        assert_eq!(cl.output()[0], "+----[ Playlist ]");
        assert_eq!(cl.output()[1], "| *0 Track 2");
        assert_eq!(cl.output()[2], "|  1 Track 1 (00:02:05)");
        assert_eq!(cl.output()[3], "+----[ End of playlist ]");

        reg.dispatch(&mut cl, &["clear"]).unwrap();
        assert_eq!(playlist.count(), 0);
        assert_eq!(playlist.current_index(), None);
    }

    #[test]
    fn item_info_prints_meta_and_visible_categories() {
        let playlist = Playlist::new();
        playlist.with_lock(|pl| {
            let mut item = InputItem::new("https://example.com/song.ogg", Some("Song"));
            item.set_meta(MetaType::Title, "Song");
            item.set_extra_meta("ReplayGain", "-3.2 dB");

            let mut visible = InfoCategory::new("Stream 0");
            visible.infos.push(InfoEntry::new("Codec", "Vorbis"));
            let mut hidden = InfoCategory::new("Internal");
            hidden.hidden = true;
            hidden.infos.push(InfoEntry::new("Secret", "Hidden"));

            item.categories.push(visible);
            item.categories.push(hidden);
            pl.insert_one(0, item).unwrap();
            pl.play_at(0).unwrap();
        });

        let mut reg = CliRegistry::new(playlist);
        register_playlist(&mut reg);
        let mut cl = CliClient::new();

        reg.dispatch(&mut cl, &["info"]).unwrap();
        let out = cl.output();
        assert!(out.iter().any(|l| l == "| title: Song"));
        assert!(out.iter().any(|l| l == "| ReplayGain: -3.2 dB"));
        assert!(out.iter().any(|l| l == "+----[ Stream 0 ]"));
        assert!(out.iter().any(|l| l == "| Codec: Vorbis"));
        assert!(!out.iter().any(|l| l.contains("Internal")));
        assert_eq!(out.last().unwrap(), "+----[ end of stream info ]");

        cl.clear_output();
        assert!(reg.dispatch(&mut cl, &["info", "5"]).is_err());
        assert_eq!(cl.output(), ["no input".to_owned()].as_slice());
    }
}
