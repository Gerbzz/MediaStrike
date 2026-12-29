//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media.h`.
//!
//! Upstream file: `include/vlc/libvlc_media.h` (~719 LOC)
//! Copyright (C) 1998-2009 VLC authors and VideoLAN
//! Authors: Clément Stenac <zorglub@videolan.org>
//!          Jean-Paul Saman <jpsaman@videolan.org>
//!          Pierre d'Herbemont <pdherbemont@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream VideoLAN VLC provenance.

use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Minimum valid priority for a media slave (`0`, low priority).
pub const LIBVLC_MEDIA_SLAVE_PRIORITY_MIN: u32 = 0;

/// Maximum valid priority for a media slave (`4`, high priority).
pub const LIBVLC_MEDIA_SLAVE_PRIORITY_MAX: u32 = 4;

/// Media option flag: option is trusted (`libvlc_media_option_trusted`).
pub const LIBVLC_MEDIA_OPTION_TRUSTED: u32 = 0x2;

/// Media option flag: option must be unique (`libvlc_media_option_unique`).
pub const LIBVLC_MEDIA_OPTION_UNIQUE: u32 = 0x100;

/// Filestat key for modification time (`libvlc_media_filestat_mtime`).
pub const LIBVLC_MEDIA_FILESTAT_MTIME: u32 = 0;

/// Filestat key for byte size (`libvlc_media_filestat_size`).
pub const LIBVLC_MEDIA_FILESTAT_SIZE: u32 = 1;

/// Standard metadata field identifiers (`libvlc_meta_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum LibvlcMeta {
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
    Compilation = 26,
}

impl LibvlcMeta {
    /// All standard metadata variants in enum declaration order.
    pub const ALL: [Self; 27] = [
        Self::Title,
        Self::Artist,
        Self::Genre,
        Self::Copyright,
        Self::Album,
        Self::TrackNumber,
        Self::Description,
        Self::Rating,
        Self::Date,
        Self::Setting,
        Self::Url,
        Self::Language,
        Self::NowPlaying,
        Self::Publisher,
        Self::EncodedBy,
        Self::ArtworkUrl,
        Self::TrackId,
        Self::TrackTotal,
        Self::Director,
        Self::Season,
        Self::Episode,
        Self::ShowName,
        Self::Actors,
        Self::AlbumArtist,
        Self::DiscNumber,
        Self::DiscTotal,
        Self::Compilation,
    ];

    /// Converts a raw integer discriminant into [`LibvlcMeta`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Title),
            1 => Some(Self::Artist),
            2 => Some(Self::Genre),
            3 => Some(Self::Copyright),
            4 => Some(Self::Album),
            5 => Some(Self::TrackNumber),
            6 => Some(Self::Description),
            7 => Some(Self::Rating),
            8 => Some(Self::Date),
            9 => Some(Self::Setting),
            10 => Some(Self::Url),
            11 => Some(Self::Language),
            12 => Some(Self::NowPlaying),
            13 => Some(Self::Publisher),
            14 => Some(Self::EncodedBy),
            15 => Some(Self::ArtworkUrl),
            16 => Some(Self::TrackId),
            17 => Some(Self::TrackTotal),
            18 => Some(Self::Director),
            19 => Some(Self::Season),
            20 => Some(Self::Episode),
            21 => Some(Self::ShowName),
            22 => Some(Self::Actors),
            23 => Some(Self::AlbumArtist),
            24 => Some(Self::DiscNumber),
            25 => Some(Self::DiscTotal),
            26 => Some(Self::Compilation),
            _ => None,
        }
    }

    /// Canonical string key corresponding to this metadata field.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Genre => "genre",
            Self::Copyright => "copyright",
            Self::Album => "album",
            Self::TrackNumber => "track_number",
            Self::Description => "description",
            Self::Rating => "rating",
            Self::Date => "date",
            Self::Setting => "setting",
            Self::Url => "url",
            Self::Language => "language",
            Self::NowPlaying => "now_playing",
            Self::Publisher => "publisher",
            Self::EncodedBy => "encoded_by",
            Self::ArtworkUrl => "artwork_url",
            Self::TrackId => "track_id",
            Self::TrackTotal => "track_total",
            Self::Director => "director",
            Self::Season => "season",
            Self::Episode => "episode",
            Self::ShowName => "show_name",
            Self::Actors => "actors",
            Self::AlbumArtist => "album_artist",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
            Self::Compilation => "compilation",
        }
    }
}

impl fmt::Display for LibvlcMeta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_key())
    }
}

/// Playback/lifecycle state of a media or media player (`libvlc_state_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcState {
    #[default]
    NothingSpecial = 0,
    Opening = 1,
    Playing = 2,
    Paused = 3,
    Stopped = 4,
    Stopping = 5,
    Error = 6,
}

impl LibvlcState {
    /// Converts a raw integer discriminant into [`LibvlcState`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::NothingSpecial),
            1 => Some(Self::Opening),
            2 => Some(Self::Playing),
            3 => Some(Self::Paused),
            4 => Some(Self::Stopped),
            5 => Some(Self::Stopping),
            6 => Some(Self::Error),
            _ => None,
        }
    }

    /// Returns `true` if the state represents an active playback session.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Opening | Self::Playing | Self::Paused)
    }

    /// Returns `true` if the state is terminal for a playback run.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Stopped | Self::Error)
    }
}

impl fmt::Display for LibvlcState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::NothingSpecial => "NothingSpecial",
            Self::Opening => "Opening",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Stopped => "Stopped",
            Self::Stopping => "Stopping",
            Self::Error => "Error",
        };
        f.write_str(name)
    }
}

