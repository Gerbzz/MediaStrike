//! Pure-Rust port of `videolan/vlc` `include/vlc_preparser.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_preparser.h` (~516 LOC)
//! - Copyright (C) 1999-2023 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar, Clément Stenac
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a safe, self-contained Rust port of the VLC asynchronous
//! media preparser and thumbnailer API (`vlc_preparser_t`, `vlc_preparser_req`,
//! callbacks, thumbnailer options/outputs, and request lifecycle management).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Preparser Type & Option Flags (VLC_PREPARSER_TYPE_* / VLC_PREPARSER_OPTION_*)
// ---------------------------------------------------------------------------

/// Parse the media item to extract stream info, duration, and basic metadata.
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Fetch metadata/artwork from local sources.
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Fetch metadata/artwork from network sources.
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Generate an in-memory thumbnail picture.
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Generate and export thumbnail image(s) directly to files.
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Fetch metadata from both local and network sources.
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Allow user interaction during preparsing (e.g. credential dialogs).
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Parse and report subitems (e.g. playlists, archives, directories).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// Bitmask covering all valid `VLC_PREPARSER_TYPE_*` flags.
pub const VLC_PREPARSER_TYPE_MASK: u32 = VLC_PREPARSER_TYPE_PARSE
    | VLC_PREPARSER_TYPE_FETCHMETA_ALL
    | VLC_PREPARSER_TYPE_THUMBNAIL
    | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES;

/// Bitmask covering all valid `VLC_PREPARSER_OPTION_*` flags.
pub const VLC_PREPARSER_OPTION_MASK: u32 =
    VLC_PREPARSER_OPTION_INTERACT | VLC_PREPARSER_OPTION_SUBITEMS;

/// Parse-domain types accepted by `vlc_preparser_req_NewParse`.
const PARSE_DOMAIN_TYPES: u32 = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL;

/// Thumbnail-domain types handled by thumbnailer executors.
const THUMBNAIL_DOMAIN_TYPES: u32 =
    VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES;

/// Strongly-typed helper wrapper over `VLC_PREPARSER_TYPE_*` and
/// `VLC_PREPARSER_OPTION_*` bitflags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PreparserTypeOptions(pub u32);

impl PreparserTypeOptions {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const fn types_only(self) -> u32 {
        self.0 & VLC_PREPARSER_TYPE_MASK
    }

    pub const fn options_only(self) -> u32 {
        self.0 & VLC_PREPARSER_OPTION_MASK
    }

    pub const fn has_unknown_bits(self) -> bool {
        (self.0 & !(VLC_PREPARSER_TYPE_MASK | VLC_PREPARSER_OPTION_MASK)) != 0
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn with(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }
}

// ---------------------------------------------------------------------------
// Self-Contained Domain Types Referenced by `vlc_preparser.h`
// ---------------------------------------------------------------------------

/// Media attachment extracted during preparsing (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Decoded video/thumbnail picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub fourcc: VlcFourcc,
    pub data: Vec<u8>,
    pub date: VlcTick,
}

impl Picture {
    pub fn new(width: u32, height: u32, fourcc: VlcFourcc, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            fourcc,
            data,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Tree node representing subitems discovered during preparsing (`input_item_node_t`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: Arc<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: Arc<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

#[derive(Debug, Clone)]
struct InputItemData {
    uri: String,
    name: String,
    duration: VlcTick,
    preparsed: bool,
    meta: VlcMeta,
    attachments: Vec<InputAttachment>,
    subitems: Option<InputItemNode>,
}

/// Thread-safe input media item (`input_item_t`).
#[derive(Debug)]
pub struct InputItem {
    inner: RwLock<InputItemData>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            inner: RwLock::new(InputItemData {
                uri: uri.into(),
                name: name.into(),
                duration: VLC_TICK_INVALID,
                preparsed: false,
                meta: VlcMeta::new(),
                attachments: Vec::new(),
                subitems: None,
            }),
        }
    }

    pub fn uri(&self) -> String {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .uri
            .clone()
    }

    pub fn name(&self) -> String {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .name
            .clone()
    }

    pub fn duration(&self) -> VlcTick {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .duration
    }

    pub fn set_duration(&self, duration: VlcTick) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .duration = duration;
    }

    pub fn is_preparsed(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .preparsed
    }

    pub fn set_preparsed(&self, preparsed: bool) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .preparsed = preparsed;
    }

    pub fn set_meta(&self, key: impl Into<String>, val: impl Into<String>) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .meta
            .set(key, val);
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .meta
            .get(key)
            .map(str::to_owned)
    }

    pub fn meta_snapshot(&self) -> VlcMeta {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .meta
            .clone()
    }

    pub fn add_attachment(&self, attachment: InputAttachment) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .attachments
            .push(attachment);
    }

    pub fn attachments(&self) -> Vec<InputAttachment> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .attachments
            .clone()
    }

    pub fn set_subitems(&self, subtree: InputItemNode) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .subitems = Some(subtree);
    }

    pub fn subitems(&self) -> Option<InputItemNode> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .subitems
            .clone()
    }
}

// ---------------------------------------------------------------------------
// Completion Status & Request State
// ---------------------------------------------------------------------------

/// Terminal status delivered to `on_ended` callbacks.
///
/// Maps VLC's C status convention:
/// - `VLC_SUCCESS` (`0`) -> [`PreparserStatus::Success`]
/// - `VLC_ETIMEOUT` -> [`PreparserStatus::Timeout`]
/// - `-EINTR` -> [`PreparserStatus::Cancelled`]
/// - other errors -> [`PreparserStatus::Error`]
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PreparserStatus {
    Success,
    Timeout,
    Cancelled,
    Error(VlcError),
}

impl PreparserStatus {
    pub const fn is_success(&self) -> bool {
        matches!(self, Self::Success)
    }

    pub const fn is_timeout(&self) -> bool {
        matches!(self, Self::Timeout)
    }

    pub const fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    pub fn to_vlc_result(&self) -> VlcResult<()> {
        match self {
            Self::Success => Ok(()),
            Self::Timeout => Err(VlcError::Timeout),
            Self::Cancelled => Err(VlcError::Generic("cancelled (-EINTR)".into())),
            Self::Error(err) => Err(err.clone()),
        }
    }
}

/// Lifecycle state of a [`VlcPreparserReq`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PreparserReqState {
    /// Created via `new_*()`, not yet submitted (or previous submission failed).
    Idle,
    /// Queued in the preparser and waiting for a worker thread.
    Queued,
    /// Currently executing on a worker thread.
    Running,
    /// Finished successfully.
    Completed,
    /// Cancelled via `cancel()` or preparser deletion.
    Cancelled,
    /// Exceeded configured `timeout`.
    TimedOut,
    /// Terminated with an error.
    Failed,
}

impl PreparserReqState {
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Cancelled | Self::TimedOut | Self::Failed
        )
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

// ---------------------------------------------------------------------------
// Thumbnailer Arguments, Formats, and Outputs
// ---------------------------------------------------------------------------

/// Thumbnailer seek target (`vlc_thumbnailer_arg::seek::type` + union).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum ThumbnailerSeekTarget {
    /// Don't seek (default).
    #[default]
    None,
    /// Seek by media timestamp (`VlcTick`).
    Time(VlcTick),
    /// Seek by normalized stream position in `[0.0, 1.0]`.
    Pos(f64),
}

/// Thumbnailer seek precision (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailerSeekSpeed {
    /// Precise, but potentially slow.
    #[default]
    Precise,
    /// Fast, but potentially imprecise.
    Fast,
}

/// Thumbnailer seek configuration (`struct seek` inside `vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ThumbnailerSeek {
    pub target: ThumbnailerSeekTarget,
    pub speed: ThumbnailerSeekSpeed,
}

/// Thumbnailer argument (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: ThumbnailerSeek,
    /// True to enable hardware decoder (`false` by default).
    pub hw_dec: bool,
}

impl VlcThumbnailerArg {
    pub fn validate(&self) -> VlcResult<()> {
        match self.seek.target {
            ThumbnailerSeekTarget::None => Ok(()),
            ThumbnailerSeekTarget::Time(t) => {
                if t < 0 {
                    Err(VlcError::InvalidArg(format!(
                        "thumbnailer seek time must be non-negative, got {t}"
                    )))
                } else {
                    Ok(())
                }
            }
            ThumbnailerSeekTarget::Pos(p) => {
                if !p.is_finite() || !(0.0..=1.0).contains(&p) {
                    Err(VlcError::InvalidArg(format!(
                        "thumbnailer seek position must be in [0.0, 1.0], got {p}"
                    )))
                } else {
                    Ok(())
                }
            }
        }
    }
}

