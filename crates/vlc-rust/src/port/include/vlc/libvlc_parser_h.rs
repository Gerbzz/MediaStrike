//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_parser.h`.
//!
//! Upstream file: `include/vlc/libvlc_parser.h`
//! Copyright (C) 2025 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// LibVLC microsecond timestamp / duration (`libvlc_time_t`).
pub type LibvlcTime = VlcTick;
pub type libvlc_time_t = LibvlcTime;

/// Picture format type (`libvlc_picture_type_t`).
///
/// Mirrors LibVLC's `libvlc_picture_type_t`, defaulting to `Argb` (0).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcPictureType {
    /// 32-bit ARGB pixel buffer (default, 0).
    #[default]
    Argb = 0,
    /// PNG encoded image.
    Png = 1,
    /// JPEG encoded image.
    Jpg = 2,
    /// WebP encoded image.
    WebP = 3,
}

impl LibvlcPictureType {
    /// Converts a raw C enum value into `LibvlcPictureType`.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Argb),
            1 => Some(Self::Png),
            2 => Some(Self::Jpg),
            3 => Some(Self::WebP),
            _ => None,
        }
    }

    /// Returns the raw discriminant matching C `libvlc_picture_type_t`.
    pub const fn to_raw(self) -> u32 {
        self as u32
    }
}

pub type libvlc_picture_type_t = LibvlcPictureType;

/// Picture container (`libvlc_picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcPicture {
    pub picture_type: LibvlcPictureType,
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub data: Vec<u8>,
    pub timestamp: LibvlcTime,
}

impl LibvlcPicture {
    /// Creates a new picture buffer for the given type and dimensions.
    pub fn new(picture_type: LibvlcPictureType, width: u32, height: u32) -> Self {
        let stride = match picture_type {
            LibvlcPictureType::Argb => (width as usize).saturating_mul(4),
            _ => width as usize,
        };
        let byte_len = match picture_type {
            LibvlcPictureType::Argb => stride.saturating_mul(height as usize),
            _ => 0,
        };
        Self {
            picture_type,
            width,
            height,
            stride,
            data: vec![0u8; byte_len],
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Retains a shared handle to this picture (Rust equivalent of `libvlc_picture_retain`).
    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }
}

pub type libvlc_picture_t = LibvlcPicture;

/// List of pictures attached to a media item (`libvlc_picture_list_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcPictureList {
    pub pictures: Vec<Arc<LibvlcPicture>>,
}

impl LibvlcPictureList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_pictures(pictures: Vec<Arc<LibvlcPicture>>) -> Self {
        Self { pictures }
    }

    pub fn count(&self) -> usize {
        self.pictures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    pub fn at(&self, index: usize) -> Option<&Arc<LibvlcPicture>> {
        self.pictures.get(index)
    }
}

pub type libvlc_picture_list_t = LibvlcPictureList;

/// Self-contained LibVLC instance configuration (`libvlc_instance_t`).
#[derive(Debug, Clone)]
pub struct LibvlcInstance {
    /// Inherited preparse timeout in microseconds (`preparse-timeout`).
    pub preparse_timeout: LibvlcTime,
    /// Optional user agent string.
    pub user_agent: String,
}

impl Default for LibvlcInstance {
    fn default() -> Self {
        Self {
            preparse_timeout: vlc_tick_from_sec(5),
            user_agent: "MediaStrike/VLC".to_string(),
        }
    }
}

impl LibvlcInstance {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_preparse_timeout(mut self, timeout: LibvlcTime) -> Self {
        self.preparse_timeout = timeout;
        self
    }
}

pub type libvlc_instance_t = LibvlcInstance;

/// Optional media processing hook used to model custom/testable decode or parse work.
type MediaWorkHook = Arc<dyn Fn(&LibvlcMedia) + Send + Sync>;

/// Media descriptor (`libvlc_media_t`).
pub struct LibvlcMedia {
    pub uri: String,
    pub video_width: u32,
    pub video_height: u32,
    pub duration: RwLock<LibvlcTime>,
    pub meta: RwLock<VlcMeta>,
    pub attachments: RwLock<LibvlcPictureList>,
    pub last_parsed_flags: RwLock<Option<LibvlcMediaParseFlags>>,
    work_hook: RwLock<Option<MediaWorkHook>>,
}

impl fmt::Debug for LibvlcMedia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcMedia")
            .field("uri", &self.uri)
            .field("video_width", &self.video_width)
            .field("video_height", &self.video_height)
            .finish_non_exhaustive()
    }
}

impl LibvlcMedia {
    /// Creates a new media descriptor for `uri`.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            video_width: 1920,
            video_height: 1080,
            duration: RwLock::new(VLC_TICK_INVALID),
            meta: RwLock::new(VlcMeta::new()),
            attachments: RwLock::new(LibvlcPictureList::new()),
            last_parsed_flags: RwLock::new(None),
            work_hook: RwLock::new(None),
        }
    }

    pub fn with_dimensions(mut self, width: u32, height: u32) -> Self {
        self.video_width = width;
        self.video_height = height;
        self
    }

    pub fn with_duration(self, duration: LibvlcTime) -> Self {
        if let Ok(mut d) = self.duration.write() {
            *d = duration;
        }
        self
    }

    pub fn with_meta(self, key: impl Into<String>, val: impl Into<String>) -> Self {
        if let Ok(mut m) = self.meta.write() {
            m.set(key, val);
        }
        self
    }

    pub fn with_attachments(self, attachments: LibvlcPictureList) -> Self {
        if let Ok(mut a) = self.attachments.write() {
            *a = attachments;
        }
        self
    }

    /// Sets an internal processing hook (invoked during parsing/thumbnailing).
    #[cfg(test)]
    pub(crate) fn set_work_hook(&self, hook: Option<MediaWorkHook>) {
        if let Ok(mut guard) = self.work_hook.write() {
            *guard = hook;
        }
    }

    fn run_work_hook(&self) {
        let hook = self.work_hook.read().ok().and_then(|g| g.clone());
        if let Some(h) = hook {
            h(self);
        }
    }
}

pub type libvlc_media_t = LibvlcMedia;

/// Individual parse flags (`libvlc_media_parse_flag_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcMediaParseFlag {
    /// Parse media (`0x01`).
    Parse = 0x01,
    /// Fetch meta and cover art using local resources (`0x02`).
    FetchLocal = 0x02,
    /// Fetch meta and cover art using network resources (`0x04`).
    FetchNetwork = 0x04,
    /// Interact with the user when preparsing this item (`0x08`).
    DoInteract = 0x08,
}

#[allow(non_upper_case_globals)]
pub const libvlc_media_parse: u32 = LibvlcMediaParseFlag::Parse as u32;
#[allow(non_upper_case_globals)]
pub const libvlc_media_fetch_local: u32 = LibvlcMediaParseFlag::FetchLocal as u32;
#[allow(non_upper_case_globals)]
pub const libvlc_media_fetch_network: u32 = LibvlcMediaParseFlag::FetchNetwork as u32;
#[allow(non_upper_case_globals)]
pub const libvlc_media_do_interact: u32 = LibvlcMediaParseFlag::DoInteract as u32;