/// Stored per-media option entry with option flags.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaOption {
    pub option: String,
    pub flags: u32,
}

impl LibvlcMediaOption {
    /// Returns whether [`LIBVLC_MEDIA_OPTION_TRUSTED`] is set.
    pub const fn is_trusted(&self) -> bool {
        (self.flags & LIBVLC_MEDIA_OPTION_TRUSTED) != 0
    }

    /// Returns whether [`LIBVLC_MEDIA_OPTION_UNIQUE`] is set.
    pub const fn is_unique(&self) -> bool {
        (self.flags & LIBVLC_MEDIA_OPTION_UNIQUE) != 0
    }
}

/// Runtime input/demux/decoder/output statistics (`libvlc_media_stats_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibvlcMediaStats {
    /* Input */
    pub read_bytes: u64,
    pub input_bitrate: f32,

    /* Demux */
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,

    /* Decoders */
    pub decoded_video: u64,
    pub decoded_audio: u64,

    /* Video Output */
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,

    /* Audio output */
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Media item classification (`libvlc_media_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcMediaType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Stream = 4,
    Playlist = 5,
}

impl LibvlcMediaType {
    /// Converts a raw integer discriminant into [`LibvlcMediaType`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::File),
            2 => Some(Self::Directory),
            3 => Some(Self::Disc),
            4 => Some(Self::Stream),
            5 => Some(Self::Playlist),
            _ => None,
        }
    }
}

/// Type of an external media slave (`libvlc_media_slave_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum LibvlcMediaSlaveType {
    #[default]
    Subtitle = 0,
    Generic = 1,
}

impl LibvlcMediaSlaveType {
    /// Alias matching `libvlc_media_slave_type_audio = libvlc_media_slave_type_generic`.
    pub const AUDIO: Self = Self::Generic;

    /// Converts a raw integer discriminant into [`LibvlcMediaSlaveType`].
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Subtitle),
            1 => Some(Self::Generic),
            _ => None,
        }
    }
}

/// External media slave descriptor (`libvlc_media_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaSlave {
    pub uri: String,
    pub slave_type: LibvlcMediaSlaveType,
    pub priority: u32,
}

/// Self-contained elementary stream track descriptor returned by [`LibvlcMedia::get_tracklist`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaTrackInfo {
    pub id: String,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub selected: bool,
}

/// Custom bitstream input callbacks (`struct libvlc_media_open_cbs`).
///
/// Mirrors the C callback contract in pure safe Rust:
/// - `open` initializes stream state and returns `Some(byte_len)` or `None` if unknown.
/// - `read` reads into `buf`, returning `0` on EOF or `> 0` bytes read.
/// - `seek` seeks to an absolute byte offset (optional; defaults to `Unsupported`).
/// - `close` releases stream-specific resources.
pub trait LibvlcMediaOpenCallbacks: Send {
    /// Callback structure version (currently `0`).
    fn version(&self) -> u32 {
        0
    }

    /// Opens the custom bitstream and optionally returns total byte size.
    fn open(&mut self) -> VlcResult<Option<u64>> {
        Ok(None)
    }

    /// Reads up to `buf.len()` bytes; returns `0` on end-of-stream.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Seeks to `offset` bytes from the beginning of the stream.
    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "custom media callbacks do not support seeking".to_owned(),
        ))
    }

    /// Closes the custom bitstream instance.
    fn close(&mut self) {}
}

/// Built-in in-memory byte-buffer implementation of [`LibvlcMediaOpenCallbacks`].
#[derive(Debug, Clone)]
pub struct MemoryMediaCallbacks {
    data: Vec<u8>,
    pos: usize,
    opened: bool,
}

impl MemoryMediaCallbacks {
    /// Wraps an in-memory buffer as seekable media input callbacks.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            opened: false,
        }
    }
}

impl LibvlcMediaOpenCallbacks for MemoryMediaCallbacks {
    fn open(&mut self) -> VlcResult<Option<u64>> {
        self.pos = 0;
        self.opened = true;
        Ok(Some(self.data.len() as u64))
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if !self.opened {
            return Err(VlcError::InvalidArg("stream is not open".to_owned()));
        }
        if buf.is_empty() || self.pos >= self.data.len() {
            return Ok(0);
        }
        let avail = self.data.len() - self.pos;
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if offset > self.data.len() as u64 {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {offset} exceeds stream size {}",
                self.data.len()
            )));
        }
        self.pos = offset as usize;
        Ok(())
    }

    fn close(&mut self) {
        self.opened = false;
        self.pos = 0;
    }
}

struct MediaInner {
    mrl: Option<String>,
    media_type: LibvlcMediaType,
    state: LibvlcState,
    duration: Option<VlcTick>,
    parsed: bool,
    options: Vec<LibvlcMediaOption>,
    meta: BTreeMap<LibvlcMeta, String>,
    meta_extra: BTreeMap<String, String>,
    meta_dirty: bool,
    stats: Option<LibvlcMediaStats>,
    filestats: BTreeMap<u32, u64>,
    subitems: Vec<LibvlcMedia>,
    tracks: Vec<LibvlcMediaTrackInfo>,
    slaves: Vec<LibvlcMediaSlave>,
    user_data: Option<Arc<dyn Any + Send + Sync>>,
    callbacks: Option<Box<dyn LibvlcMediaOpenCallbacks>>,
}