/// Thumbnailer output format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

impl VlcThumbnailerFormat {
    /// File extension associated with this format (without leading dot).
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Jpeg => "jpg",
            Self::Rgba => "rgba",
            Self::Argb => "argb",
        }
    }

    /// FourCC code associated with this format.
    pub const fn fourcc(self) -> VlcFourcc {
        match self {
            Self::Png => VlcFourcc::from_bytes(*b"png "),
            Self::Webp => VlcFourcc::from_bytes(*b"WEBP"),
            Self::Jpeg => VlcFourcc::from_bytes(*b"jpeg"),
            Self::Rgba => VlcFourcc::from_bytes(*b"RGBA"),
            Self::Argb => VlcFourcc::from_bytes(*b"ARGB"),
        }
    }

    /// Whether the format is a compressed image container rather than raw pixels.
    pub const fn is_encoded_image(self) -> bool {
        matches!(self, Self::Png | Self::Webp | Self::Jpeg)
    }
}

/// Default priority order used when selecting the best thumbnailer format.
pub const DEFAULT_THUMBNAILER_FORMATS: [VlcThumbnailerFormat; 5] = [
    VlcThumbnailerFormat::Png,
    VlcThumbnailerFormat::Webp,
    VlcThumbnailerFormat::Jpeg,
    VlcThumbnailerFormat::Rgba,
    VlcThumbnailerFormat::Argb,
];

/// Get the best possible thumbnailer format from the available encoders
/// (`vlc_preparser_GetBestThumbnailerFormat`).
pub fn vlc_preparser_get_best_thumbnailer_format(
    available_encoders: &[VlcThumbnailerFormat],
) -> VlcResult<(VlcThumbnailerFormat, &'static str)> {
    for &candidate in &DEFAULT_THUMBNAILER_FORMATS {
        if available_encoders.contains(&candidate) {
            return Ok((candidate, candidate.extension()));
        }
    }
    Err(VlcError::NotFound(
        "no image encoder modules available".into(),
    ))
}

/// Check if `format` is handled by the available encoders
/// (`vlc_preparser_CheckThumbnailerFormat`).
pub fn vlc_preparser_check_thumbnailer_format(
    format: VlcThumbnailerFormat,
    available_encoders: &[VlcThumbnailerFormat],
) -> VlcResult<()> {
    if available_encoders.contains(&format) {
        Ok(())
    } else {
        Err(VlcError::NotFound(format!(
            "thumbnailer format {:?} is not supported",
            format
        )))
    }
}

/// Thumbnailer file output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: String,
    /// File mode bits (`mode_t mode` in `open(2)`).
    pub creat_mode: u32,
}

impl VlcThumbnailerOutput {
    pub fn new(
        format: VlcThumbnailerFormat,
        width: i32,
        height: i32,
        crop: bool,
        file_path: impl Into<String>,
    ) -> Self {
        Self {
            format,
            width,
            height,
            crop,
            file_path: file_path.into(),
            creat_mode: 0o644,
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        if self.file_path.is_empty() {
            return Err(VlcError::InvalidArg(
                "thumbnailer output file_path must not be empty".into(),
            ));
        }
        if self.width < 0 || self.height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "thumbnailer output dimensions must be >= 0, got {}x{}",
                self.width, self.height
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Preparser Configuration (`struct vlc_preparser_cfg`)
// ---------------------------------------------------------------------------

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcPreparserCfg {
    /// Combination of `VLC_PREPARSER_TYPE_*` flags setting up domain executors.
    pub types: u32,
    /// Maximum number of threads used by the parser (`0` defaults to `1`).
    pub max_parser_threads: u32,
    /// Maximum number of threads used by the thumbnailer (`0` defaults to `1`).
    pub max_thumbnailer_threads: u32,
    /// Timeout of the preparser and/or thumbnailer (`0` for no limit).
    pub timeout: VlcTick,
    /// Whether the preparser uses an external helper process.
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: 0,
            external_process: false,
        }
    }
}

impl VlcPreparserCfg {
    /// Effective parser thread count (`0` means default `1`).
    pub const fn effective_parser_threads(&self) -> usize {
        if self.max_parser_threads == 0 {
            1
        } else {
            self.max_parser_threads as usize
        }
    }

    /// Effective thumbnailer thread count (`0` means default `1`).
    pub const fn effective_thumbnailer_threads(&self) -> usize {
        if self.max_thumbnailer_threads == 0 {
            1
        } else {
            self.max_thumbnailer_threads as usize
        }
    }