/// Bitmask combination of `LibvlcMediaParseFlag` (`libvlc_media_parse_flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcMediaParseFlags(pub u32);

impl LibvlcMediaParseFlags {
    pub const EMPTY: Self = Self(0);
    pub const PARSE: Self = Self(libvlc_media_parse);
    pub const FETCH_LOCAL: Self = Self(libvlc_media_fetch_local);
    pub const FETCH_NETWORK: Self = Self(libvlc_media_fetch_network);
    pub const DO_INTERACT: Self = Self(libvlc_media_do_interact);
    pub const ALL: Self =
        Self(libvlc_media_parse | libvlc_media_fetch_local | libvlc_media_fetch_network | libvlc_media_do_interact);

    /// Creates flags from a raw bitmask.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// Returns the raw bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if no flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if only valid known flag bits are set.
    pub const fn is_valid(self) -> bool {
        (self.0 & !Self::ALL.0) == 0
    }

    /// Returns effective parse flags, defaulting to `PARSE` when `0` per `libvlc_parser.h`.
    pub const fn effective(self) -> Self {
        if self.0 == 0 {
            Self::PARSE
        } else {
            self
        }
    }
}

impl From<LibvlcMediaParseFlag> for LibvlcMediaParseFlags {
    fn from(flag: LibvlcMediaParseFlag) -> Self {
        Self(flag as u32)
    }
}

impl BitOr for LibvlcMediaParseFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for LibvlcMediaParseFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for LibvlcMediaParseFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for LibvlcMediaParseFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

pub type libvlc_media_parse_flag_t = LibvlcMediaParseFlags;

/// Outcome of a finished parse request, reported by `LibvlcParserCbs::on_parsed`
/// (`libvlc_parser_status_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcParserStatus {
    /// The parsing failed.
    Failed = 0,
    /// The parsing timed out.
    Timeout = 1,
    /// The parsing was cancelled.
    Cancelled = 2,
    /// The parsing completed successfully.
    Done = 3,
}

pub use LibvlcParserStatus::Cancelled as libvlc_parser_status_cancelled;
pub use LibvlcParserStatus::Done as libvlc_parser_status_done;
pub use LibvlcParserStatus::Failed as libvlc_parser_status_failed;
pub use LibvlcParserStatus::Timeout as libvlc_parser_status_timeout;
pub type libvlc_parser_status_t = LibvlcParserStatus;

/// Thumbnailer seek type (`libvlc_thumbnailer_seek_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcThumbnailerSeekType {
    /// Don't seek (default).
    #[default]
    None = 0,
    /// Seek by time.
    Time = 1,
    /// Seek by position.
    Pos = 2,
}

pub use LibvlcThumbnailerSeekType::None as libvlc_thumbnailer_seek_none;
pub use LibvlcThumbnailerSeekType::Pos as libvlc_thumbnailer_seek_pos;
pub use LibvlcThumbnailerSeekType::Time as libvlc_thumbnailer_seek_time;
pub type libvlc_thumbnailer_seek_type_t = LibvlcThumbnailerSeekType;

/// Thumbnailer seek speed (`libvlc_thumbnailer_seek_speed_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcThumbnailerSeekSpeed {
    /// Precise, but potentially slow (default).
    #[default]
    Precise = 0,
    /// Fast, but potentially imprecise.
    Fast = 1,
}

pub use LibvlcThumbnailerSeekSpeed::Fast as libvlc_media_thumbnail_seek_fast;
pub use LibvlcThumbnailerSeekSpeed::Precise as libvlc_media_thumbnail_seek_precise;
pub type libvlc_thumbnailer_seek_speed_t = LibvlcThumbnailerSeekSpeed;

/// Thumbnailer seek value (`libvlc_thumbnailer_seek_value_t`).
///
/// The active variant corresponds to `LibvlcThumbnailerSeekType`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum LibvlcThumbnailerSeekValue {
    /// Seek time, only used if type == `LibvlcThumbnailerSeekType::Time`.
    Time(LibvlcTime),
    /// Seek position in `[0.0, 1.0]`, only used if type == `LibvlcThumbnailerSeekType::Pos`.
    Pos(f64),
}

impl Default for LibvlcThumbnailerSeekValue {
    fn default() -> Self {
        Self::Time(0)
    }
}

pub type libvlc_thumbnailer_seek_value_t = LibvlcThumbnailerSeekValue;

/// Seek parameters nested inside `LibvlcThumbnailerRequest`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcThumbnailerSeek {
    /// By time or by position (`LibvlcThumbnailerSeekType::None` by default).
    pub seek_type: LibvlcThumbnailerSeekType,
    /// Seek value (`Time(0)` by default, ignored when `seek_type == None`).
    pub value: LibvlcThumbnailerSeekValue,
    /// Precise or fast mode (`LibvlcThumbnailerSeekSpeed::Precise` by default).
    pub speed: LibvlcThumbnailerSeekSpeed,
}

impl LibvlcThumbnailerSeek {
    /// Validates that the seek value matches `seek_type` and is within legal bounds.
    pub fn validate(&self) -> VlcResult<()> {
        match self.seek_type {
            LibvlcThumbnailerSeekType::None => Ok(()),
            LibvlcThumbnailerSeekType::Time => match self.value {
                LibvlcThumbnailerSeekValue::Time(t) if t >= 0 => Ok(()),
                LibvlcThumbnailerSeekValue::Time(t) => Err(VlcError::InvalidArg(format!(
                    "negative thumbnailer seek time: {t}"
                ))),
                LibvlcThumbnailerSeekValue::Pos(_) => Err(VlcError::InvalidArg(
                    "seek_type is Time but seek value is Pos".to_string(),
                )),
            },
            LibvlcThumbnailerSeekType::Pos => match self.value {
                LibvlcThumbnailerSeekValue::Pos(p) if p.is_finite() && (0.0..=1.0).contains(&p) => {
                    Ok(())
                }
                LibvlcThumbnailerSeekValue::Pos(p) => Err(VlcError::InvalidArg(format!(
                    "thumbnailer seek position out of [0.0, 1.0]: {p}"
                ))),
                LibvlcThumbnailerSeekValue::Time(_) => Err(VlcError::InvalidArg(
                    "seek_type is Pos but seek value is Time".to_string(),
                )),
            },
        }
    }
}

/// Callback table for `libvlc_parser_task_new_parse` (`struct libvlc_parser_cbs`).
#[derive(Clone)]
pub struct LibvlcParserCbs {
    /// Version of `LibvlcParserCbs` (currently `0`).
    pub version: u32,
    /// Mandatory callback notifying when a parse request finishes.
    pub on_parsed: Arc<dyn Fn(&LibvlcParserTask, LibvlcParserStatus) + Send + Sync>,
    /// Optional callback notifying when the parser adds attachments to the media.
    /// Called before `on_parsed` if there are valid attachments.
    pub on_attachments_added:
        Option<Arc<dyn Fn(&LibvlcParserTask, &LibvlcPictureList) + Send + Sync>>,
}