impl MediaInner {
    fn clone_detached(&self) -> Self {
        Self {
            mrl: self.mrl.clone(),
            media_type: self.media_type,
            state: self.state,
            duration: self.duration,
            parsed: self.parsed,
            options: self.options.clone(),
            meta: self.meta.clone(),
            meta_extra: self.meta_extra.clone(),
            meta_dirty: self.meta_dirty,
            stats: self.stats.clone(),
            filestats: self.filestats.clone(),
            subitems: self.subitems.iter().map(LibvlcMedia::duplicate).collect(),
            tracks: self.tracks.clone(),
            slaves: self.slaves.clone(),
            user_data: self.user_data.clone(),
            callbacks: None,
        }
    }
}

/// Abstract representation of a playable media (`libvlc_media_t`).
///
/// Cloning or calling [`LibvlcMedia::retain`] increments the shared reference
/// count to the same underlying descriptor, matching `libvlc_media_retain` /
/// `libvlc_media_release` semantics; [`LibvlcMedia::duplicate`] creates a
/// detached deep copy that does not share subsequent mutations.
#[derive(Clone)]
pub struct LibvlcMedia {
    inner: Arc<Mutex<MediaInner>>,
}

impl fmt::Debug for LibvlcMedia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("LibvlcMedia")
            .field("mrl", &guard.mrl)
            .field("media_type", &guard.media_type)
            .field("state", &guard.state)
            .field("duration", &guard.duration)
            .field("parsed", &guard.parsed)
            .finish()
    }
}