    /// Timeout as `Option<Duration>`, returning `None` when `timeout == 0`.
    pub fn timeout_duration(&self) -> Option<Duration> {
        if self.timeout > 0 {
            Some(Duration::from_micros(self.timeout as u64))
        } else {
            None
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        if (self.types & !VLC_PREPARSER_TYPE_MASK) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid preparser types bitmask: 0x{:x}",
                self.types
            )));
        }
        if self.types == 0 {
            return Err(VlcError::InvalidArg(
                "at least one VLC_PREPARSER_TYPE_* flag must be configured".into(),
            ));
        }
        if self.timeout < 0 {
            return Err(VlcError::InvalidArg(format!(
                "preparser timeout must be >= 0, got {}",
                self.timeout
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Callback Traits & Closure Adapters (`vlc_preparser_cbs`, `vlc_thumbnailer*_cbs`)
// ---------------------------------------------------------------------------

/// Callbacks for parse/fetch requests (`struct vlc_preparser_cbs`).
pub trait VlcPreparserCbs: Send + Sync {
    /// Mandatory callback invoked when the parser finishes, times out, or is cancelled.
    fn on_ended(&self, req: &VlcPreparserReq, status: &PreparserStatus);

    /// Optional callback invoked when a new subtree of subitems is discovered.
    fn on_subtree_added(&self, _req: &VlcPreparserReq, _subtree: &InputItemNode) {}

    /// Optional callback invoked when new attachments are discovered.
    /// May be called multiple times; each slice contains only newly added elements.
    fn on_attachments_added(&self, _req: &VlcPreparserReq, _attachments: &[InputAttachment]) {}
}

/// Callbacks for in-memory thumbnail generation (`struct vlc_thumbnailer_cbs`).
pub trait VlcThumbnailerCbs: Send + Sync {
    /// Mandatory callback invoked exactly once on completion, failure, timeout, or cancellation.
    fn on_ended(
        &self,
        req: &VlcPreparserReq,
        status: &PreparserStatus,
        thumbnail: Option<&Picture>,
    );
}

/// Callbacks for thumbnail-to-files requests (`struct vlc_thumbnailer_to_files_cbs`).
pub trait VlcThumbnailerToFilesCbs: Send + Sync {
    /// Mandatory callback invoked exactly once on completion, failure, timeout, or cancellation.
    ///
    /// When `status` is `PreparserStatus::Success`, `results` has the same length as
    /// the requested `outputs` slice, where `results[i]` indicates whether `outputs[i]`
    /// succeeded. When `status` is not `Success`, `results` is empty.
    fn on_ended(&self, req: &VlcPreparserReq, status: &PreparserStatus, results: &[bool]);
}

/// Closure-backed implementation of [`VlcPreparserCbs`].
pub struct PreparserCallbacks<FEnded, FSubtree = fn(&VlcPreparserReq, &InputItemNode), FAttach = fn(&VlcPreparserReq, &[InputAttachment])>
where
    FEnded: Fn(&VlcPreparserReq, &PreparserStatus) + Send + Sync,
    FSubtree: Fn(&VlcPreparserReq, &InputItemNode) + Send + Sync,
    FAttach: Fn(&VlcPreparserReq, &[InputAttachment]) + Send + Sync,
{
    pub on_ended_fn: FEnded,
    pub on_subtree_added_fn: Option<FSubtree>,
    pub on_attachments_added_fn: Option<FAttach>,
}

impl<FEnded> PreparserCallbacks<FEnded>
where
    FEnded: Fn(&VlcPreparserReq, &PreparserStatus) + Send + Sync,
{
    pub fn from_on_ended(on_ended_fn: FEnded) -> Self {
        Self {
            on_ended_fn,
            on_subtree_added_fn: None,
            on_attachments_added_fn: None,
        }
    }
}

impl<FEnded, FSubtree, FAttach> VlcPreparserCbs for PreparserCallbacks<FEnded, FSubtree, FAttach>
where
    FEnded: Fn(&VlcPreparserReq, &PreparserStatus) + Send + Sync,
    FSubtree: Fn(&VlcPreparserReq, &InputItemNode) + Send + Sync,
    FAttach: Fn(&VlcPreparserReq, &[InputAttachment]) + Send + Sync,
{
    fn on_ended(&self, req: &VlcPreparserReq, status: &PreparserStatus) {
        (self.on_ended_fn)(req, status);
    }

    fn on_subtree_added(&self, req: &VlcPreparserReq, subtree: &InputItemNode) {
        if let Some(cb) = &self.on_subtree_added_fn {
            cb(req, subtree);
        }
    }

    fn on_attachments_added(&self, req: &VlcPreparserReq, attachments: &[InputAttachment]) {
        if let Some(cb) = &self.on_attachments_added_fn {
            cb(req, attachments);
        }
    }
}

/// Closure-backed implementation of [`VlcThumbnailerCbs`].
pub struct ThumbnailerCallbacks<F>(pub F)
where
    F: Fn(&VlcPreparserReq, &PreparserStatus, Option<&Picture>) + Send + Sync;

impl<F> VlcThumbnailerCbs for ThumbnailerCallbacks<F>
where
    F: Fn(&VlcPreparserReq, &PreparserStatus, Option<&Picture>) + Send + Sync,
{
    fn on_ended(
        &self,
        req: &VlcPreparserReq,
        status: &PreparserStatus,
        thumbnail: Option<&Picture>,
    ) {
        (self.0)(req, status, thumbnail);
    }
}

/// Closure-backed implementation of [`VlcThumbnailerToFilesCbs`].
pub struct ThumbnailerToFilesCallbacks<F>(pub F)
where
    F: Fn(&VlcPreparserReq, &PreparserStatus, &[bool]) + Send + Sync;

impl<F> VlcThumbnailerToFilesCbs for ThumbnailerToFilesCallbacks<F>
where
    F: Fn(&VlcPreparserReq, &PreparserStatus, &[bool]) + Send + Sync,
{
    fn on_ended(&self, req: &VlcPreparserReq, status: &PreparserStatus, results: &[bool]) {
        (self.0)(req, status, results);
    }
}

// ---------------------------------------------------------------------------
// Backend Execution Trait & Default Implementation
// ---------------------------------------------------------------------------

/// Context passed to a [`PreparserBackend`] during request execution.
pub struct PreparserExecContext<'a> {
    req: &'a VlcPreparserReq,
    slot: &'a Arc<Mutex<RequestSlot>>,
    deadline: Option<Instant>,
    parse_cbs: Option<&'a Arc<dyn VlcPreparserCbs>>,
}

impl<'a> PreparserExecContext<'a> {
    /// Returns `true` if cancellation was requested for this task.
    pub fn is_cancelled(&self) -> bool {
        self.slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancel_requested
    }

    /// Returns `true` if the task has exceeded the configured timeout.
    pub fn is_timed_out(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    /// Remaining time before timeout, if a timeout is configured.
    pub fn remaining_timeout(&self) -> Option<Duration> {
        self.deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
    }

    /// Emit a discovered subitem subtree to `on_subtree_added` and store it on the item.
    pub fn emit_subtree(&self, subtree: InputItemNode) {
        self.req.item.set_subitems(subtree.clone());
        if let Some(cbs) = self.parse_cbs {
            cbs.on_subtree_added(self.req, &subtree);
        }
    }

    /// Emit newly discovered attachments to `on_attachments_added` and append to the item.
    pub fn emit_attachments(&self, attachments: &[InputAttachment]) {
        for att in attachments {
            self.req.item.add_attachment(att.clone());
        }
        if let Some(cbs) = self.parse_cbs {
            cbs.on_attachments_added(self.req, attachments);
        }
    }
}

/// Pluggable execution backend for parsing, metadata fetching, and thumbnailing.
pub trait PreparserBackend: Send + Sync {
    /// Supported thumbnailer output formats in preference/capability set.
    fn supported_thumbnailer_formats(&self) -> Vec<VlcThumbnailerFormat> {
        DEFAULT_THUMBNAILER_FORMATS.to_vec()
    }

    /// Execute a parse / metadata-fetch task.
    fn preparse(
        &self,
        item: &Arc<InputItem>,
        type_option: u32,
        ctx: &PreparserExecContext<'_>,
    ) -> PreparserStatus;

    /// Generate an in-memory thumbnail [`Picture`].
    fn generate_thumbnail(
        &self,
        item: &Arc<InputItem>,
        arg: &VlcThumbnailerArg,
        ctx: &PreparserExecContext<'_>,
    ) -> Result<Picture, PreparserStatus>;

    /// Generate and export thumbnails to the requested output files.
    fn generate_thumbnail_to_files(
        &self,
        item: &Arc<InputItem>,
        arg: &VlcThumbnailerArg,
        outputs: &[VlcThumbnailerOutput],
        ctx: &PreparserExecContext<'_>,
    ) -> Result<Vec<bool>, PreparserStatus> {
        let pic = self.generate_thumbnail(item, arg, ctx)?;
        let mut results = Vec::with_capacity(outputs.len());
        for out in outputs {
            if ctx.is_cancelled() {
                return Err(PreparserStatus::Cancelled);
            }
            if ctx.is_timed_out() {
                return Err(PreparserStatus::Timeout);
            }
            let encoded = encode_thumbnail_payload(&pic, out);
            let ok = std::fs::write(&out.file_path, encoded).is_ok();
            results.push(ok);
        }
        Ok(results)
    }
}

fn encode_thumbnail_payload(pic: &Picture, out: &VlcThumbnailerOutput) -> Vec<u8> {
    let w = if out.width > 0 {
        out.width as u32
    } else {
        pic.width.max(1)
    };
    let h = if out.height > 0 {
        out.height as u32
    } else {
        pic.height.max(1)
    };
    match out.format {
        VlcThumbnailerFormat::Png => {
            // Minimal recognizable PNG signature + header metadata bytes.
            let mut buf = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
            buf.extend_from_slice(&w.to_be_bytes());
            buf.extend_from_slice(&h.to_be_bytes());
            buf.extend_from_slice(&pic.data);
            buf
        }
        VlcThumbnailerFormat::Webp => {
            let mut buf = b"RIFF\0\0\0\0WEBP".to_vec();
            buf.extend_from_slice(&w.to_le_bytes());
            buf.extend_from_slice(&h.to_le_bytes());
            buf.extend_from_slice(&pic.data);
            buf
        }
        VlcThumbnailerFormat::Jpeg => {
            let mut buf = vec![0xFF, 0xD8, 0xFF, 0xE0];
            buf.extend_from_slice(&w.to_be_bytes());
            buf.extend_from_slice(&h.to_be_bytes());
            buf.extend_from_slice(&pic.data);
            buf.extend_from_slice(&[0xFF, 0xD9]);
            buf
        }
        VlcThumbnailerFormat::Rgba | VlcThumbnailerFormat::Argb => {
            let pixel_bytes = (w as usize).saturating_mul(h as usize).saturating_mul(4);
            let mut buf = vec![0xFFu8; pixel_bytes.min(1024 * 1024)];
            let copy_len = buf.len().min(pic.data.len());
            buf[..copy_len].copy_from_slice(&pic.data[..copy_len]);
            buf
        }
    }
}

/// Default pure-Rust preparser backend.
#[derive(Debug, Default)]
pub struct DefaultPreparserBackend;

impl PreparserBackend for DefaultPreparserBackend {
    fn preparse(
        &self,
        item: &Arc<InputItem>,
        type_option: u32,
        ctx: &PreparserExecContext<'_>,
    ) -> PreparserStatus {
        if ctx.is_cancelled() {
            return PreparserStatus::Cancelled;
        }
        if ctx.is_timed_out() {
            return PreparserStatus::Timeout;
        }
        if (type_option & VLC_PREPARSER_TYPE_PARSE) != 0 {
            if item.get_meta("title").is_none() {
                item.set_meta("title", item.name());
            }
            item.set_preparsed(true);
        }
        if (type_option & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0 {
            item.set_meta("meta_source_local", "checked");
        }
        if (type_option & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0 {
            item.set_meta("meta_source_net", "checked");
        }
        PreparserStatus::Success
    }

    fn generate_thumbnail(
        &self,
        _item: &Arc<InputItem>,
        arg: &VlcThumbnailerArg,
        ctx: &PreparserExecContext<'_>,
    ) -> Result<Picture, PreparserStatus> {
        if ctx.is_cancelled() {
            return Err(PreparserStatus::Cancelled);
        }
        if ctx.is_timed_out() {
            return Err(PreparserStatus::Timeout);
        }
        let date = match arg.seek.target {
            ThumbnailerSeekTarget::None => VLC_TICK_0,
            ThumbnailerSeekTarget::Time(t) => t,
            ThumbnailerSeekTarget::Pos(p) => {
                vlc_tick_from_sec((p * 100.0).round() as i64)
            }
        };
        let mut pic = Picture::new(
            64,
            64,
            VlcFourcc::from_bytes(*b"RGBA"),
            vec![0x80u8; 64 * 64 * 4],
        );
        pic.date = date;
        Ok(pic)
    }
}

// ---------------------------------------------------------------------------
// Preparser Request (`vlc_preparser_req`)
// ---------------------------------------------------------------------------

enum RequestKind {
    Parse {
        type_option: u32,
        cbs: Option<Arc<dyn VlcPreparserCbs>>,
    },
    Thumbnail {
        arg: VlcThumbnailerArg,
        cbs: Option<Arc<dyn VlcThumbnailerCbs>>,
    },
    ThumbnailToFiles {
        arg: VlcThumbnailerArg,
        outputs: Vec<VlcThumbnailerOutput>,
        cbs: Option<Arc<dyn VlcThumbnailerToFilesCbs>>,
    },
}

struct RequestSlot {
    state: PreparserReqState,
    cancel_requested: bool,
    submitted_at: Option<Instant>,
    kind: RequestKind,
}

#[derive(Clone)]
struct QueuedRequest {
    req: VlcPreparserReq,
    slot: Arc<Mutex<RequestSlot>>,
}

/// Request classification exposed by [`VlcPreparserReq::domain`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PreparserReqDomain {
    Parse,
    Thumbnail,
    ThumbnailToFiles,
}

/// Opaque preparser request handle (`vlc_preparser_req`).
///
/// Created in [`PreparserReqState::Idle`] by [`VlcPreparser::new_parse`],
/// [`VlcPreparser::new_thumbnail`], or [`VlcPreparser::new_thumbnail_to_files`],
/// and queued via [`VlcPreparser::submit`].
///
/// Releasing (dropping) a `VlcPreparserReq` does **not** cancel an active
/// request; call [`VlcPreparser::cancel`] to cancel.
#[derive(Clone)]
pub struct VlcPreparserReq {
    id: u64,
    preparser_id: u64,
    domain: PreparserReqDomain,
    item: Arc<InputItem>,
    slot: Arc<Mutex<RequestSlot>>,
}

impl std::fmt::Debug for VlcPreparserReq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcPreparserReq")
            .field("id", &self.id)
            .field("preparser_id", &self.preparser_id)
            .field("domain", &self.domain)
            .field("state", &self.state())
            .finish()
    }
}

impl VlcPreparserReq {
    /// Unique request identifier within the process.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Domain of this request (`Parse`, `Thumbnail`, or `ThumbnailToFiles`).
    pub const fn domain(&self) -> PreparserReqDomain {
        self.domain
    }

    /// Current lifecycle state of this request.
    pub fn state(&self) -> PreparserReqState {
        self.slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
    }

    /// Fetch the input item associated with the request (`vlc_preparser_req_GetItem`).
    pub fn item(&self) -> &Arc<InputItem> {
        &self.item
    }

    /// Explicitly release this request handle (`vlc_preparser_req_Release`).
    ///
    /// Dropping the handle has the identical effect and never cancels an active
    /// request.
    pub fn release(self) {
        drop(self);
    }
}

/// Free-function alias for [`VlcPreparserReq::item`] (`vlc_preparser_req_GetItem`).
pub fn vlc_preparser_req_get_item(req: &VlcPreparserReq) -> &Arc<InputItem> {
    req.item()
}

/// Free-function alias for [`VlcPreparserReq::release`] (`vlc_preparser_req_Release`).
pub fn vlc_preparser_req_release(req: VlcPreparserReq) {
    req.release();
}

// ---------------------------------------------------------------------------
// Preparser Core (`vlc_preparser_t`)
// ---------------------------------------------------------------------------

static NEXT_PREPARSER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

struct PreparserQueues {
    shutdown: bool,
    parse_queue: VecDeque<QueuedRequest>,
    thumbnail_queue: VecDeque<QueuedRequest>,
    active_requests: Vec<QueuedRequest>,
}

struct PreparserShared {
    id: u64,
    cfg: VlcPreparserCfg,
    backend: Arc<dyn PreparserBackend>,
    queues: Mutex<PreparserQueues>,
    parse_cv: Condvar,
    thumb_cv: Condvar,
}

enum CancelledCallback {
    Parse {
        req: VlcPreparserReq,
        cbs: Arc<dyn VlcPreparserCbs>,
    },
    Thumbnail {
        req: VlcPreparserReq,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    },
    ThumbnailToFiles {
        req: VlcPreparserReq,
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    },
}

impl CancelledCallback {
    fn invoke_cancelled(self) {
        match self {
            Self::Parse { req, cbs } => {
                cbs.on_ended(&req, &PreparserStatus::Cancelled);
            }
            Self::Thumbnail { req, cbs } => {
                cbs.on_ended(&req, &PreparserStatus::Cancelled, None);
            }
            Self::ThumbnailToFiles { req, cbs } => {
                cbs.on_ended(&req, &PreparserStatus::Cancelled, &[]);
            }
        }
    }
}

/// Asynchronous media preparser and thumbnailer (`vlc_preparser_t`).
pub struct VlcPreparser {
    shared: Arc<PreparserShared>,
    workers: Vec<JoinHandle<()>>,
}

impl VlcPreparser {
    /// Create a new preparser with the default pure-Rust backend (`vlc_preparser_New`).
    pub fn new(cfg: VlcPreparserCfg) -> VlcResult<Self> {
        Self::new_with_backend(cfg, Arc::new(DefaultPreparserBackend))
    }

    /// Create a new preparser with a custom [`PreparserBackend`].
    pub fn new_with_backend(
        cfg: VlcPreparserCfg,
        backend: Arc<dyn PreparserBackend>,
    ) -> VlcResult<Self> {
        cfg.validate()?;

        let id = NEXT_PREPARSER_ID.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::new(PreparserShared {
            id,
            cfg,
            backend,
            queues: Mutex::new(PreparserQueues {
                shutdown: false,
                parse_queue: VecDeque::new(),
                thumbnail_queue: VecDeque::new(),
                active_requests: Vec::new(),
            }),
            parse_cv: Condvar::new(),
            thumb_cv: Condvar::new(),
        });

        let mut workers = Vec::new();

        if (cfg.types & PARSE_DOMAIN_TYPES) != 0 {
            let count = cfg.effective_parser_threads();
            for idx in 0..count {
                let s = Arc::clone(&shared);
                let handle = thread::Builder::new()
                    .name(format!("vlc-preparser-parse-{id}-{idx}"))
                    .spawn(move || worker_loop(s, true))
                    .map_err(|e| VlcError::Generic(format!("failed to spawn parser thread: {e}")))?;
                workers.push(handle);
            }
        }

        if (cfg.types & THUMBNAIL_DOMAIN_TYPES) != 0 {
            let count = cfg.effective_thumbnailer_threads();
            for idx in 0..count {
                let s = Arc::clone(&shared);
                let handle = thread::Builder::new()
                    .name(format!("vlc-preparser-thumb-{id}-{idx}"))
                    .spawn(move || worker_loop(s, false))
                    .map_err(|e| {
                        VlcError::Generic(format!("failed to spawn thumbnailer thread: {e}"))
                    })?;
                workers.push(handle);
            }
        }

        Ok(Self { shared, workers })
    }

    /// Return the configuration used to create this preparser.
    pub fn config(&self) -> VlcPreparserCfg {
        self.shared.cfg
    }

    /// Get the best possible thumbnailer format supported by this preparser's backend
    /// (`vlc_preparser_GetBestThumbnailerFormat`).
    pub fn best_thumbnailer_format(&self) -> VlcResult<(VlcThumbnailerFormat, &'static str)> {
        let supported = self.shared.backend.supported_thumbnailer_formats();
        vlc_preparser_get_best_thumbnailer_format(&supported)
    }

    /// Check if `format` is supported by this preparser's backend
    /// (`vlc_preparser_CheckThumbnailerFormat`).
    pub fn check_thumbnailer_format(&self, format: VlcThumbnailerFormat) -> VlcResult<()> {
        let supported = self.shared.backend.supported_thumbnailer_formats();
        vlc_preparser_check_thumbnailer_format(format, &supported)
    }

    /// Create an idle parse/fetch request (`vlc_preparser_req_NewParse`).
    pub fn new_parse(
        &self,
        item: Arc<InputItem>,
        type_option: u32,
        cbs: Arc<dyn VlcPreparserCbs>,
    ) -> VlcResult<VlcPreparserReq> {
        let flags = PreparserTypeOptions::new(type_option);
        if flags.has_unknown_bits() {
            return Err(VlcError::InvalidArg(format!(
                "unknown preparser flags in 0x{:x}",
                type_option
            )));
        }
        let req_types = flags.types_only();
        if (req_types & THUMBNAIL_DOMAIN_TYPES) != 0 {
            return Err(VlcError::InvalidArg(
                "thumbnail types are not valid for new_parse; use new_thumbnail*".into(),
            ));
        }
        if req_types == 0 {
            return Err(VlcError::InvalidArg(
                "new_parse requires at least one VLC_PREPARSER_TYPE_PARSE/FETCHMETA_* flag".into(),
            ));
        }
        if (req_types & !self.shared.cfg.types) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "requested types 0x{:x} are not enabled in preparser config 0x{:x}",
                req_types, self.shared.cfg.types
            )));
        }

        Ok(self.make_req(
            PreparserReqDomain::Parse,
            item,
            RequestKind::Parse {
                type_option,
                cbs: Some(cbs),
            },
        ))
    }

    /// Create an idle thumbnail generation request (`vlc_preparser_req_NewThumbnail`).
    pub fn new_thumbnail(
        &self,
        item: Arc<InputItem>,
        arg: Option<VlcThumbnailerArg>,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    ) -> VlcResult<VlcPreparserReq> {
        if (self.shared.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL) == 0 {
            return Err(VlcError::InvalidArg(
                "VLC_PREPARSER_TYPE_THUMBNAIL is not enabled in preparser config".into(),
            ));
        }
        let resolved_arg = arg.unwrap_or_default();
        resolved_arg.validate()?;

        Ok(self.make_req(
            PreparserReqDomain::Thumbnail,
            item,
            RequestKind::Thumbnail {
                arg: resolved_arg,
                cbs: Some(cbs),
            },
        ))
    }

    /// Create an idle thumbnail-to-files request (`vlc_preparser_req_NewThumbnailToFiles`).
    pub fn new_thumbnail_to_files(
        &self,
        item: Arc<InputItem>,
        arg: Option<VlcThumbnailerArg>,
        outputs: Vec<VlcThumbnailerOutput>,
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    ) -> VlcResult<VlcPreparserReq> {
        if (self.shared.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES) == 0 {
            return Err(VlcError::InvalidArg(
                "VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES is not enabled in preparser config".into(),
            ));
        }
        if outputs.is_empty() {
            return Err(VlcError::InvalidArg(
                "new_thumbnail_to_files requires at least one output".into(),
            ));
        }
        for out in &outputs {
            out.validate()?;
        }
        let resolved_arg = arg.unwrap_or_default();
        resolved_arg.validate()?;

        Ok(self.make_req(
            PreparserReqDomain::ThumbnailToFiles,
            item,
            RequestKind::ThumbnailToFiles {
                arg: resolved_arg,
                outputs,
                cbs: Some(cbs),
            },
        ))
    }

    fn make_req(
        &self,
        domain: PreparserReqDomain,
        item: Arc<InputItem>,
        kind: RequestKind,
    ) -> VlcPreparserReq {
        let id = NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        let slot = Arc::new(Mutex::new(RequestSlot {
            state: PreparserReqState::Idle,
            cancel_requested: false,
            submitted_at: None,
            kind,
        }));
        VlcPreparserReq {
            id,
            preparser_id: self.shared.id,
            domain,
            item,
            slot,
        }
    }

    /// Submit a request created by `new_*` (`vlc_preparser_Submit`).
    ///
    /// On `Ok(())`, `on_ended` is guaranteed to be invoked exactly once.
    /// On `Err(_)`, the request was not queued, remains `Idle`, no callback is invoked,
    /// and the caller may resubmit it later.
    pub fn submit(&self, req: &VlcPreparserReq) -> VlcResult<()> {
        if req.preparser_id != self.shared.id {
            return Err(VlcError::InvalidArg(
                "request does not belong to this preparser".into(),
            ));
        }

        let mut queues = self
            .shared
            .queues
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        if queues.shutdown {
            return Err(VlcError::Generic("preparser is shutting down".into()));
        }

        {
            let mut slot = req.slot.lock().unwrap_or_else(|e| e.into_inner());
            if slot.state != PreparserReqState::Idle {
                return Err(VlcError::InvalidArg(format!(
                    "request {} is in state {:?} and cannot be submitted",
                    req.id, slot.state
                )));
            }
            slot.state = PreparserReqState::Queued;
            slot.cancel_requested = false;
            slot.submitted_at = Some(Instant::now());
        }

        let queued = QueuedRequest {
            req: req.clone(),
            slot: Arc::clone(&req.slot),
        };
        queues.active_requests.push(queued.clone());

        match req.domain {
            PreparserReqDomain::Parse => {
                queues.parse_queue.push_back(queued);
                self.shared.parse_cv.notify_one();
            }
            PreparserReqDomain::Thumbnail | PreparserReqDomain::ThumbnailToFiles => {
                queues.thumbnail_queue.push_back(queued);
                self.shared.thumb_cv.notify_one();
            }
        }

        Ok(())
    }

    /// Cancel ongoing or queued tasks (`vlc_preparser_Cancel`).
    ///
    /// - Pass `Some(req)` to cancel a single request.
    /// - Pass `None` to cancel all pending and running tasks.
    ///
    /// Returns the number of tasks cancelled. Callbacks for queued (not yet
    /// started) tasks run synchronously on the calling thread after internal
    /// locks are released.
    pub fn cancel(&self, req: Option<&VlcPreparserReq>) -> usize {
        if let Some(target) = req {
            if target.preparser_id != self.shared.id {
                return 0;
            }
        }

        let mut cancelled_count = 0usize;
        let mut sync_callbacks = Vec::new();

        {
            let mut queues = self
                .shared
                .queues
                .lock()
                .unwrap_or_else(|e| e.into_inner());

            let target_id = req.map(VlcPreparserReq::id);

            // Cancel queued tasks in both queues.
            drain_cancelled_from_queue(
                &mut queues.parse_queue,
                target_id,
                &mut cancelled_count,
                &mut sync_callbacks,
            );
            drain_cancelled_from_queue(
                &mut queues.thumbnail_queue,
                target_id,
                &mut cancelled_count,
                &mut sync_callbacks,
            );

            // Remove terminated/cancelled entries from active_requests and flag running ones.
            queues.active_requests.retain(|entry| {
                let mut slot = entry.slot.lock().unwrap_or_else(|e| e.into_inner());
                if slot.state.is_terminal() {
                    return false;
                }
                let matches = target_id.is_none_or(|id| id == entry.req.id);
                if matches && slot.state == PreparserReqState::Running && !slot.cancel_requested {
                    slot.cancel_requested = true;
                    cancelled_count += 1;
                }
                true
            });
        }

        // Invoke synchronous callbacks for unstarted queued requests outside locks.
        for cb in sync_callbacks {
            cb.invoke_cancelled();
        }

        cancelled_count
    }

    /// Destroy the preparser and join all worker threads (`vlc_preparser_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    fn shutdown_and_join(&mut self) {
        let mut sync_callbacks = Vec::new();

        {
            let mut queues = self
                .shared
                .queues
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if queues.shutdown {
                return;
            }
            queues.shutdown = true;

            let mut ignored = 0usize;
            drain_cancelled_from_queue(
                &mut queues.parse_queue,
                None,
                &mut ignored,
                &mut sync_callbacks,
            );
            drain_cancelled_from_queue(
                &mut queues.thumbnail_queue,
                None,
                &mut ignored,
                &mut sync_callbacks,
            );

            for entry in &queues.active_requests {
                let mut slot = entry.slot.lock().unwrap_or_else(|e| e.into_inner());
                if slot.state == PreparserReqState::Running {
                    slot.cancel_requested = true;
                }
            }

            self.shared.parse_cv.notify_all();
            self.shared.thumb_cv.notify_all();
        }

        for cb in sync_callbacks {
            cb.invoke_cancelled();
        }

        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcPreparser {
    fn drop(&mut self) {
        self.shutdown_and_join();
    }
}