impl fmt::Debug for LibvlcParserCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcParserCbs")
            .field("version", &self.version)
            .field("has_on_attachments_added", &self.on_attachments_added.is_some())
            .finish_non_exhaustive()
    }
}

impl LibvlcParserCbs {
    pub fn new<F>(on_parsed: F) -> Self
    where
        F: Fn(&LibvlcParserTask, LibvlcParserStatus) + Send + Sync + 'static,
    {
        Self {
            version: 0,
            on_parsed: Arc::new(on_parsed),
            on_attachments_added: None,
        }
    }

    pub fn with_on_attachments_added<F>(mut self, cb: F) -> Self
    where
        F: Fn(&LibvlcParserTask, &LibvlcPictureList) + Send + Sync + 'static,
    {
        self.on_attachments_added = Some(Arc::new(cb));
        self
    }
}

pub type libvlc_parser_cbs = LibvlcParserCbs;

/// Parse request (`struct libvlc_parser_request_t`).
#[derive(Debug, Clone)]
pub struct LibvlcParserRequest {
    /// Version of `LibvlcParserRequest` (currently `0`).
    pub version: u32,
    /// Media to parse (mandatory).
    pub media: Arc<LibvlcMedia>,
    /// Parse flags (defaults to `LibvlcMediaParseFlags::PARSE` if `0`).
    pub parse_flags: LibvlcMediaParseFlags,
}

impl LibvlcParserRequest {
    pub fn new(media: Arc<LibvlcMedia>) -> Self {
        Self {
            version: 0,
            media,
            parse_flags: LibvlcMediaParseFlags::EMPTY,
        }
    }

    pub fn with_flags(mut self, flags: LibvlcMediaParseFlags) -> Self {
        self.parse_flags = flags;
        self
    }
}

pub type libvlc_parser_request_t = LibvlcParserRequest;

/// Callback table for `libvlc_parser_task_new_thumbnail` (`struct libvlc_thumbnailer_cbs`).
#[derive(Clone)]
pub struct LibvlcThumbnailerCbs {
    /// Version of `LibvlcThumbnailerCbs` (currently `0`).
    pub version: u32,
    /// Mandatory callback notifying when a thumbnailer request finishes.
    /// Receives `None` on error, timeout, or cancellation.
    pub on_ended: Arc<dyn Fn(&LibvlcParserTask, Option<LibvlcPicture>) + Send + Sync>,
}

impl fmt::Debug for LibvlcThumbnailerCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcThumbnailerCbs")
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl LibvlcThumbnailerCbs {
    pub fn new<F>(on_ended: F) -> Self
    where
        F: Fn(&LibvlcParserTask, Option<LibvlcPicture>) + Send + Sync + 'static,
    {
        Self {
            version: 0,
            on_ended: Arc::new(on_ended),
        }
    }
}

pub type libvlc_thumbnailer_cbs = LibvlcThumbnailerCbs;

/// Thumbnailer request (`struct libvlc_thumbnailer_request_t`).
#[derive(Debug, Clone)]
pub struct LibvlcThumbnailerRequest {
    /// Version of `LibvlcThumbnailerRequest` (currently `0`).
    pub version: u32,
    /// Media source of the thumbnail (mandatory).
    pub media: Arc<LibvlcMedia>,
    /// Thumbnail width (`0` by default).
    pub width: u32,
    /// Thumbnail height (`0` by default).
    pub height: u32,
    /// True to enable crop (`false` by default). Only meaningful when both `width` and `height` are non-zero.
    pub crop: bool,
    /// Picture type (`LibvlcPictureType::Argb` by default).
    pub picture_type: LibvlcPictureType,
    /// Seek parameters.
    pub seek: LibvlcThumbnailerSeek,
    /// True to enable hardware decoder (`false` by default).
    pub hw_dec: bool,
}

impl LibvlcThumbnailerRequest {
    pub fn new(media: Arc<LibvlcMedia>) -> Self {
        Self {
            version: 0,
            media,
            width: 0,
            height: 0,
            crop: false,
            picture_type: LibvlcPictureType::Argb,
            seek: LibvlcThumbnailerSeek::default(),
            hw_dec: false,
        }
    }

    /// Resolves final thumbnail `(width, height)` from media source dimensions
    /// according to `libvlc_thumbnailer_request_t` rules:
    /// - Both `width` & `height` non-zero -> `(width, height)`.
    /// - Only `width` non-zero -> preserve source aspect ratio.
    /// - Only `height` non-zero -> preserve source aspect ratio.
    /// - Both `0` -> `(src_width, src_height)`.
    pub fn resolve_dimensions(&self, src_width: u32, src_height: u32) -> Option<(u32, u32)> {
        if src_width == 0 || src_height == 0 {
            return None;
        }
        match (self.width, self.height) {
            (w, h) if w > 0 && h > 0 => Some((w, h)),
            (w, 0) if w > 0 => {
                let sw = src_width as u64;
                let sh = src_height as u64;
                let scaled = ((w as u64).saturating_mul(sh) + (sw / 2)) / sw;
                let clamped = scaled.clamp(1, u32::MAX as u64) as u32;
                Some((w, clamped))
            }
            (0, h) if h > 0 => {
                let sw = src_width as u64;
                let sh = src_height as u64;
                let scaled = ((h as u64).saturating_mul(sw) + (sh / 2)) / sh;
                let clamped = scaled.clamp(1, u32::MAX as u64) as u32;
                Some((clamped, h))
            }
            (0, 0) => Some((src_width, src_height)),
            _ => None,
        }
    }
}

pub type libvlc_thumbnailer_request_t = LibvlcThumbnailerRequest;

/// Parser configuration (`struct libvlc_parser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcParserCfg {
    /// Version of `LibvlcParserCfg` (currently `0`).
    pub version: u32,
    /// Maximum number of threads used by the parser (`0` for default = 1 thread).
    pub max_parser_threads: u32,
    /// Maximum number of threads used by the thumbnailer (`0` for default = 1 thread).
    pub max_thumbnailer_threads: u32,
    /// Timeout of the parser in microseconds (`0` for no limits, `-1` to inherit `preparse-timeout`).
    pub timeout: LibvlcTime,
}

impl LibvlcParserCfg {
    pub const fn new() -> Self {
        Self {
            version: 0,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: 0,
        }
    }

    /// Returns the effective parser worker thread count (at least 1).
    pub const fn effective_parser_threads(&self) -> usize {
        if self.max_parser_threads == 0 {
            1
        } else {
            self.max_parser_threads as usize
        }
    }

    /// Returns the effective thumbnailer worker thread count (at least 1).
    pub const fn effective_thumbnailer_threads(&self) -> usize {
        if self.max_thumbnailer_threads == 0 {
            1
        } else {
            self.max_thumbnailer_threads as usize
        }
    }