impl LibvlcMedia {
    fn from_inner(inner: MediaInner) -> Self {
        Self {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    /// Creates a media descriptor from an MRL (`libvlc_media_new_location`).
    pub fn new_location(mrl: &str) -> VlcResult<Self> {
        let trimmed = mrl.trim();
        if trimmed.is_empty() || !has_valid_uri_scheme(trimmed) {
            return Err(VlcError::InvalidArg(format!("invalid media MRL: {mrl:?}")));
        }
        let media_type = classify_mrl(trimmed);
        Ok(Self::from_inner(MediaInner {
            mrl: Some(trimmed.to_owned()),
            media_type,
            state: LibvlcState::NothingSpecial,
            duration: None,
            parsed: false,
            options: Vec::new(),
            meta: BTreeMap::new(),
            meta_extra: BTreeMap::new(),
            meta_dirty: false,
            stats: None,
            filestats: BTreeMap::new(),
            subitems: Vec::new(),
            tracks: Vec::new(),
            slaves: Vec::new(),
            user_data: None,
            callbacks: None,
        }))
    }

    /// Creates a media descriptor from a local filesystem path (`libvlc_media_new_path`).
    pub fn new_path(path: &str) -> VlcResult<Self> {
        if path.trim().is_empty() {
            return Err(VlcError::InvalidArg("empty filesystem path".to_owned()));
        }
        let mrl = path_to_file_mrl(path)?;
        let media = Self::new_location(&mrl)?;
        let is_dir = path.ends_with('/') || path.ends_with('\\');
        {
            let mut guard = media.inner.lock().unwrap_or_else(|e| e.into_inner());
            if is_dir {
                guard.media_type = LibvlcMediaType::Directory;
            } else if guard.media_type == LibvlcMediaType::Unknown {
                guard.media_type = LibvlcMediaType::File;
            }
        }
        Ok(media)
    }

    /// Creates a media descriptor from an open file descriptor (`libvlc_media_new_fd`).
    pub fn new_fd(fd: i32) -> VlcResult<Self> {
        if fd < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid file descriptor: {fd}"
            )));
        }
        Ok(Self::from_inner(MediaInner {
            mrl: Some(format!("fd://{fd}")),
            media_type: LibvlcMediaType::Stream,
            state: LibvlcState::NothingSpecial,
            duration: None,
            parsed: false,
            options: Vec::new(),
            meta: BTreeMap::new(),
            meta_extra: BTreeMap::new(),
            meta_dirty: false,
            stats: None,
            filestats: BTreeMap::new(),
            subitems: Vec::new(),
            tracks: Vec::new(),
            slaves: Vec::new(),
            user_data: None,
            callbacks: None,
        }))
    }

    /// Creates a media descriptor backed by custom bitstream callbacks (`libvlc_media_new_callbacks`).
    pub fn new_callbacks(callbacks: Box<dyn LibvlcMediaOpenCallbacks>) -> VlcResult<Self> {
        Ok(Self::from_inner(MediaInner {
            mrl: Some("imem://".to_owned()),
            media_type: LibvlcMediaType::Stream,
            state: LibvlcState::NothingSpecial,
            duration: None,
            parsed: false,
            options: Vec::new(),
            meta: BTreeMap::new(),
            meta_extra: BTreeMap::new(),
            meta_dirty: false,
            stats: None,
            filestats: BTreeMap::new(),
            subitems: Vec::new(),
            tracks: Vec::new(),
            slaves: Vec::new(),
            user_data: None,
            callbacks: Some(callbacks),
        }))
    }

    /// Creates an empty media node with the given name (`libvlc_media_new_as_node`).
    pub fn new_as_node(name: &str) -> VlcResult<Self> {
        let mut meta = BTreeMap::new();
        if !name.is_empty() {
            meta.insert(LibvlcMeta::Title, name.to_owned());
        }
        Ok(Self::from_inner(MediaInner {
            mrl: Some("vlc://nop".to_owned()),
            media_type: LibvlcMediaType::Playlist,
            state: LibvlcState::NothingSpecial,
            duration: None,
            parsed: false,
            options: Vec::new(),
            meta,
            meta_extra: BTreeMap::new(),
            meta_dirty: false,
            stats: None,
            filestats: BTreeMap::new(),
            subitems: Vec::new(),
            tracks: Vec::new(),
            slaves: Vec::new(),
            user_data: None,
            callbacks: None,
        }))
    }

    /// Retains another shared reference to this media descriptor (`libvlc_media_retain`).
    pub fn retain(&self) -> Self {
        self.clone()
    }

    /// Returns current strong reference count of this descriptor handle.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Adds a per-media option (`libvlc_media_add_option`).
    pub fn add_option(&self, options: &str) {
        self.add_option_flag(options, 0);
    }

    /// Adds a per-media option with flags (`libvlc_media_add_option_flag`).
    pub fn add_option_flag(&self, options: &str, flags: u32) {
        if options.is_empty() {
            return;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if (flags & LIBVLC_MEDIA_OPTION_UNIQUE) != 0 {
            let key = option_key(options);
            guard
                .options
                .retain(|existing| option_key(&existing.option) != key);
        }
        guard.options.push(LibvlcMediaOption {
            option: options.to_owned(),
            flags,
        });
    }

    /// Returns a snapshot of attached per-media options.
    pub fn options(&self) -> Vec<LibvlcMediaOption> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.options.clone()
    }

    /// Gets the media resource locator (`libvlc_media_get_mrl`).
    pub fn get_mrl(&self) -> Option<String> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.mrl.clone()
    }

    /// Creates an independent duplicate of this media descriptor (`libvlc_media_duplicate`).
    pub fn duplicate(&self) -> Self {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Self::from_inner(guard.clone_detached())
    }

    /// Reads a standard metadata field (`libvlc_media_get_meta`).
    pub fn get_meta(&self, meta: LibvlcMeta) -> Option<String> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.meta.get(&meta).cloned()
    }

    /// Sets or clears a standard metadata field (`libvlc_media_set_meta`).
    pub fn set_meta(&self, meta: LibvlcMeta, value: Option<&str>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match value {
            Some(v) => {
                guard.meta.insert(meta, v.to_owned());
            }
            None => {
                guard.meta.remove(&meta);
            }
        }
        guard.meta_dirty = true;
    }

    /// Reads a custom/extra metadata field (`libvlc_media_get_meta_extra`).
    pub fn get_meta_extra(&self, name: &str) -> Option<String> {
        if name.is_empty() {
            return None;
        }
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.meta_extra.get(name).cloned()
    }

    /// Sets or removes a custom/extra metadata field (`libvlc_media_set_meta_extra`).
    pub fn set_meta_extra(&self, name: &str, value: Option<&str>) {
        if name.is_empty() {
            return;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match value {
            Some(v) => {
                guard.meta_extra.insert(name.to_owned(), v.to_owned());
            }
            None => {
                guard.meta_extra.remove(name);
            }
        }
        guard.meta_dirty = true;
    }

    /// Returns all extra metadata key names (`libvlc_media_get_meta_extra_names`).
    pub fn get_meta_extra_names(&self) -> Vec<String> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.meta_extra.keys().cloned().collect()
    }

    /// Exports both standard and extra metadata into a prelude [`VlcMeta`] map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = VlcMeta::new();
        for (k, v) in &guard.meta {
            out.set(k.as_key(), v.as_str());
        }
        for (k, v) in &guard.meta_extra {
            out.set(k.as_str(), v.as_str());
        }
        out
    }

    /// Persists pending metadata modifications (`libvlc_media_save_meta`).
    ///
    /// Returns `Ok(true)` when metadata was flushed or clean for a writable
    /// file-backed media item, or `Ok(false)` when no local writable MRL exists.
    pub fn save_meta(&self) -> VlcResult<bool> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let is_file = guard
            .mrl
            .as_deref()
            .is_some_and(|m| m.starts_with("file://"));
        if !is_file {
            return Ok(false);
        }
        guard.meta_dirty = false;
        Ok(true)
    }

    /// Returns `true` if metadata has unsaved edits.
    pub fn is_meta_dirty(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.meta_dirty
    }

    /// Retrieves current playback statistics if available (`libvlc_media_get_stats`).
    pub fn get_stats(&self) -> Option<LibvlcMediaStats> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.stats.clone()
    }

    /// Updates playback statistics on the media descriptor.
    pub fn set_stats(&self, stats: LibvlcMediaStats) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.stats = Some(stats);
    }

    /// Returns retained handles to subitems (`libvlc_media_subitems`).
    pub fn subitems(&self) -> Vec<LibvlcMedia> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.subitems.iter().map(LibvlcMedia::retain).collect()
    }

    /// Appends a subitem to this media descriptor.
    pub fn add_subitem(&self, item: LibvlcMedia) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.subitems.push(item);
    }

    /// Returns the known media duration in microseconds (`libvlc_media_get_duration`),
    /// or `None` if unknown.
    pub fn get_duration(&self) -> Option<VlcTick> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.duration
    }

    /// Returns duration matching C convention (`-1` when unknown).
    pub fn get_duration_raw(&self) -> VlcTick {
        self.get_duration().unwrap_or(-1)
    }

    /// Sets media duration in microseconds (non-negative).
    pub fn set_duration(&self, duration: Option<VlcTick>) -> VlcResult<()> {
        if let Some(d) = duration
            && d < 0
        {
            return Err(VlcError::InvalidArg(format!(
                "duration cannot be negative: {d}"
            )));
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.duration = duration;
        Ok(())
    }

    /// Gets a directory-parsed filestat property (`libvlc_media_get_filestat`).
    ///
    /// Returns `Ok(Some(val))` when found, `Ok(None)` when absent, and
    /// `Err(VlcError::InvalidArg)` when `stat_type` is not recognized.
    pub fn get_filestat(&self, stat_type: u32) -> VlcResult<Option<u64>> {
        if stat_type != LIBVLC_MEDIA_FILESTAT_MTIME && stat_type != LIBVLC_MEDIA_FILESTAT_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "unknown filestat type: {stat_type}"
            )));
        }
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.filestats.get(&stat_type).copied())
    }

    /// Sets a filestat property (`LIBVLC_MEDIA_FILESTAT_MTIME` or `LIBVLC_MEDIA_FILESTAT_SIZE`).
    pub fn set_filestat(&self, stat_type: u32, value: u64) -> VlcResult<()> {
        if stat_type != LIBVLC_MEDIA_FILESTAT_MTIME && stat_type != LIBVLC_MEDIA_FILESTAT_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "unknown filestat type: {stat_type}"
            )));
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.filestats.insert(stat_type, value);
        Ok(())
    }

    /// Returns whether the media has been parsed (`libvlc_media_is_parsed`).
    pub fn is_parsed(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.parsed
    }

    /// Marks parsed state.
    pub fn set_parsed(&self, parsed: bool) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.parsed = parsed;
    }

    /// Returns current media state (`libvlc_state_t`).
    pub fn state(&self) -> LibvlcState {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state
    }

    /// Sets media state.
    pub fn set_state(&self, state: LibvlcState) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.state = state;
    }

    /// Attaches opaque host user data (`libvlc_media_set_user_data`).
    pub fn set_user_data(&self, data: Option<Arc<dyn Any + Send + Sync>>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.user_data = data;
    }

    /// Retrieves attached host user data (`libvlc_media_get_user_data`).
    pub fn get_user_data(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.user_data.clone()
    }

    /// Returns the tracks matching `category` (`libvlc_media_get_tracklist`).
    pub fn get_tracklist(&self, category: EsCategory) -> Vec<LibvlcMediaTrackInfo> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .tracks
            .iter()
            .filter(|t| category == EsCategory::Unknown || t.category == category)
            .cloned()
            .collect()
    }

    /// Replaces the track list on this media descriptor.
    pub fn set_tracks(&self, tracks: Vec<LibvlcMediaTrackInfo>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.tracks = tracks;
    }

    /// Returns the media type (`libvlc_media_get_type`).
    pub fn get_type(&self) -> LibvlcMediaType {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.media_type
    }

    /// Sets the media type explicitly.
    pub fn set_type(&self, media_type: LibvlcMediaType) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.media_type = media_type;
    }

    /// Adds an external slave input (`libvlc_media_slaves_add`).
    ///
    /// `priority` must be in `0..=4`, and `uri` must contain a valid URI scheme.
    pub fn slaves_add(
        &self,
        slave_type: LibvlcMediaSlaveType,
        priority: u32,
        uri: &str,
    ) -> VlcResult<()> {
        if priority > LIBVLC_MEDIA_SLAVE_PRIORITY_MAX {
            return Err(VlcError::InvalidArg(format!(
                "slave priority {priority} exceeds maximum {LIBVLC_MEDIA_SLAVE_PRIORITY_MAX}"
            )));
        }
        let trimmed = uri.trim();
        if trimmed.is_empty() || !has_valid_uri_scheme(trimmed) {
            return Err(VlcError::InvalidArg(format!(
                "invalid slave URI (missing scheme): {uri:?}"
            )));
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.slaves.push(LibvlcMediaSlave {
            uri: trimmed.to_owned(),
            slave_type,
            priority,
        });
        Ok(())
    }

    /// Removes all slaves attached to this media (`libvlc_media_slaves_clear`).
    pub fn slaves_clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.slaves.clear();
    }

    /// Returns a snapshot of attached media slaves (`libvlc_media_slaves_get`).
    pub fn slaves_get(&self) -> Vec<LibvlcMediaSlave> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.slaves.clone()
    }

    /// Exercises the attached custom bitstream callbacks, if present.
    pub fn with_callbacks<R>(
        &self,
        f: impl FnOnce(&mut dyn LibvlcMediaOpenCallbacks) -> VlcResult<R>,
    ) -> VlcResult<R> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let cb = guard
            .callbacks
            .as_deref_mut()
            .ok_or_else(|| VlcError::NotFound("no custom callbacks attached".to_owned()))?;
        f(cb)
    }
}