fn drain_cancelled_from_queue(
    queue: &mut VecDeque<QueuedRequest>,
    target_id: Option<u64>,
    cancelled_count: &mut usize,
    sync_callbacks: &mut Vec<CancelledCallback>,
) {
    let mut kept = VecDeque::with_capacity(queue.len());
    while let Some(entry) = queue.pop_front() {
        let matches = target_id.is_none_or(|id| id == entry.req.id);
        if matches {
            let mut slot = entry.slot.lock().unwrap_or_else(|e| e.into_inner());
            if slot.state == PreparserReqState::Queued {
                slot.state = PreparserReqState::Cancelled;
                slot.cancel_requested = true;
                *cancelled_count += 1;
                if let Some(cb) = take_cancelled_callback(&entry.req, &mut slot.kind) {
                    sync_callbacks.push(cb);
                }
                continue;
            }
        }
        kept.push_back(entry);
    }
    *queue = kept;
}

fn take_cancelled_callback(
    req: &VlcPreparserReq,
    kind: &mut RequestKind,
) -> Option<CancelledCallback> {
    match kind {
        RequestKind::Parse { cbs, .. } => cbs
            .take()
            .map(|c| CancelledCallback::Parse { req: req.clone(), cbs: c }),
        RequestKind::Thumbnail { cbs, .. } => cbs.take().map(|c| CancelledCallback::Thumbnail {
            req: req.clone(),
            cbs: c,
        }),
        RequestKind::ThumbnailToFiles { cbs, .. } => {
            cbs.take()
                .map(|c| CancelledCallback::ThumbnailToFiles {
                    req: req.clone(),
                    cbs: c,
                })
        }
    }
}