    /// Resolves effective timeout in microseconds:
    /// - `0` => `None` (no limit)
    /// - `< 0` (e.g. `-1`) => inherits `preparse_timeout` (if `> 0`)
    /// - `> 0` => `Some(Duration::from_micros(timeout as u64))`
    pub const fn effective_timeout(&self, preparse_timeout: LibvlcTime) -> Option<Duration> {
        let raw = if self.timeout < 0 {
            preparse_timeout
        } else {
            self.timeout
        };
        if raw <= 0 {
            None
        } else {
            Some(Duration::from_micros(raw as u64))
        }
    }
}

pub type libvlc_parser_cfg = LibvlcParserCfg;

/// Terminal outcome of a finished parse or thumbnail task.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TaskOutcome {
    Parsed(LibvlcParserStatus),
    Thumbnailed(bool),
}

/// Lifecycle state of a `LibvlcParserTask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TaskLifecycleState {
    /// Created, not yet submitted.
    Created,
    /// Queued and waiting for a worker thread.
    Pending,
    /// Currently executing on a worker thread.
    Running,
    /// Completed, failed, timed out, or cancelled.
    Terminated(TaskOutcome),
}

enum TaskKind {
    Parse {
        req: LibvlcParserRequest,
        cbs: LibvlcParserCbs,
    },
    Thumbnail {
        req: LibvlcThumbnailerRequest,
        cbs: LibvlcThumbnailerCbs,
    },
}

/// Opaque handle of a parsing or thumbnailing task (`struct libvlc_parser_task`).
pub struct LibvlcParserTask {
    task_id: u64,
    parser_id: u64,
    media: Arc<LibvlcMedia>,
    kind: TaskKind,
    cancel_requested: AtomicBool,
    state: Mutex<TaskStateInner>,
}

struct TaskStateInner {
    lifecycle: TaskLifecycleState,
    submitted_at: Option<Instant>,
}

impl fmt::Debug for LibvlcParserTask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lifecycle = self
            .state
            .lock()
            .map(|g| g.lifecycle)
            .unwrap_or(TaskLifecycleState::Created);
        f.debug_struct("LibvlcParserTask")
            .field("task_id", &self.task_id)
            .field("parser_id", &self.parser_id)
            .field("media_uri", &self.media.uri)
            .field("lifecycle", &lifecycle)
            .finish()
    }
}

impl LibvlcParserTask {
    /// Returns the media associated with this task.
    pub fn media(&self) -> &Arc<LibvlcMedia> {
        &self.media
    }

    /// Returns the current lifecycle state of this task.
    pub fn state(&self) -> TaskLifecycleState {
        self.state
            .lock()
            .map(|g| g.lifecycle)
            .unwrap_or(TaskLifecycleState::Created)
    }

    fn is_parse(&self) -> bool {
        matches!(self.kind, TaskKind::Parse { .. })
    }

    fn cancelled_outcome(&self) -> TaskOutcome {
        match &self.kind {
            TaskKind::Parse { .. } => TaskOutcome::Parsed(LibvlcParserStatus::Cancelled),
            TaskKind::Thumbnail { .. } => TaskOutcome::Thumbnailed(false),
        }
    }

    fn invoke_cancelled(&self) {
        match &self.kind {
            TaskKind::Parse { cbs, .. } => {
                (cbs.on_parsed)(self, LibvlcParserStatus::Cancelled);
            }
            TaskKind::Thumbnail { cbs, .. } => {
                (cbs.on_ended)(self, None);
            }
        }
    }
}

pub type libvlc_parser_task = LibvlcParserTask;

struct ParserQueues {
    destroyed: bool,
    parse_queue: VecDeque<Arc<LibvlcParserTask>>,
    thumb_queue: VecDeque<Arc<LibvlcParserTask>>,
    active_tasks: HashMap<u64, Arc<LibvlcParserTask>>,
    workers: Vec<JoinHandle<()>>,
}

struct ParserShared {
    id: u64,
    timeout: Option<Duration>,
    inner: Mutex<ParserQueues>,
    parse_cv: Condvar,
    thumb_cv: Condvar,
}

/// Abstract representation of a LibVLC media parser and thumbnailer (`libvlc_parser_t`).
pub struct LibvlcParser {
    shared: Arc<ParserShared>,
}

impl fmt::Debug for LibvlcParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let destroyed = self.shared.inner.lock().map(|g| g.destroyed).unwrap_or(true);
        f.debug_struct("LibvlcParser")
            .field("id", &self.shared.id)
            .field("timeout", &self.shared.timeout)
            .field("destroyed", &destroyed)
            .finish()
    }
}

static NEXT_PARSER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(1);