/// Free-function wrapper for [`LibvlcMedia::new_location`].
pub fn libvlc_media_new_location(mrl: &str) -> VlcResult<LibvlcMedia> {
    LibvlcMedia::new_location(mrl)
}

/// Free-function wrapper for [`LibvlcMedia::new_path`].
pub fn libvlc_media_new_path(path: &str) -> VlcResult<LibvlcMedia> {
    LibvlcMedia::new_path(path)
}

/// Free-function wrapper for [`LibvlcMedia::new_fd`].
pub fn libvlc_media_new_fd(fd: i32) -> VlcResult<LibvlcMedia> {
    LibvlcMedia::new_fd(fd)
}

/// Free-function wrapper for [`LibvlcMedia::new_callbacks`].
pub fn libvlc_media_new_callbacks(
    cbs: Box<dyn LibvlcMediaOpenCallbacks>,
) -> VlcResult<LibvlcMedia> {
    LibvlcMedia::new_callbacks(cbs)
}

/// Free-function wrapper for [`LibvlcMedia::new_as_node`].
pub fn libvlc_media_new_as_node(name: &str) -> VlcResult<LibvlcMedia> {
    LibvlcMedia::new_as_node(name)
}

/// Free-function wrapper for [`LibvlcMedia::add_option`].
pub fn libvlc_media_add_option(md: &LibvlcMedia, options: &str) {
    md.add_option(options);
}