fn worker_loop(shared: Arc<PreparserShared>, is_parser_worker: bool) {
    loop {
        let next_req = {
            let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let popped = if is_parser_worker {
                    queues.parse_queue.pop_front()
                } else {
                    queues.thumbnail_queue.pop_front()
                };
                if let Some(item) = popped {
                    break Some(item);
                }
                if queues.shutdown {
                    break None;
                }
                queues = if is_parser_worker {
                    shared
                        .parse_cv
                        .wait(queues)
                        .unwrap_or_else(|e| e.into_inner())
                } else {
                    shared
                        .thumb_cv
                        .wait(queues)
                        .unwrap_or_else(|e| e.into_inner())
                };
            }
        };

        let Some(entry) = next_req else {
            break;
        };

        execute_request(&shared, entry);
    }
}

fn execute_request(shared: &Arc<PreparserShared>, entry: QueuedRequest) {
    enum WorkPlan {
        Parse {
            type_option: u32,
            cbs: Arc<dyn VlcPreparserCbs>,
            deadline: Option<Instant>,
        },
        Thumbnail {
            arg: VlcThumbnailerArg,
            cbs: Arc<dyn VlcThumbnailerCbs>,
            deadline: Option<Instant>,
        },
        ThumbnailToFiles {
            arg: VlcThumbnailerArg,
            outputs: Vec<VlcThumbnailerOutput>,
            cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
            deadline: Option<Instant>,
        },
    }

    let plan = {
        let mut slot = entry.slot.lock().unwrap_or_else(|e| e.into_inner());
        if slot.state != PreparserReqState::Queued || slot.cancel_requested {
            return;
        }
        slot.state = PreparserReqState::Running;
        let deadline = shared
            .cfg
            .timeout_duration()
            .and_then(|d| slot.submitted_at.map(|t| t + d));

        match &slot.kind {
            RequestKind::Parse { type_option, cbs } => {
                let Some(cbs) = cbs.as_ref().map(Arc::clone) else {
                    return;
                };
                WorkPlan::Parse {
                    type_option: *type_option,
                    cbs,
                    deadline,
                }
            }
            RequestKind::Thumbnail { arg, cbs } => {
                let Some(cbs) = cbs.as_ref().map(Arc::clone) else {
                    return;
                };
                WorkPlan::Thumbnail {
                    arg: *arg,
                    cbs,
                    deadline,
                }
            }
            RequestKind::ThumbnailToFiles { arg, outputs, cbs } => {
                let Some(cbs) = cbs.as_ref().map(Arc::clone) else {
                    return;
                };
                WorkPlan::ThumbnailToFiles {
                    arg: *arg,
                    outputs: outputs.clone(),
                    cbs,
                    deadline,
                }
            }
        }
    };

    match plan {
        WorkPlan::Parse {
            type_option,
            cbs,
            deadline,
        } => {
            let ctx = PreparserExecContext {
                req: &entry.req,
                slot: &entry.slot,
                deadline,
                parse_cbs: Some(&cbs),
            };
            let raw_status = if ctx.is_cancelled() {
                PreparserStatus::Cancelled
            } else if ctx.is_timed_out() {
                PreparserStatus::Timeout
            } else {
                shared.backend.preparse(&entry.req.item, type_option, &ctx)
            };
            let final_status = finalize_request_status(&entry, raw_status, &ctx);
            if take_and_clear_parse_cb(&entry.slot).is_some() {
                remove_active_request(shared, entry.req.id);
                cbs.on_ended(&entry.req, &final_status);
            }
        }
        WorkPlan::Thumbnail { arg, cbs, deadline } => {
            let ctx = PreparserExecContext {
                req: &entry.req,
                slot: &entry.slot,
                deadline,
                parse_cbs: None,
            };
            let result = if ctx.is_cancelled() {
                Err(PreparserStatus::Cancelled)
            } else if ctx.is_timed_out() {
                Err(PreparserStatus::Timeout)
            } else {
                shared
                    .backend
                    .generate_thumbnail(&entry.req.item, &arg, &ctx)
            };
            let (final_status, pic) = match result {
                Ok(picture) => {
                    let s = finalize_request_status(&entry, PreparserStatus::Success, &ctx);
                    if s.is_success() {
                        (s, Some(picture))
                    } else {
                        (s, None)
                    }
                }
                Err(err_status) => (finalize_request_status(&entry, err_status, &ctx), None),
            };
            if take_and_clear_thumb_cb(&entry.slot).is_some() {
                remove_active_request(shared, entry.req.id);
                cbs.on_ended(&entry.req, &final_status, pic.as_ref());
            }
        }
        WorkPlan::ThumbnailToFiles {
            arg,
            outputs,
            cbs,
            deadline,
        } => {
            let ctx = PreparserExecContext {
                req: &entry.req,
                slot: &entry.slot,
                deadline,
                parse_cbs: None,
            };
            let result = if ctx.is_cancelled() {
                Err(PreparserStatus::Cancelled)
            } else if ctx.is_timed_out() {
                Err(PreparserStatus::Timeout)
            } else {
                shared
                    .backend
                    .generate_thumbnail_to_files(&entry.req.item, &arg, &outputs, &ctx)
            };
            let (final_status, results) = match result {
                Ok(res_vec) => {
                    let s = finalize_request_status(&entry, PreparserStatus::Success, &ctx);
                    if s.is_success() {
                        (s, res_vec)
                    } else {
                        (s, Vec::new())
                    }
                }
                Err(err_status) => (finalize_request_status(&entry, err_status, &ctx), Vec::new()),
            };
            if take_and_clear_thumb_files_cb(&entry.slot).is_some() {
                remove_active_request(shared, entry.req.id);
                cbs.on_ended(&entry.req, &final_status, &results);
            }
        }
    }
}