impl LibvlcParser {
    /// Creates a new parser (`libvlc_parser_new`).
    pub fn new(inst: &LibvlcInstance, cfg: &LibvlcParserCfg) -> VlcResult<Self> {
        if cfg.version != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_parser_cfg version: {}",
                cfg.version
            )));
        }

        let id = NEXT_PARSER_ID.fetch_add(1, Ordering::Relaxed);
        let timeout = cfg.effective_timeout(inst.preparse_timeout);
        let n_parse = cfg.effective_parser_threads();
        let n_thumb = cfg.effective_thumbnailer_threads();

        let shared = Arc::new(ParserShared {
            id,
            timeout,
            inner: Mutex::new(ParserQueues {
                destroyed: false,
                parse_queue: VecDeque::new(),
                thumb_queue: VecDeque::new(),
                active_tasks: HashMap::new(),
                workers: Vec::with_capacity(n_parse + n_thumb),
            }),
            parse_cv: Condvar::new(),
            thumb_cv: Condvar::new(),
        });

        let mut handles = Vec::with_capacity(n_parse + n_thumb);
        for idx in 0..n_parse {
            let s = Arc::clone(&shared);
            let builder = thread::Builder::new().name(format!("vlc-parser-{id}-{idx}"));
            let h = builder
                .spawn(move || worker_loop(s, true))
                .map_err(|e| VlcError::Generic(format!("failed to spawn parser worker: {e}")))?;
            handles.push(h);
        }
        for idx in 0..n_thumb {
            let s = Arc::clone(&shared);
            let builder = thread::Builder::new().name(format!("vlc-thumb-{id}-{idx}"));
            let h = builder
                .spawn(move || worker_loop(s, false))
                .map_err(|e| {
                    VlcError::Generic(format!("failed to spawn thumbnailer worker: {e}"))
                })?;
            handles.push(h);
        }

        {
            let mut inner = shared
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("parser mutex poisoned".to_string()))?;
            inner.workers = handles;
        }

        Ok(Self { shared })
    }

    /// Creates a media parsing task (`libvlc_parser_task_new_parse`).
    ///
    /// Nothing runs and no callback can fire until the returned handle is passed to `submit`.
    pub fn new_parse_task(
        &self,
        req: &LibvlcParserRequest,
        cbs: LibvlcParserCbs,
    ) -> VlcResult<Arc<LibvlcParserTask>> {
        if req.version != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_parser_request_t version: {}",
                req.version
            )));
        }
        if cbs.version != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_parser_cbs version: {}",
                cbs.version
            )));
        }
        if !req.parse_flags.is_valid() {
            return Err(VlcError::InvalidArg(format!(
                "invalid parse flags bitmask: 0x{:x}",
                req.parse_flags.bits()
            )));
        }

        let task_id = NEXT_TASK_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(LibvlcParserTask {
            task_id,
            parser_id: self.shared.id,
            media: Arc::clone(&req.media),
            kind: TaskKind::Parse {
                req: req.clone(),
                cbs,
            },
            cancel_requested: AtomicBool::new(false),
            state: Mutex::new(TaskStateInner {
                lifecycle: TaskLifecycleState::Created,
                submitted_at: None,
            }),
        }))
    }

    /// Creates a thumbnail generation task (`libvlc_parser_task_new_thumbnail`).
    ///
    /// Nothing runs and no callback can fire until the returned handle is passed to `submit`.
    pub fn new_thumbnail_task(
        &self,
        req: &LibvlcThumbnailerRequest,
        cbs: LibvlcThumbnailerCbs,
    ) -> VlcResult<Arc<LibvlcParserTask>> {
        if req.version != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_thumbnailer_request_t version: {}",
                req.version
            )));
        }
        if cbs.version != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_thumbnailer_cbs version: {}",
                cbs.version
            )));
        }
        req.seek.validate()?;

        let task_id = NEXT_TASK_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(LibvlcParserTask {
            task_id,
            parser_id: self.shared.id,
            media: Arc::clone(&req.media),
            kind: TaskKind::Thumbnail {
                req: req.clone(),
                cbs,
            },
            cancel_requested: AtomicBool::new(false),
            state: Mutex::new(TaskStateInner {
                lifecycle: TaskLifecycleState::Created,
                submitted_at: None,
            }),
        }))
    }

    /// Submits a task for execution (`libvlc_parser_submit`).
    ///
    /// On success, the task's completion callback is guaranteed to be called exactly once.
    /// On failure, no callback is invoked and the caller retains its task handle.
    pub fn submit(&self, task: &Arc<LibvlcParserTask>) -> VlcResult<()> {
        if task.parser_id != self.shared.id {
            return Err(VlcError::InvalidArg(
                "task does not belong to this parser".to_string(),
            ));
        }

        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("parser mutex poisoned".to_string()))?;

        if inner.destroyed {
            return Err(VlcError::InvalidArg("parser has been destroyed".to_string()));
        }

        {
            let mut st = task
                .state
                .lock()
                .map_err(|_| VlcError::Generic("task mutex poisoned".to_string()))?;
            if st.lifecycle != TaskLifecycleState::Created {
                return Err(VlcError::InvalidArg(
                    "task was already submitted".to_string(),
                ));
            }
            st.lifecycle = TaskLifecycleState::Pending;
            st.submitted_at = Some(Instant::now());
        }

        inner.active_tasks.insert(task.task_id, Arc::clone(task));
        if task.is_parse() {
            inner.parse_queue.push_back(Arc::clone(task));
            self.shared.parse_cv.notify_one();
        } else {
            inner.thumb_queue.push_back(Arc::clone(task));
            self.shared.thumb_cv.notify_one();
        }

        Ok(())
    }

    /// Cancels a specific task or all active tasks (`libvlc_parser_cancel_request`).
    ///
    /// Returns the number of requests cancelled.
    pub fn cancel_request(&self, task: Option<&Arc<LibvlcParserTask>>) -> usize {
        let mut to_notify: Vec<Arc<LibvlcParserTask>> = Vec::new();
        let mut count = 0usize;

        {
            let Ok(mut inner) = self.shared.inner.lock() else {
                return 0;
            };

            match task {
                Some(target) => {
                    if target.parser_id != self.shared.id {
                        return 0;
                    }
                    let Ok(mut st) = target.state.lock() else {
                        return 0;
                    };
                    match st.lifecycle {
                        TaskLifecycleState::Pending => {
                            st.lifecycle = TaskLifecycleState::Terminated(target.cancelled_outcome());
                            drop(st);
                            if target.is_parse() {
                                inner.parse_queue.retain(|t| t.task_id != target.task_id);
                            } else {
                                inner.thumb_queue.retain(|t| t.task_id != target.task_id);
                            }
                            inner.active_tasks.remove(&target.task_id);
                            to_notify.push(Arc::clone(target));
                            count = 1;
                        }
                        TaskLifecycleState::Running => {
                            if !target.cancel_requested.swap(true, Ordering::AcqRel) {
                                count = 1;
                            }
                        }
                        TaskLifecycleState::Created | TaskLifecycleState::Terminated(_) => {}
                    }
                }
                None => {
                    let drained_parse: Vec<Arc<LibvlcParserTask>> =
                        inner.parse_queue.drain(..).collect();
                    let drained_thumb: Vec<Arc<LibvlcParserTask>> =
                        inner.thumb_queue.drain(..).collect();

                    for t in drained_parse.into_iter().chain(drained_thumb) {
                        let cancelled = if let Ok(mut st) = t.state.lock() {
                            if st.lifecycle == TaskLifecycleState::Pending {
                                st.lifecycle = TaskLifecycleState::Terminated(t.cancelled_outcome());
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if cancelled {
                            inner.active_tasks.remove(&t.task_id);
                            to_notify.push(t);
                            count += 1;
                        }
                    }

                    for t in inner.active_tasks.values() {
                        if let Ok(st) = t.state.lock() {
                            if st.lifecycle == TaskLifecycleState::Running
                                && !t.cancel_requested.swap(true, Ordering::AcqRel)
                            {
                                count += 1;
                            }
                        }
                    }
                }
            }
        }

        // Invoke callbacks outside all locks so callbacks can safely call release/cancel/submit.
        for t in to_notify {
            t.invoke_cancelled();
        }

        count
    }

    /// Cancels all pending and running tasks and waits for all worker threads to join.
    pub fn shutdown(&self) {
        let mut to_notify: Vec<Arc<LibvlcParserTask>> = Vec::new();
        let workers: Vec<JoinHandle<()>>;

        {
            let Ok(mut inner) = self.shared.inner.lock() else {
                return;
            };
            inner.destroyed = true;

            let drained_parse: Vec<Arc<LibvlcParserTask>> =
                inner.parse_queue.drain(..).collect();
            let drained_thumb: Vec<Arc<LibvlcParserTask>> =
                inner.thumb_queue.drain(..).collect();

            for t in drained_parse.into_iter().chain(drained_thumb) {
                let cancelled = if let Ok(mut st) = t.state.lock() {
                    if st.lifecycle == TaskLifecycleState::Pending {
                        st.lifecycle = TaskLifecycleState::Terminated(t.cancelled_outcome());
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if cancelled {
                    inner.active_tasks.remove(&t.task_id);
                    to_notify.push(t);
                }
            }

            for t in inner.active_tasks.values() {
                t.cancel_requested.store(true, Ordering::Release);
            }

            workers = std::mem::take(&mut inner.workers);
            self.shared.parse_cv.notify_all();
            self.shared.thumb_cv.notify_all();
        }

        for t in to_notify {
            t.invoke_cancelled();
        }

        let current_tid = thread::current().id();
        for handle in workers {
            if handle.thread().id() != current_tid {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for LibvlcParser {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub type libvlc_parser_t = LibvlcParser;

fn worker_loop(shared: Arc<ParserShared>, is_parser_pool: bool) {
    loop {
        // Pop the next task and atomically transition Pending -> Running (or cancel)
        // under the same queue lock so concurrent cancel_request(None) cannot miss it.
        let next_action = {
            let Ok(mut inner) = shared.inner.lock() else {
                return;
            };

            loop {
                let next = if is_parser_pool {
                    inner.parse_queue.pop_front()
                } else {
                    inner.thumb_queue.pop_front()
                };

                if let Some(task) = next {
                    let Ok(mut st) = task.state.lock() else {
                        inner.active_tasks.remove(&task.task_id);
                        continue;
                    };

                    if st.lifecycle != TaskLifecycleState::Pending {
                        continue;
                    }

                    if inner.destroyed || task.cancel_requested.load(Ordering::Acquire) {
                        st.lifecycle = TaskLifecycleState::Terminated(task.cancelled_outcome());
                        drop(st);
                        inner.active_tasks.remove(&task.task_id);
                        break Some((task, false, None));
                    } else {
                        st.lifecycle = TaskLifecycleState::Running;
                        let submitted_at = st.submitted_at;
                        drop(st);
                        break Some((task, true, submitted_at));
                    }
                }
                if inner.destroyed {
                    break None;
                }
                inner = if is_parser_pool {
                    shared.parse_cv.wait(inner)
                } else {
                    shared.thumb_cv.wait(inner)
                }
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
        };

        let Some((task, should_run, started_at)) = next_action else {
            return;
        };

        if !should_run {
            task.invoke_cancelled();
            continue;
        }

        let timed_out_before = is_timed_out(started_at, shared.timeout);
        if timed_out_before {
            commit_and_notify_timeout(&shared, &task);
            continue;
        }

        match &task.kind {
            TaskKind::Parse { req, cbs } => {
                let (status, attachments) = execute_parse(&task, req);
                let finalized = finalize_parse(&shared, &task, started_at, status);
                if finalized == LibvlcParserStatus::Done {
                    if let Some(att) = attachments {
                        if !att.is_empty() {
                            if let Some(on_att) = &cbs.on_attachments_added {
                                on_att(&task, &att);
                            }
                        }
                    }
                }
                // If cancelled during on_attachments_added, report Cancelled per lifecycle contract.
                let final_status = if finalized == LibvlcParserStatus::Done
                    && task.cancel_requested.load(Ordering::Acquire)
                {
                    LibvlcParserStatus::Cancelled
                } else {
                    finalized
                };
                if let Ok(mut st) = task.state.lock() {
                    st.lifecycle =
                        TaskLifecycleState::Terminated(TaskOutcome::Parsed(final_status));
                }
                (cbs.on_parsed)(&task, final_status);
            }
            TaskKind::Thumbnail { req, cbs } => {
                let pic = execute_thumbnail(&task, req);
                let final_pic = finalize_thumbnail(&shared, &task, started_at, pic);
                (cbs.on_ended)(&task, final_pic);
            }
        }
    }
}

fn is_timed_out(submitted_at: Option<Instant>, timeout: Option<Duration>) -> bool {
    match (submitted_at, timeout) {
        (Some(start), Some(limit)) => start.elapsed() >= limit,
        _ => false,
    }
}

fn commit_and_notify_timeout(shared: &Arc<ParserShared>, task: &Arc<LibvlcParserTask>) {
    let outcome = match &task.kind {
        TaskKind::Parse { .. } => TaskOutcome::Parsed(LibvlcParserStatus::Timeout),
        TaskKind::Thumbnail { .. } => TaskOutcome::Thumbnailed(false),
    };
    if let Ok(mut inner) = shared.inner.lock() {
        if let Ok(mut st) = task.state.lock() {
            st.lifecycle = TaskLifecycleState::Terminated(outcome);
        }
        inner.active_tasks.remove(&task.task_id);
    }
    match &task.kind {
        TaskKind::Parse { cbs, .. } => (cbs.on_parsed)(task, LibvlcParserStatus::Timeout),
        TaskKind::Thumbnail { cbs, .. } => (cbs.on_ended)(task, None),
    }
}

fn execute_parse(
    task: &LibvlcParserTask,
    req: &LibvlcParserRequest,
) -> (LibvlcParserStatus, Option<LibvlcPictureList>) {
    req.media.run_work_hook();

    if task.cancel_requested.load(Ordering::Acquire) {
        return (LibvlcParserStatus::Cancelled, None);
    }

    if req.media.uri.trim().is_empty() {
        return (LibvlcParserStatus::Failed, None);
    }

    let flags = req.parse_flags.effective();
    if let Ok(mut last) = req.media.last_parsed_flags.write() {
        *last = Some(flags);
    }

    if flags.contains(LibvlcMediaParseFlags::PARSE) {
        if let Ok(mut meta) = req.media.meta.write() {
            if meta.get("title").is_none() {
                let fallback_title = req
                    .media
                    .uri
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&req.media.uri)
                    .to_string();
                meta.set("title", fallback_title);
            }
        }
    }

    let attachments = if flags.contains(LibvlcMediaParseFlags::FETCH_LOCAL)
        || flags.contains(LibvlcMediaParseFlags::FETCH_NETWORK)
    {
        req.media
            .attachments
            .read()
            .ok()
            .filter(|l| !l.is_empty())
            .map(|l| l.clone())
    } else {
        None
    };

    (LibvlcParserStatus::Done, attachments)
}

fn finalize_parse(
    shared: &Arc<ParserShared>,
    task: &Arc<LibvlcParserTask>,
    submitted_at: Option<Instant>,
    computed: LibvlcParserStatus,
) -> LibvlcParserStatus {
    let Ok(mut inner) = shared.inner.lock() else {
        return LibvlcParserStatus::Failed;
    };

    let final_status = if inner.destroyed || task.cancel_requested.load(Ordering::Acquire) {
        LibvlcParserStatus::Cancelled
    } else if is_timed_out(submitted_at, shared.timeout) {
        LibvlcParserStatus::Timeout
    } else {
        computed
    };

    if let Ok(mut st) = task.state.lock() {
        st.lifecycle = TaskLifecycleState::Terminated(TaskOutcome::Parsed(final_status));
    }
    inner.active_tasks.remove(&task.task_id);
    final_status
}

fn execute_thumbnail(
    task: &LibvlcParserTask,
    req: &LibvlcThumbnailerRequest,
) -> Option<LibvlcPicture> {
    req.media.run_work_hook();

    if task.cancel_requested.load(Ordering::Acquire) {
        return None;
    }
    if req.media.uri.trim().is_empty() {
        return None;
    }
    if req.seek.validate().is_err() {
        return None;
    }

    let (out_w, out_h) = req.resolve_dimensions(req.media.video_width, req.media.video_height)?;
    let mut pic = LibvlcPicture::new(req.picture_type, out_w, out_h);
    pic.timestamp = match req.seek.seek_type {
        LibvlcThumbnailerSeekType::None => 0,
        LibvlcThumbnailerSeekType::Time => match req.seek.value {
            LibvlcThumbnailerSeekValue::Time(t) => t,
            LibvlcThumbnailerSeekValue::Pos(_) => 0,
        },
        LibvlcThumbnailerSeekType::Pos => match req.seek.value {
            LibvlcThumbnailerSeekValue::Pos(p) => {
                let dur = req
                    .media
                    .duration
                    .read()
                    .map(|d| *d)
                    .unwrap_or(VLC_TICK_INVALID);
                if dur > 0 {
                    ((dur as f64) * p).round() as LibvlcTime
                } else {
                    0
                }
            }
            LibvlcThumbnailerSeekValue::Time(_) => 0,
        },
    };
    Some(pic)
}

fn finalize_thumbnail(
    shared: &Arc<ParserShared>,
    task: &Arc<LibvlcParserTask>,
    submitted_at: Option<Instant>,
    computed: Option<LibvlcPicture>,
) -> Option<LibvlcPicture> {
    let Ok(mut inner) = shared.inner.lock() else {
        return None;
    };

    let final_pic = if inner.destroyed
        || task.cancel_requested.load(Ordering::Acquire)
        || is_timed_out(submitted_at, shared.timeout)
    {
        None
    } else {
        computed
    };

    if let Ok(mut st) = task.state.lock() {
        st.lifecycle = TaskLifecycleState::Terminated(TaskOutcome::Thumbnailed(final_pic.is_some()));
    }
    inner.active_tasks.remove(&task.task_id);
    final_pic
}

/// Create a parser (`libvlc_parser_new`).
pub fn libvlc_parser_new(inst: &LibvlcInstance, cfg: &LibvlcParserCfg) -> VlcResult<LibvlcParser> {
    LibvlcParser::new(inst, cfg)
}

/// Destroy a parser and free resources (`libvlc_parser_destroy`).
///
/// All pending and running tasks are cancelled and reported as cancelled via callback.
/// Waits for all worker threads to join.
pub fn libvlc_parser_destroy(parser: LibvlcParser) {
    parser.shutdown();
    drop(parser);
}

/// Create a media parsing task (`libvlc_parser_task_new_parse`).
pub fn libvlc_parser_task_new_parse(
    parser: &LibvlcParser,
    req: &LibvlcParserRequest,
    cbs: LibvlcParserCbs,
) -> VlcResult<Arc<LibvlcParserTask>> {
    parser.new_parse_task(req, cbs)
}

/// Create a thumbnail generation task (`libvlc_parser_task_new_thumbnail`).
pub fn libvlc_parser_task_new_thumbnail(
    parser: &LibvlcParser,
    req: &LibvlcThumbnailerRequest,
    cbs: LibvlcThumbnailerCbs,
) -> VlcResult<Arc<LibvlcParserTask>> {
    parser.new_thumbnail_task(req, cbs)
}

/// Start a task created by `libvlc_parser_task_new_parse` or `libvlc_parser_task_new_thumbnail`.
pub fn libvlc_parser_submit(parser: &LibvlcParser, task: &Arc<LibvlcParserTask>) -> VlcResult<()> {
    parser.submit(task)
}

/// Cancel a parser request, or all requests if `task` is `None` (`libvlc_parser_cancel_request`).
pub fn libvlc_parser_cancel_request(
    parser: &LibvlcParser,
    task: Option<&Arc<LibvlcParserTask>>,
) -> usize {
    parser.cancel_request(task)
}

/// Fetch the media associated with the task handle (`libvlc_parser_task_get_media`).
pub fn libvlc_parser_task_get_media(task: &LibvlcParserTask) -> &LibvlcMedia {
    &task.media
}

/// Release a parser task handle (`libvlc_parser_task_release`).
///
/// Safe to call from within `on_parsed` / `on_ended` callbacks; does not cancel an active task.
pub fn libvlc_parser_task_release(task: Arc<LibvlcParserTask>) {
    drop(task);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn flags_cfg_and_thumbnail_dimension_resolution() {
        assert_eq!(libvlc_media_parse, 0x01);
        assert_eq!(libvlc_media_fetch_local, 0x02);
        assert_eq!(libvlc_media_fetch_network, 0x04);
        assert_eq!(libvlc_media_do_interact, 0x08);

        assert_eq!(
            LibvlcMediaParseFlags::EMPTY.effective(),
            LibvlcMediaParseFlags::PARSE
        );
        let combined = LibvlcMediaParseFlags::PARSE | LibvlcMediaParseFlags::FETCH_LOCAL;
        assert!(combined.contains(LibvlcMediaParseFlags::PARSE));
        assert!(combined.contains(LibvlcMediaParseFlags::FETCH_LOCAL));
        assert!(!combined.contains(LibvlcMediaParseFlags::FETCH_NETWORK));

        let cfg = LibvlcParserCfg {
            version: 0,
            max_parser_threads: 0,
            max_thumbnailer_threads: 3,
            timeout: -1,
        };
        assert_eq!(cfg.effective_parser_threads(), 1);
        assert_eq!(cfg.effective_thumbnailer_threads(), 3);
        assert_eq!(
            cfg.effective_timeout(vlc_tick_from_ms(250)),
            Some(Duration::from_millis(250))
        );

        let media = Arc::new(LibvlcMedia::new("file:///movie.mkv").with_dimensions(1920, 1080));
        let mut req = LibvlcThumbnailerRequest::new(media);
        assert_eq!(req.picture_type, LibvlcPictureType::Argb);
        assert_eq!(req.resolve_dimensions(1920, 1080), Some((1920, 1080)));
        req.width = 640;
        assert_eq!(req.resolve_dimensions(1920, 1080), Some((640, 360)));
        req.width = 0;
        req.height = 270;
        assert_eq!(req.resolve_dimensions(1920, 1080), Some((480, 270)));
        req.width = 300;
        req.height = 300;
        assert_eq!(req.resolve_dimensions(1920, 1080), Some((300, 300)));
        assert_eq!(req.resolve_dimensions(0, 1080), None);
    }

    #[test]
    fn parse_task_emits_attachments_before_done_and_rejects_resubmit() {
        let inst = LibvlcInstance::new();
        let cfg = LibvlcParserCfg::new();
        let parser = libvlc_parser_new(&inst, &cfg).expect("create parser");

        let cover = Arc::new(LibvlcPicture::new(LibvlcPictureType::Jpg, 128, 128));
        let media = Arc::new(
            LibvlcMedia::new("file:///album/track01.flac")
                .with_attachments(LibvlcPictureList::from_pictures(vec![cover])),
        );
        let req = LibvlcParserRequest::new(Arc::clone(&media))
            .with_flags(LibvlcMediaParseFlags::PARSE | LibvlcMediaParseFlags::FETCH_LOCAL);

        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let (tx, rx) = mpsc::channel();

        let events_att = Arc::clone(&events);
        let events_done = Arc::clone(&events);
        let cbs = LibvlcParserCbs::new(move |task, status| {
            assert_eq!(libvlc_parser_task_get_media(task).uri, "file:///album/track01.flac");
            events_done
                .lock()
                .unwrap()
                .push(format!("parsed:{status:?}"));
            let _ = tx.send(status);
        })
        .with_on_attachments_added(move |_task, list| {
            events_att
                .lock()
                .unwrap()
                .push(format!("attachments:{}", list.count()));
        });

        let task = libvlc_parser_task_new_parse(&parser, &req, cbs).expect("create parse task");
        assert_eq!(task.state(), TaskLifecycleState::Created);
        libvlc_parser_submit(&parser, &task).expect("submit parse task");

        let status = rx.recv_timeout(Duration::from_secs(2)).expect("on_parsed fired");
        assert_eq!(status, LibvlcParserStatus::Done);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["attachments:1".to_string(), "parsed:Done".to_string()]
        );

        // Re-submitting a task that already succeeded must fail without invoking callbacks.
        assert!(libvlc_parser_submit(&parser, &task).is_err());
        // Cancelling an already-terminated task must be a no-op returning 0.
        assert_eq!(libvlc_parser_cancel_request(&parser, Some(&task)), 0);

        libvlc_parser_task_release(task);
        libvlc_parser_destroy(parser);
    }

    #[test]
    fn thumbnail_task_scales_and_computes_seek_timestamp() {
        let inst = LibvlcInstance::new();
        let cfg = LibvlcParserCfg::new();
        let parser = libvlc_parser_new(&inst, &cfg).expect("create parser");

        let media = Arc::new(
            LibvlcMedia::new("file:///clips/demo.mp4")
                .with_dimensions(1280, 720)
                .with_duration(vlc_tick_from_sec(10)),
        );
        let mut req = LibvlcThumbnailerRequest::new(media);
        req.width = 320;
        req.seek = LibvlcThumbnailerSeek {
            seek_type: LibvlcThumbnailerSeekType::Pos,
            value: LibvlcThumbnailerSeekValue::Pos(0.5),
            speed: LibvlcThumbnailerSeekSpeed::Fast,
        };

        let (tx, rx) = mpsc::channel();
        let cbs = LibvlcThumbnailerCbs::new(move |_task, pic| {
            let _ = tx.send(pic);
        });

        let task =
            libvlc_parser_task_new_thumbnail(&parser, &req, cbs).expect("create thumbnail task");
        libvlc_parser_submit(&parser, &task).expect("submit thumbnail task");

        let pic = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("on_ended fired")
            .expect("expected generated thumbnail");
        assert_eq!(pic.picture_type, LibvlcPictureType::Argb);
        assert_eq!(pic.width, 320);
        assert_eq!(pic.height, 180);
        assert_eq!(pic.stride, 320 * 4);
        assert_eq!(pic.data.len(), 320 * 180 * 4);
        assert_eq!(pic.timestamp, vlc_tick_from_sec(5));

        libvlc_parser_task_release(task);
        libvlc_parser_destroy(parser);
    }

    #[test]
    fn cancel_pending_and_destroy_cancel_all_queued_tasks() {
        let inst = LibvlcInstance::new();
        let cfg = LibvlcParserCfg {
            version: 0,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: 0,
        };
        let parser = libvlc_parser_new(&inst, &cfg).expect("create parser");

        // Use a deterministic gate in task 1 so task 2 & task 3 stay Pending until released.
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let (started_tx, started_rx) = mpsc::channel();

        let blocking_media = Arc::new(LibvlcMedia::new("file:///blocking.mp4"));
        let gate_hook = Arc::clone(&gate);
        blocking_media.set_work_hook(Some(Arc::new(move |_| {
            let _ = started_tx.send(());
            let (lock, cv) = &*gate_hook;
            let mut released = lock.lock().unwrap();
            while !*released {
                released = cv.wait(released).unwrap();
            }
        })));

        let (tx1, rx1) = mpsc::channel();
        let t1 = libvlc_parser_task_new_parse(
            &parser,
            &LibvlcParserRequest::new(blocking_media),
            LibvlcParserCbs::new(move |_, s| {
                let _ = tx1.send(s);
            }),
        )
        .unwrap();

        let (tx2, rx2) = mpsc::channel();
        let t2 = libvlc_parser_task_new_parse(
            &parser,
            &LibvlcParserRequest::new(Arc::new(LibvlcMedia::new("file:///queued_cancel.mp4"))),
            LibvlcParserCbs::new(move |_, s| {
                let _ = tx2.send(s);
            }),
        )
        .unwrap();

        let (tx3, rx3) = mpsc::channel();
        let t3 = libvlc_parser_task_new_parse(
            &parser,
            &LibvlcParserRequest::new(Arc::new(LibvlcMedia::new("file:///queued_destroy.mp4"))),
            LibvlcParserCbs::new(move |_, s| {
                let _ = tx3.send(s);
            }),
        )
        .unwrap();

        libvlc_parser_submit(&parser, &t1).unwrap();
        started_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("worker picked up t1");

        libvlc_parser_submit(&parser, &t2).unwrap();
        libvlc_parser_submit(&parser, &t3).unwrap();

        // Cancel t2 specifically while it is Pending.
        assert_eq!(libvlc_parser_cancel_request(&parser, Some(&t2)), 1);
        assert_eq!(
            rx2.recv_timeout(Duration::from_secs(1)).unwrap(),
            LibvlcParserStatus::Cancelled
        );

        // Cancel all remaining tasks (t1 Running + t3 Pending).
        let remaining_cancelled = libvlc_parser_cancel_request(&parser, None);
        assert_eq!(remaining_cancelled, 2);
        assert_eq!(
            rx3.recv_timeout(Duration::from_secs(1)).unwrap(),
            LibvlcParserStatus::Cancelled
        );

        // Release gate so t1 exits and reports Cancelled.
        {
            let (lock, cv) = &*gate;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        }
        assert_eq!(
            rx1.recv_timeout(Duration::from_secs(2)).unwrap(),
            LibvlcParserStatus::Cancelled
        );

        libvlc_parser_destroy(parser);

        libvlc_parser_task_release(t1);
        libvlc_parser_task_release(t2);
        libvlc_parser_task_release(t3);
    }

    #[test]
    fn parser_timeout_reports_timeout_status() {
        let inst = LibvlcInstance::new();
        let cfg = LibvlcParserCfg {
            version: 0,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: vlc_tick_from_ms(10),
        };
        let parser = libvlc_parser_new(&inst, &cfg).expect("create parser");

        let media = Arc::new(LibvlcMedia::new("file:///slow_stream.ts"));
        media.set_work_hook(Some(Arc::new(|_| {
            thread::sleep(Duration::from_millis(40));
        })));

        let (tx, rx) = mpsc::channel();
        let task = libvlc_parser_task_new_parse(
            &parser,
            &LibvlcParserRequest::new(media),
            LibvlcParserCbs::new(move |_, status| {
                let _ = tx.send(status);
            }),
        )
        .unwrap();

        libvlc_parser_submit(&parser, &task).unwrap();
        let status = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(status, LibvlcParserStatus::Timeout);

        libvlc_parser_task_release(task);
        libvlc_parser_destroy(parser);
    }
}