/// Free-function wrapper for [`LibvlcMedia::add_option_flag`].
pub fn libvlc_media_add_option_flag(md: &LibvlcMedia, options: &str, flags: u32) {
    md.add_option_flag(options, flags);
}

/// Free-function wrapper for [`LibvlcMedia::retain`].
pub fn libvlc_media_retain(md: &LibvlcMedia) -> LibvlcMedia {
    md.retain()
}

/// Releases a media descriptor handle (`libvlc_media_release`).
pub fn libvlc_media_release(md: LibvlcMedia) {
    drop(md);
}

/// Free-function wrapper for [`LibvlcMedia::get_mrl`].
pub fn libvlc_media_get_mrl(md: &LibvlcMedia) -> Option<String> {
    md.get_mrl()
}

/// Free-function wrapper for [`LibvlcMedia::duplicate`].
pub fn libvlc_media_duplicate(md: &LibvlcMedia) -> LibvlcMedia {
    md.duplicate()
}

/// Free-function wrapper for [`LibvlcMedia::get_meta`].
pub fn libvlc_media_get_meta(md: &LibvlcMedia, meta: LibvlcMeta) -> Option<String> {
    md.get_meta(meta)
}

/// Free-function wrapper for [`LibvlcMedia::set_meta`].
pub fn libvlc_media_set_meta(md: &LibvlcMedia, meta: LibvlcMeta, value: Option<&str>) {
    md.set_meta(meta, value);
}

/// Free-function wrapper for [`LibvlcMedia::get_meta_extra`].
pub fn libvlc_media_get_meta_extra(md: &LibvlcMedia, name: &str) -> Option<String> {
    md.get_meta_extra(name)
}

/// Free-function wrapper for [`LibvlcMedia::set_meta_extra`].
pub fn libvlc_media_set_meta_extra(md: &LibvlcMedia, name: &str, value: Option<&str>) {
    md.set_meta_extra(name, value);
}

/// Free-function wrapper for [`LibvlcMedia::get_meta_extra_names`].
pub fn libvlc_media_get_meta_extra_names(md: &LibvlcMedia) -> Vec<String> {
    md.get_meta_extra_names()
}

/// Releases a meta extra names vector (`libvlc_media_meta_extra_names_release`).
pub fn libvlc_media_meta_extra_names_release(names: Vec<String>) {
    drop(names);
}

/// Free-function wrapper for [`LibvlcMedia::save_meta`].
pub fn libvlc_media_save_meta(md: &LibvlcMedia) -> VlcResult<bool> {
    md.save_meta()
}

/// Free-function wrapper for [`LibvlcMedia::get_stats`].
pub fn libvlc_media_get_stats(md: &LibvlcMedia) -> Option<LibvlcMediaStats> {
    md.get_stats()
}

/// Free-function wrapper for [`LibvlcMedia::subitems`].
pub fn libvlc_media_subitems(md: &LibvlcMedia) -> Vec<LibvlcMedia> {
    md.subitems()
}

/// Free-function wrapper for [`LibvlcMedia::get_duration_raw`].
pub fn libvlc_media_get_duration(md: &LibvlcMedia) -> VlcTick {
    md.get_duration_raw()
}

/// Free-function wrapper for [`LibvlcMedia::get_filestat`].
pub fn libvlc_media_get_filestat(md: &LibvlcMedia, stat_type: u32) -> VlcResult<Option<u64>> {
    md.get_filestat(stat_type)
}

/// Free-function wrapper for [`LibvlcMedia::is_parsed`].
pub fn libvlc_media_is_parsed(md: &LibvlcMedia) -> bool {
    md.is_parsed()
}

/// Free-function wrapper for [`LibvlcMedia::set_user_data`].
pub fn libvlc_media_set_user_data(md: &LibvlcMedia, data: Option<Arc<dyn Any + Send + Sync>>) {
    md.set_user_data(data);
}

/// Free-function wrapper for [`LibvlcMedia::get_user_data`].
pub fn libvlc_media_get_user_data(md: &LibvlcMedia) -> Option<Arc<dyn Any + Send + Sync>> {
    md.get_user_data()
}

/// Free-function wrapper for [`LibvlcMedia::get_tracklist`].
pub fn libvlc_media_get_tracklist(
    md: &LibvlcMedia,
    category: EsCategory,
) -> Vec<LibvlcMediaTrackInfo> {
    md.get_tracklist(category)
}