fn finalize_request_status(
    entry: &QueuedRequest,
    raw_status: PreparserStatus,
    ctx: &PreparserExecContext<'_>,
) -> PreparserStatus {
    let mut slot = entry.slot.lock().unwrap_or_else(|e| e.into_inner());
    let final_status = if slot.cancel_requested {
        PreparserStatus::Cancelled
    } else if ctx.is_timed_out() && raw_status.is_success() {
        PreparserStatus::Timeout
    } else {
        raw_status
    };
    slot.state = match &final_status {
        PreparserStatus::Success => PreparserReqState::Completed,
        PreparserStatus::Cancelled => PreparserReqState::Cancelled,
        PreparserStatus::Timeout => PreparserReqState::TimedOut,
        PreparserStatus::Error(_) => PreparserReqState::Failed,
    };
    final_status
}

fn take_and_clear_parse_cb(slot: &Arc<Mutex<RequestSlot>>) -> Option<Arc<dyn VlcPreparserCbs>> {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    match &mut guard.kind {
        RequestKind::Parse { cbs, .. } => cbs.take(),
        _ => None,
    }
}

fn take_and_clear_thumb_cb(slot: &Arc<Mutex<RequestSlot>>) -> Option<Arc<dyn VlcThumbnailerCbs>> {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    match &mut guard.kind {
        RequestKind::Thumbnail { cbs, .. } => cbs.take(),
        _ => None,
    }
}