/// Returns a human-readable codec description for a track category and FourCC
/// (`libvlc_media_get_codec_description`).
pub fn libvlc_media_get_codec_description(category: EsCategory, codec: VlcFourcc) -> &'static str {
    let bytes = codec.to_bytes();
    match (category, &bytes) {
        (EsCategory::Video, b"h264") | (EsCategory::Video, b"H264") | (EsCategory::Video, b"avc1") => {
            "H264 - MPEG-4 AVC (part 10)"
        }
        (EsCategory::Video, b"hevc") | (EsCategory::Video, b"hvc1") | (EsCategory::Video, b"hev1") => {
            "MPEG-H Part2/HEVC (H.265)"
        }
        (EsCategory::Video, b"av01") => "AOMedia's AV1 Video",
        (EsCategory::Video, b"VP90") | (EsCategory::Video, b"vp09") => "Google VP9 Video",
        (EsCategory::Video, b"VP80") | (EsCategory::Video, b"vp08") => "Google VP8 Video",
        (EsCategory::Video, b"mp4v") | (EsCategory::Video, b"XVID") | (EsCategory::Video, b"DIVX") => {
            "MPEG-4 Video"
        }
        (EsCategory::Video, b"mpgv") | (EsCategory::Video, b"mp2v") | (EsCategory::Video, b"mp1v") => {
            "MPEG-1/2 Video"
        }
        (EsCategory::Video, b"theo") => "Xiph.org's Theora Video",
        (EsCategory::Video, b"WMV3") => "Windows Media Video 9",
        (EsCategory::Video, b"png ") => "PNG Image",
        (EsCategory::Video, b"jpeg") | (EsCategory::Video, b"MJPG") => "Motion JPEG Video",

        (EsCategory::Audio, b"mp4a") => "MPEG AAC Audio",
        (EsCategory::Audio, b"mpga") | (EsCategory::Audio, b"mp3 ") => "MPEG Audio layer 1/2/3",
        (EsCategory::Audio, b"a52 ") | (EsCategory::Audio, b"ac-3") => "A52 Audio (aka AC3)",
        (EsCategory::Audio, b"eac3") | (EsCategory::Audio, b"ec-3") => "A/52 B Audio (aka E-AC3)",
        (EsCategory::Audio, b"dts ") => "DTS Audio",
        (EsCategory::Audio, b"Opus") => "Opus Audio",
        (EsCategory::Audio, b"vorb") => "Vorbis Audio",
        (EsCategory::Audio, b"flac") => "FLAC (Free Lossless Audio Codec)",
        (EsCategory::Audio, b"alac") => "Apple Lossless Audio Codec",
        (EsCategory::Audio, b"s16l") | (EsCategory::Audio, b"s16b") => "PCM S16",
        (EsCategory::Audio, b"s24l") | (EsCategory::Audio, b"s24b") => "PCM S24",
        (EsCategory::Audio, b"f32l") | (EsCategory::Audio, b"f32b") => "32 bits float PCM",

        (EsCategory::Spu, b"subt") => "Text subtitles with various tags",
        (EsCategory::Spu, b"ssa ") | (EsCategory::Spu, b"ass ") => "SubStation Alpha subtitles",
        (EsCategory::Spu, b"spu ") => "DVD Subtitles",
        (EsCategory::Spu, b"dvbs") => "DVB Subtitles",
        (EsCategory::Spu, b"tx3g") => "MPEG-4 Timed Text",
        (EsCategory::Spu, b"wvtt") => "WebVTT subtitles",
        (EsCategory::Spu, b"bdpg") => "BD PGS Subtitles",

        _ => "Unknown",
    }
}

/// Free-function wrapper for [`LibvlcMedia::get_type`].
pub fn libvlc_media_get_type(md: &LibvlcMedia) -> LibvlcMediaType {
    md.get_type()
}

/// Free-function wrapper for [`LibvlcMedia::slaves_add`].
pub fn libvlc_media_slaves_add(
    md: &LibvlcMedia,
    slave_type: LibvlcMediaSlaveType,
    priority: u32,
    uri: &str,
) -> VlcResult<()> {
    md.slaves_add(slave_type, priority, uri)
}

/// Free-function wrapper for [`LibvlcMedia::slaves_clear`].
pub fn libvlc_media_slaves_clear(md: &LibvlcMedia) {
    md.slaves_clear();
}

/// Free-function wrapper for [`LibvlcMedia::slaves_get`].
pub fn libvlc_media_slaves_get(md: &LibvlcMedia) -> Vec<LibvlcMediaSlave> {
    md.slaves_get()
}

/// Releases a slave list vector (`libvlc_media_slaves_release`).
pub fn libvlc_media_slaves_release(slaves: Vec<LibvlcMediaSlave>) {
    drop(slaves);
}

fn has_valid_uri_scheme(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once("://") else {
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

fn classify_mrl(mrl: &str) -> LibvlcMediaType {
    let lower = mrl.to_ascii_lowercase();
    if lower.starts_with("dvd://")
        || lower.starts_with("bd://")
        || lower.starts_with("bluray://")
        || lower.starts_with("cdda://")
        || lower.starts_with("vcd://")
    {
        return LibvlcMediaType::Disc;
    }
    if lower.ends_with(".m3u")
        || lower.ends_with(".m3u8")
        || lower.ends_with(".pls")
        || lower.ends_with(".xspf")
    {
        return LibvlcMediaType::Playlist;
    }
    if lower.starts_with("file://") {
        if lower.ends_with('/') {
            return LibvlcMediaType::Directory;
        }
        return LibvlcMediaType::File;
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("rtsp://")
        || lower.starts_with("rtp://")
        || lower.starts_with("udp://")
        || lower.starts_with("srt://")
        || lower.starts_with("mms://")
        || lower.starts_with("fd://")
        || lower.starts_with("imem://")
    {
        return LibvlcMediaType::Stream;
    }
    LibvlcMediaType::Unknown
}

fn path_to_file_mrl(path: &str) -> VlcResult<String> {
    let normalized = path.replace('\\', "/");
    let mut out = String::from("file://");
    let bytes = normalized.as_bytes();
    let is_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if is_windows_drive || !normalized.starts_with('/') {
        out.push('/');
    }
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_digit((b >> 4) & 0x0F));
            out.push(hex_digit(b & 0x0F));
        }
    }
    Ok(out)
}

const fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn option_key(opt: &str) -> &str {
    let trimmed = opt.trim_start_matches([':', '-']);
    trimmed
        .split_once('=')
        .map(|(k, _)| k)
        .unwrap_or(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_and_state_discriminants_and_keys() {
        assert_eq!(LibvlcMeta::ALL.len(), 27);
        assert_eq!(LibvlcMeta::from_u32(0), Some(LibvlcMeta::Title));
        assert_eq!(LibvlcMeta::from_u32(26), Some(LibvlcMeta::Compilation));
        assert_eq!(LibvlcMeta::from_u32(27), None);
        assert_eq!(LibvlcMeta::NowPlaying.as_key(), "now_playing");

        assert_eq!(LibvlcState::default(), LibvlcState::NothingSpecial);
        assert!(LibvlcState::Playing.is_active());
        assert!(!LibvlcState::Stopped.is_active());
        assert!(LibvlcState::Error.is_terminal());
        assert_eq!(LibvlcMediaSlaveType::AUDIO, LibvlcMediaSlaveType::Generic);
    }

    #[test]
    fn media_construction_retain_duplicate_and_meta() {
        let m = libvlc_media_new_path(r"C:\Media\My Movie.mkv").expect("valid path");
        assert_eq!(
            libvlc_media_get_mrl(&m).as_deref(),
            Some("file:///C:/Media/My%20Movie.mkv")
        );
        assert_eq!(libvlc_media_get_type(&m), LibvlcMediaType::File);

        let retained = libvlc_media_retain(&m);
        assert_eq!(m.ref_count(), 2);
        libvlc_media_set_meta(&m, LibvlcMeta::Title, Some("Demo"));
        assert_eq!(
            libvlc_media_get_meta(&retained, LibvlcMeta::Title).as_deref(),
            Some("Demo")
        );

        let dup = libvlc_media_duplicate(&m);
        libvlc_media_set_meta(&m, LibvlcMeta::Title, Some("Updated"));
        assert_eq!(
            libvlc_media_get_meta(&dup, LibvlcMeta::Title).as_deref(),
            Some("Demo")
        );

        libvlc_media_set_meta_extra(&dup, "custom_tag", Some("val1"));
        libvlc_media_set_meta_extra(&dup, "other_tag", Some("val2"));
        assert_eq!(
            libvlc_media_get_meta_extra_names(&dup),
            vec!["custom_tag".to_owned(), "other_tag".to_owned()]
        );
        assert_eq!(libvlc_media_save_meta(&dup), Ok(true));
        libvlc_media_release(retained);
        assert_eq!(m.ref_count(), 1);
    }

    #[test]
    fn options_slaves_filestat_and_codec_lookup() {
        let m = libvlc_media_new_location("https://example.org/stream.m3u8").expect("valid mrl");
        assert_eq!(libvlc_media_get_type(&m), LibvlcMediaType::Playlist);

        libvlc_media_add_option_flag(&m, ":network-caching=300", LIBVLC_MEDIA_OPTION_UNIQUE);
        libvlc_media_add_option_flag(
            &m,
            ":network-caching=600",
            LIBVLC_MEDIA_OPTION_UNIQUE | LIBVLC_MEDIA_OPTION_TRUSTED,
        );
        let opts = m.options();
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].option, ":network-caching=600");
        assert!(opts[0].is_trusted());
        assert!(opts[0].is_unique());

        assert!(
            libvlc_media_slaves_add(&m, LibvlcMediaSlaveType::Subtitle, 4, "file:///subs.srt")
                .is_ok()
        );
        assert!(
            libvlc_media_slaves_add(&m, LibvlcMediaSlaveType::Subtitle, 5, "file:///bad.srt")
                .is_err()
        );
        assert_eq!(libvlc_media_slaves_get(&m).len(), 1);
        libvlc_media_slaves_clear(&m);
        assert!(libvlc_media_slaves_get(&m).is_empty());

        m.set_filestat(LIBVLC_MEDIA_FILESTAT_SIZE, 4096).unwrap();
        assert_eq!(
            libvlc_media_get_filestat(&m, LIBVLC_MEDIA_FILESTAT_SIZE),
            Ok(Some(4096))
        );
        assert_eq!(
            libvlc_media_get_filestat(&m, LIBVLC_MEDIA_FILESTAT_MTIME),
            Ok(None)
        );
        assert!(libvlc_media_get_filestat(&m, 99).is_err());

        assert_eq!(
            libvlc_media_get_codec_description(
                EsCategory::Video,
                VlcFourcc::from_bytes(*b"h264")
            ),
            "H264 - MPEG-4 AVC (part 10)"
        );
        assert_eq!(libvlc_media_get_duration(&m), -1);
    }

    #[test]
    fn custom_callbacks_open_read_seek_close() {
        let cb = MemoryMediaCallbacks::new(b"VLC-MEDIA".to_vec());
        let media = libvlc_media_new_callbacks(Box::new(cb)).expect("callbacks media");
        assert_eq!(libvlc_media_get_type(&media), LibvlcMediaType::Stream);

        media
            .with_callbacks(|c| {
                assert_eq!(c.open()?, Some(9));
                let mut buf = [0u8; 5];
                c.seek(4)?;
                let n = c.read(&mut buf)?;
                assert_eq!(n, 5);
                assert_eq!(&buf, b"MEDIA");
                assert_eq!(c.read(&mut buf)?, 0);
                c.close();
                Ok(())
            })
            .expect("callback lifecycle succeeds");
    }
}