fn take_and_clear_thumb_files_cb(
    slot: &Arc<Mutex<RequestSlot>>,
) -> Option<Arc<dyn VlcThumbnailerToFilesCbs>> {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    match &mut guard.kind {
        RequestKind::ThumbnailToFiles { cbs, .. } => cbs.take(),
        _ => None,
    }
}

fn remove_active_request(shared: &Arc<PreparserShared>, req_id: u64) {
    let mut queues = shared.queues.lock().unwrap_or_else(|e| e.into_inner());
    queues.active_requests.retain(|e| e.req.id != req_id);
}

// ---------------------------------------------------------------------------
// C-Style Convenience Function Aliases (`vlc_preparser_*`)
// ---------------------------------------------------------------------------

pub fn vlc_preparser_new(cfg: VlcPreparserCfg) -> VlcResult<VlcPreparser> {
    VlcPreparser::new(cfg)
}

pub fn vlc_preparser_submit(preparser: &VlcPreparser, req: &VlcPreparserReq) -> VlcResult<()> {
    preparser.submit(req)
}

pub fn vlc_preparser_cancel(preparser: &VlcPreparser, req: Option<&VlcPreparserReq>) -> usize {
    preparser.cancel(req)
}

pub fn vlc_preparser_delete(preparser: VlcPreparser) {
    preparser.delete();
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn test_flags_config_and_thumbnailer_format_helpers() {
        let flags = PreparserTypeOptions::new(
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL | VLC_PREPARSER_OPTION_SUBITEMS,
        );
        assert_eq!(
            flags.types_only(),
            VLC_PREPARSER_TYPE_PARSE
                | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
                | VLC_PREPARSER_TYPE_FETCHMETA_NET
        );
        assert_eq!(flags.options_only(), VLC_PREPARSER_OPTION_SUBITEMS);
        assert!(!flags.has_unknown_bits());

        let cfg = VlcPreparserCfg::default();
        assert_eq!(cfg.effective_parser_threads(), 1);
        assert_eq!(cfg.effective_thumbnailer_threads(), 1);
        assert!(cfg.validate().is_ok());

        let bad_cfg = VlcPreparserCfg {
            types: 0,
            ..Default::default()
        };
        assert!(bad_cfg.validate().is_err());

        assert_eq!(
            vlc_preparser_get_best_thumbnailer_format(&[
                VlcThumbnailerFormat::Jpeg,
                VlcThumbnailerFormat::Png,
            ])
            .unwrap(),
            (VlcThumbnailerFormat::Png, "png")
        );
        assert!(vlc_preparser_get_best_thumbnailer_format(&[]).is_err());
        assert!(
            vlc_preparser_check_thumbnailer_format(
                VlcThumbnailerFormat::Webp,
                &[VlcThumbnailerFormat::Webp]
            )
            .is_ok()
        );
        assert!(
            vlc_preparser_check_thumbnailer_format(
                VlcThumbnailerFormat::Webp,
                &[VlcThumbnailerFormat::Png]
            )
            .is_err()
        );
    }

    #[test]
    fn test_parse_lifecycle_subitems_attachments_and_resubmit_rejection() {
        struct RichBackend;
        impl PreparserBackend for RichBackend {
            fn preparse(
                &self,
                item: &Arc<InputItem>,
                _type_option: u32,
                ctx: &PreparserExecContext<'_>,
            ) -> PreparserStatus {
                let child = Arc::new(InputItem::new("file:///sub.mkv", "sub.mkv"));
                let mut subtree = InputItemNode::new(Arc::clone(item));
                subtree.add_child(InputItemNode::new(child));
                ctx.emit_subtree(subtree);

                ctx.emit_attachments(&[InputAttachment::new(
                    "cover.jpg",
                    "image/jpeg",
                    "Front cover",
                    vec![0xFF, 0xD8, 0xFF, 0xD9],
                )]);

                item.set_duration(vlc_tick_from_sec(42));
                item.set_preparsed(true);
                PreparserStatus::Success
            }

            fn generate_thumbnail(
                &self,
                _item: &Arc<InputItem>,
                _arg: &VlcThumbnailerArg,
                _ctx: &PreparserExecContext<'_>,
            ) -> Result<Picture, PreparserStatus> {
                Err(PreparserStatus::Error(VlcError::Unsupported(
                    "not used".into(),
                )))
            }
        }

        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
            max_parser_threads: 1,
            ..Default::default()
        };
        let preparser = VlcPreparser::new_with_backend(cfg, Arc::new(RichBackend)).unwrap();
        let item = Arc::new(InputItem::new("file:///movie.mkv", "movie.mkv"));

        // Reject types not enabled in cfg
        let (tx_bad, _rx_bad) = mpsc::channel();
        let bad_cbs = Arc::new(PreparserCallbacks::from_on_ended(move |_, s| {
            let _ = tx_bad.send(s.clone());
        }));
        assert!(
            preparser
                .new_parse(Arc::clone(&item), VLC_PREPARSER_TYPE_FETCHMETA_NET, bad_cbs)
                .is_err()
        );

        let (tx_done, rx_done) = mpsc::channel();
        let (tx_sub, rx_sub) = mpsc::channel();
        let (tx_att, rx_att) = mpsc::channel();

        let cbs = Arc::new(PreparserCallbacks {
            on_ended_fn: move |req: &VlcPreparserReq, status: &PreparserStatus| {
                let _ = tx_done.send((req.id(), req.item().duration(), status.clone()));
            },
            on_subtree_added_fn: Some(move |_req: &VlcPreparserReq, subtree: &InputItemNode| {
                let _ = tx_sub.send(subtree.children.len());
            }),
            on_attachments_added_fn: Some(
                move |_req: &VlcPreparserReq, atts: &[InputAttachment]| {
                    let _ = tx_att.send(atts.len());
                },
            ),
        });

        let req = preparser
            .new_parse(
                Arc::clone(&item),
                VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS,
                cbs,
            )
            .unwrap();
        assert_eq!(req.state(), PreparserReqState::Idle);
        assert_eq!(vlc_preparser_req_get_item(&req).name(), "movie.mkv");

        preparser.submit(&req).unwrap();
        // Second submit of already-queued/completed request must fail.
        assert!(preparser.submit(&req).is_err());

        let (req_id, dur, status) = rx_done.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(req_id, req.id());
        assert_eq!(dur, vlc_tick_from_sec(42));
        assert!(status.is_success());
        assert_eq!(req.state(), PreparserReqState::Completed);
        assert_eq!(rx_sub.try_recv().unwrap(), 1);
        assert_eq!(rx_att.try_recv().unwrap(), 1);
        assert!(item.is_preparsed());
        assert_eq!(preparser.cancel(Some(&req)), 0);

        vlc_preparser_req_release(req);
        preparser.delete();
    }

    #[test]
    fn test_thumbnail_and_thumbnail_to_files() {
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            max_thumbnailer_threads: 1,
            ..Default::default()
        };
        let preparser = VlcPreparser::new(cfg).unwrap();
        let item = Arc::new(InputItem::new("file:///clip.mp4", "clip.mp4"));

        // Invalid seek pos must fail validation.
        let (tx_unused, _) = mpsc::channel();
        let unused_cbs = Arc::new(ThumbnailerCallbacks(move |_, s, _| {
            let _ = tx_unused.send(s.clone());
        }));
        let bad_arg = VlcThumbnailerArg {
            seek: ThumbnailerSeek {
                target: ThumbnailerSeekTarget::Pos(1.5),
                speed: ThumbnailerSeekSpeed::Fast,
            },
            hw_dec: false,
        };
        assert!(
            preparser
                .new_thumbnail(Arc::clone(&item), Some(bad_arg), unused_cbs)
                .is_err()
        );

        // In-memory thumbnail test.
        let (tx_thumb, rx_thumb) = mpsc::channel();
        let thumb_cbs = Arc::new(ThumbnailerCallbacks(move |_req, status, pic| {
            let _ = tx_thumb.send((status.clone(), pic.cloned()));
        }));
        let arg = VlcThumbnailerArg {
            seek: ThumbnailerSeek {
                target: ThumbnailerSeekTarget::Time(vlc_tick_from_sec(5)),
                speed: ThumbnailerSeekSpeed::Precise,
            },
            hw_dec: false,
        };
        let req_thumb = preparser
            .new_thumbnail(Arc::clone(&item), Some(arg), thumb_cbs)
            .unwrap();
        preparser.submit(&req_thumb).unwrap();

        let (status, pic) = rx_thumb.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(status.is_success());
        let pic = pic.expect("thumbnail picture expected");
        assert_eq!(pic.width, 64);
        assert_eq!(pic.date, vlc_tick_from_sec(5));

        // Thumbnail to files test (1 valid path, 1 missing parent dir path).
        let unique = format!(
            "vlc_preparser_test_{}_{}.png",
            std::process::id(),
            req_thumb.id()
        );
        let ok_path = std::env::temp_dir().join(unique);
        let bad_path = std::env::temp_dir()
            .join("nonexistent_vlc_preparser_dir_xyz_999")
            .join("thumb.jpg");

        let outputs = vec![
            VlcThumbnailerOutput::new(
                VlcThumbnailerFormat::Png,
                128,
                72,
                true,
                ok_path.to_string_lossy().into_owned(),
            ),
            VlcThumbnailerOutput::new(
                VlcThumbnailerFormat::Jpeg,
                64,
                36,
                false,
                bad_path.to_string_lossy().into_owned(),
            ),
        ];

        let (tx_files, rx_files) = mpsc::channel();
        let files_cbs = Arc::new(ThumbnailerToFilesCallbacks(move |_req, status, res| {
            let _ = tx_files.send((status.clone(), res.to_vec()));
        }));
        let req_files = preparser
            .new_thumbnail_to_files(item, None, outputs, files_cbs)
            .unwrap();
        preparser.submit(&req_files).unwrap();

        let (files_status, res_vec) = rx_files.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(files_status.is_success());
        assert_eq!(res_vec, vec![true, false]);
        assert!(ok_path.exists());
        let _ = std::fs::remove_file(&ok_path);
    }

    #[test]
    fn test_cancel_queued_and_running_requests() {
        struct GateBackend {
            started_tx: Mutex<Option<mpsc::Sender<()>>>,
            release_rx: Mutex<mpsc::Receiver<()>>,
        }
        impl PreparserBackend for GateBackend {
            fn preparse(
                &self,
                _item: &Arc<InputItem>,
                _type_option: u32,
                ctx: &PreparserExecContext<'_>,
            ) -> PreparserStatus {
                if let Some(tx) = self.started_tx.lock().unwrap().take() {
                    let _ = tx.send(());
                }
                let _ = self
                    .release_rx
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(2));
                if ctx.is_cancelled() {
                    PreparserStatus::Cancelled
                } else {
                    PreparserStatus::Success
                }
            }

            fn generate_thumbnail(
                &self,
                _item: &Arc<InputItem>,
                _arg: &VlcThumbnailerArg,
                _ctx: &PreparserExecContext<'_>,
            ) -> Result<Picture, PreparserStatus> {
                Err(PreparserStatus::Cancelled)
            }
        }

        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let backend = Arc::new(GateBackend {
            started_tx: Mutex::new(Some(started_tx)),
            release_rx: Mutex::new(release_rx),
        });

        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            ..Default::default()
        };
        let preparser = VlcPreparser::new_with_backend(cfg, backend).unwrap();

        let (tx1, rx1) = mpsc::channel();
        let (tx2, rx2) = mpsc::channel();
        let req1 = preparser
            .new_parse(
                Arc::new(InputItem::new("file:///a.mp4", "a.mp4")),
                VLC_PREPARSER_TYPE_PARSE,
                Arc::new(PreparserCallbacks::from_on_ended(move |_, s| {
                    let _ = tx1.send(s.clone());
                })),
            )
            .unwrap();
        let req2 = preparser
            .new_parse(
                Arc::new(InputItem::new("file:///b.mp4", "b.mp4")),
                VLC_PREPARSER_TYPE_PARSE,
                Arc::new(PreparserCallbacks::from_on_ended(move |_, s| {
                    let _ = tx2.send(s.clone());
                })),
            )
            .unwrap();

        // Idle request cancel is a no-op.
        assert_eq!(preparser.cancel(Some(&req2)), 0);

        preparser.submit(&req1).unwrap();
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        // Single parser thread is blocked on req1, so req2 stays Queued.
        preparser.submit(&req2).unwrap();
        assert_eq!(req2.state(), PreparserReqState::Queued);

        // Cancelling queued req2 invokes on_ended synchronously with Cancelled.
        assert_eq!(preparser.cancel(Some(&req2)), 1);
        assert_eq!(rx2.try_recv().unwrap(), PreparserStatus::Cancelled);
        assert_eq!(req2.state(), PreparserReqState::Cancelled);
        assert_eq!(preparser.cancel(Some(&req2)), 0);

        // Cancel running req1 via cancel(None) ("cancel all").
        assert_eq!(preparser.cancel(None), 1);
        assert_eq!(preparser.cancel(None), 0);
        let _ = release_tx.send(());

        assert_eq!(
            rx1.recv_timeout(Duration::from_secs(2)).unwrap(),
            PreparserStatus::Cancelled
        );
        assert_eq!(req1.state(), PreparserReqState::Cancelled);
    }

    #[test]
    fn test_timeout_status_delivery() {
        struct SlowBackend;
        impl PreparserBackend for SlowBackend {
            fn preparse(
                &self,
                _item: &Arc<InputItem>,
                _type_option: u32,
                ctx: &PreparserExecContext<'_>,
            ) -> PreparserStatus {
                thread::sleep(Duration::from_millis(25));
                if ctx.is_timed_out() {
                    PreparserStatus::Timeout
                } else {
                    PreparserStatus::Success
                }
            }

            fn generate_thumbnail(
                &self,
                _item: &Arc<InputItem>,
                _arg: &VlcThumbnailerArg,
                _ctx: &PreparserExecContext<'_>,
            ) -> Result<Picture, PreparserStatus> {
                Err(PreparserStatus::Timeout)
            }
        }

        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            timeout: vlc_tick_from_ms(5),
            ..Default::default()
        };
        let preparser = VlcPreparser::new_with_backend(cfg, Arc::new(SlowBackend)).unwrap();

        let (tx, rx) = mpsc::channel();
        let req = preparser
            .new_parse(
                Arc::new(InputItem::new("file:///slow.mkv", "slow.mkv")),
                VLC_PREPARSER_TYPE_PARSE,
                Arc::new(PreparserCallbacks::from_on_ended(move |_, s| {
                    let _ = tx.send(s.clone());
                })),
            )
            .unwrap();

        preparser.submit(&req).unwrap();
        let status = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(status, PreparserStatus::Timeout);
        assert_eq!(req.state(), PreparserReqState::TimedOut);
    }
}
