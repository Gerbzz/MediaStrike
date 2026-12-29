//! Pure-Rust port of `videolan/vlc` `lib/parser.c` (LibVLC parser & thumbnailer API).
//!
//! Upstream source: `lib/parser.c` (~483 LOC) and `include/vlc/libvlc_parser.h`.
//!
//! Provenance: Ported from VideoLAN VLC (`lib/parser.c`), originally licensed under
//! the GNU Lesser General Public License as published by the Free Software Foundation,
//! either version 2.1 of the License, or (at your option) any later version (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// LibVLC time value in microseconds (`libvlc_time_t`).
pub type LibvlcTime = i64;

// ---------------------------------------------------------------------------
// Preparser type & option flags (from `include/vlc_preparser.h`)
// ---------------------------------------------------------------------------

pub const VLC_PREPARSER_TYPE_PARSE: i32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: i32 = 0x02;
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: i32 = 0x04;
pub const VLC_PREPARSER_TYPE_THUMBNAIL: i32 = 0x08;
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: i32 = 0x10;
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: i32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

pub const VLC_PREPARSER_OPTION_INTERACT: i32 = 0x1000;
pub const VLC_PREPARSER_OPTION_SUBITEMS: i32 = 0x2000;

// ---------------------------------------------------------------------------
// LibVLC parse flags (from `include/vlc/libvlc_parser.h`)
// ---------------------------------------------------------------------------

pub const LIBVLC_MEDIA_PARSE: u32 = 0x01;
pub const LIBVLC_MEDIA_FETCH_LOCAL: u32 = 0x02;
pub const LIBVLC_MEDIA_FETCH_NETWORK: u32 = 0x04;
pub const LIBVLC_MEDIA_DO_INTERACT: u32 = 0x08;

/// Parse flags used by [`LibvlcParserRequest`] (`libvlc_media_parse_flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcMediaParseFlag(pub u32);

impl LibvlcMediaParseFlag {
    pub const NONE: Self = Self(0);
    pub const PARSE: Self = Self(LIBVLC_MEDIA_PARSE);
    pub const FETCH_LOCAL: Self = Self(LIBVLC_MEDIA_FETCH_LOCAL);
    pub const FETCH_NETWORK: Self = Self(LIBVLC_MEDIA_FETCH_NETWORK);
    pub const DO_INTERACT: Self = Self(LIBVLC_MEDIA_DO_INTERACT);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for LibvlcMediaParseFlag {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

// ---------------------------------------------------------------------------
// Status & Seek Enums + Compile-Time Parity Assertions
// ---------------------------------------------------------------------------

/// Outcome of a finished parse request (`libvlc_parser_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcParserStatus {
    Failed = 0,
    Timeout = 1,
    Cancelled = 2,
    Done = 3,
}

/// Internal parse state of a media (`libvlc_media_parsed_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum LibvlcMediaParsedStatus {
    #[default]
    None = 0,
    Done = 1,
}

impl LibvlcMediaParsedStatus {
    fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Done,
            _ => Self::None,
        }
    }
}

/// Thumbnailer seek type (`libvlc_thumbnailer_seek_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcThumbnailerSeekType {
    #[default]
    None = 0,
    Time = 1,
    Pos = 2,
}

/// Core preparser thumbnailer seek type (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekType {
    #[default]
    None = 0,
    Time = 1,
    Pos = 2,
}

/// Thumbnailer seek speed (`libvlc_thumbnailer_seek_speed_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcThumbnailerSeekSpeed {
    #[default]
    Precise = 0,
    Fast = 1,
}

/// Core preparser thumbnailer seek speed (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekSpeed {
    #[default]
    Precise = 0,
    Fast = 1,
}

// Mirror C static_asserts in `lib/parser.c` lines 40-47.
const _: () = {
    assert!(VlcThumbnailerSeekType::None as i32 == LibvlcThumbnailerSeekType::None as i32);
    assert!(VlcThumbnailerSeekType::Time as i32 == LibvlcThumbnailerSeekType::Time as i32);
    assert!(VlcThumbnailerSeekType::Pos as i32 == LibvlcThumbnailerSeekType::Pos as i32);
    assert!(VlcThumbnailerSeekSpeed::Precise as i32 == LibvlcThumbnailerSeekSpeed::Precise as i32);
    assert!(VlcThumbnailerSeekSpeed::Fast as i32 == LibvlcThumbnailerSeekSpeed::Fast as i32);
};

/// Picture format (`libvlc_picture_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcPictureType {
    #[default]
    Argb = 0,
    Png = 1,
    Jpg = 2,
    WebP = 3,
    Rgba = 4,
}

/// Standard VLC preparser completion status codes mapped in `vlc_preparser_ended`.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = i32::MIN;
pub const VLC_ETIMEOUT: i32 = -110;
pub const VLC_EINTR: i32 = -4;

/// Typed completion status for core preparser callbacks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserEndStatus {
    Success,
    GenericError,
    Timeout,
    Cancelled,
}

impl PreparserEndStatus {
    /// Convert a raw VLC status integer (`VLC_SUCCESS`, `VLC_EGENERIC`, `VLC_ETIMEOUT`, `-EINTR`).
    pub fn from_raw(status: i32) -> VlcResult<Self> {
        match status {
            VLC_SUCCESS => Ok(Self::Success),
            VLC_EGENERIC => Ok(Self::GenericError),
            VLC_ETIMEOUT => Ok(Self::Timeout),
            VLC_EINTR => Ok(Self::Cancelled),
            other => Err(VlcError::InvalidArg(format!(
                "unexpected preparser status code: {other}"
            ))),
        }
    }

    /// Map preparser status to [`LibvlcParserStatus`] (matching `vlc_preparser_ended`).
    pub const fn to_parser_status(self) -> LibvlcParserStatus {
        match self {
            Self::GenericError => LibvlcParserStatus::Failed,
            Self::Timeout => LibvlcParserStatus::Timeout,
            Self::Cancelled => LibvlcParserStatus::Cancelled,
            Self::Success => LibvlcParserStatus::Done,
        }
    }
}

/// Convert `libvlc_time_t` (microseconds) to `VlcTick` (microseconds).
pub const fn vlc_tick_from_libvlc_time(time_us: LibvlcTime) -> VlcTick {
    time_us * (CLOCK_FREQ / 1_000_000)
}

/// Convert `VlcTick` (microseconds) to `libvlc_time_t` (microseconds).
pub const fn libvlc_time_from_vlc_tick(tick: VlcTick) -> LibvlcTime {
    tick / (CLOCK_FREQ / 1_000_000)
}

// ---------------------------------------------------------------------------
// Supporting Media, Picture, and Instance Models
// ---------------------------------------------------------------------------

/// Input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Raw decoded picture frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub date: VlcTick,
    pub data: Vec<u8>,
}

/// LibVLC picture wrapper (`libvlc_picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcPicture {
    pub picture_type: LibvlcPictureType,
    pub width: u32,
    pub height: u32,
    pub crop: bool,
    pub time: LibvlcTime,
    pub data: Vec<u8>,
}

impl LibvlcPicture {
    /// Construct a `LibvlcPicture` from a raw `Picture` (`libvlc_picture_new`).
    pub fn from_picture(
        picture: &Picture,
        picture_type: LibvlcPictureType,
        req_width: u32,
        req_height: u32,
        crop: bool,
    ) -> Self {
        let (width, height) = match (req_width, req_height) {
            (0, 0) => (picture.width, picture.height),
            (w, 0) if picture.height > 0 && picture.width > 0 => {
                let scaled_h = (u64::from(w) * u64::from(picture.height) / u64::from(picture.width))
                    .max(1) as u32;
                (w, scaled_h)
            }
            (0, h) if picture.width > 0 && picture.height > 0 => {
                let scaled_w = (u64::from(h) * u64::from(picture.width) / u64::from(picture.height))
                    .max(1) as u32;
                (scaled_w, h)
            }
            (w, h) => (w, h),
        };

        Self {
            picture_type,
            width,
            height,
            crop,
            time: libvlc_time_from_vlc_tick(picture.date),
            data: picture.data.clone(),
        }
    }

    /// Construct an image attachment picture if its MIME type is a supported image format.
    pub fn from_attachment(att: &InputAttachment) -> Option<Self> {
        let picture_type = match att.mime.to_ascii_lowercase().as_str() {
            "image/png" => LibvlcPictureType::Png,
            "image/jpeg" | "image/jpg" => LibvlcPictureType::Jpg,
            "image/webp" => LibvlcPictureType::WebP,
            _ => return None,
        };
        if att.data.is_empty() {
            return None;
        }
        Some(Self {
            picture_type,
            width: 0,
            height: 0,
            crop: false,
            time: 0,
            data: att.data.clone(),
        })
    }
}

/// Picture list (`libvlc_picture_list_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcPictureList {
    items: Vec<Arc<LibvlcPicture>>,
}

impl LibvlcPictureList {
    /// Build a picture list from attachments (`libvlc_picture_list_from_attachments`).
    pub fn from_attachments(attachments: &[InputAttachment]) -> Self {
        let items = attachments
            .iter()
            .filter_map(LibvlcPicture::from_attachment)
            .map(Arc::new)
            .collect();
        Self { items }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn at(&self, index: usize) -> Option<&Arc<LibvlcPicture>> {
        self.items.get(index)
    }
}

/// Input item subtree node (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemNode {
    pub item_id: u64,
    pub uri: String,
    pub name: String,
    pub children: Vec<InputItemNode>,
}

/// Underlying core input item (`input_item_t`).
#[derive(Debug)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: Mutex<VlcMeta>,
}

impl InputItem {
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: Mutex::new(VlcMeta::new()),
        }
    }
}

/// LibVLC media descriptor (`libvlc_media_t`).
#[derive(Debug)]
pub struct LibvlcMedia {
    pub input_item: Arc<InputItem>,
    pub subitems: Mutex<Vec<InputItemNode>>,
    parsed_status: AtomicU8,
}

impl LibvlcMedia {
    pub fn new(input_item: Arc<InputItem>) -> Arc<Self> {
        Arc::new(Self {
            input_item,
            subitems: Mutex::new(Vec::new()),
            parsed_status: AtomicU8::new(LibvlcMediaParsedStatus::None as u8),
        })
    }

    pub fn add_subtree(&self, node: InputItemNode) {
        if let Ok(mut guard) = self.subitems.lock() {
            guard.push(node);
        }
    }

    pub fn set_parsed_status(&self, status: LibvlcMediaParsedStatus) {
        self.parsed_status.store(status as u8, Ordering::SeqCst);
    }

    pub fn parsed_status(&self) -> LibvlcMediaParsedStatus {
        LibvlcMediaParsedStatus::from_u8(self.parsed_status.load(Ordering::SeqCst))
    }

    pub fn is_parsed(&self) -> bool {
        self.parsed_status() == LibvlcMediaParsedStatus::Done
    }
}

/// LibVLC instance (`libvlc_instance_t`) holding configuration variables.
#[derive(Debug, Default)]
pub struct LibvlcInstance {
    variables: Mutex<HashMap<String, VlcValue>>,
}

impl LibvlcInstance {
    pub fn new() -> Arc<Self> {
        let mut vars = HashMap::new();
        // Default preparse-timeout in milliseconds (matches VLC default 5000 ms).
        vars.insert("preparse-timeout".to_string(), VlcValue::Int(5000));
        Arc::new(Self {
            variables: Mutex::new(vars),
        })
    }

    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) {
        if let Ok(mut guard) = self.variables.lock() {
            guard.insert(name.into(), value);
        }
    }

    /// Equivalent to `var_InheritInteger(inst->p_libvlc_int, name)`.
    pub fn inherit_integer(&self, name: &str) -> i64 {
        if let Ok(guard) = self.variables.lock() {
            if let Some(VlcValue::Int(v)) = guard.get(name) {
                return *v;
            }
        }
        0
    }
}

// ---------------------------------------------------------------------------
// Preparser Core Configuration & Request State Machine (`vlc_preparser_*`)
// ---------------------------------------------------------------------------

/// Core preparser seek parameters (`vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcThumbnailerSeek {
    pub seek_type: VlcThumbnailerSeekType,
    pub time: VlcTick,
    pub pos: f64,
    pub speed: VlcThumbnailerSeekSpeed,
}

impl Default for VlcThumbnailerSeek {
    fn default() -> Self {
        Self {
            seek_type: VlcThumbnailerSeekType::None,
            time: VLC_TICK_INVALID,
            pos: 0.0,
            speed: VlcThumbnailerSeekSpeed::Precise,
        }
    }
}

/// Core thumbnailer argument (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    pub hw_dec: bool,
}

/// Core preparser configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPreparserCfg {
    pub types: i32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

/// Request lifecycle state in `vlc_preparser_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PreparserReqState {
    Idle,
    Queued,
    Completed,
    Cancelled,
}

/// Internal request payload kind.
#[derive(Debug, Clone)]
pub enum PreparserReqKind {
    Parse { type_options: i32 },
    Thumbnail { arg: VlcThumbnailerArg },
}

/// Core preparser request handle (`vlc_preparser_req`).
pub struct VlcPreparserReq {
    pub id: u64,
    pub item: Arc<InputItem>,
    pub kind: PreparserReqKind,
    state: Mutex<PreparserReqState>,
    on_ended_parse: Option<Box<dyn Fn(&Arc<VlcPreparserReq>, PreparserEndStatus) + Send + Sync>>,
    on_subtree: Option<Box<dyn Fn(&Arc<VlcPreparserReq>, InputItemNode) + Send + Sync>>,
    on_attachments: Option<Box<dyn Fn(&Arc<VlcPreparserReq>, &[InputAttachment]) + Send + Sync>>,
    on_ended_thumb:
        Option<Box<dyn Fn(&Arc<VlcPreparserReq>, PreparserEndStatus, Option<Picture>) + Send + Sync>>,
}

impl VlcPreparserReq {
    pub fn item(&self) -> &Arc<InputItem> {
        &self.item
    }

    pub fn state(&self) -> PreparserReqState {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Pure-Rust core preparser (`vlc_preparser_t`).
pub struct VlcPreparser {
    pub cfg: VlcPreparserCfg,
    next_req_id: AtomicUsize,
    destroyed: AtomicBool,
    requests: Mutex<Vec<Arc<VlcPreparserReq>>>,
}

impl VlcPreparser {
    /// Create a new core preparser (`vlc_preparser_New`).
    pub fn new(cfg: VlcPreparserCfg) -> Arc<Self> {
        Arc::new(Self {
            cfg,
            next_req_id: AtomicUsize::new(1),
            destroyed: AtomicBool::new(false),
            requests: Mutex::new(Vec::new()),
        })
    }

    /// Create a parse request (`vlc_preparser_req_NewParse`).
    pub fn new_parse_req(
        &self,
        item: Arc<InputItem>,
        type_options: i32,
        on_ended: impl Fn(&Arc<VlcPreparserReq>, PreparserEndStatus) + Send + Sync + 'static,
        on_subtree: impl Fn(&Arc<VlcPreparserReq>, InputItemNode) + Send + Sync + 'static,
        on_attachments: impl Fn(&Arc<VlcPreparserReq>, &[InputAttachment]) + Send + Sync + 'static,
    ) -> Option<Arc<VlcPreparserReq>> {
        if self.destroyed.load(Ordering::SeqCst) {
            return None;
        }
        // Selected types must be permitted by cfg.types.
        let requested_types = type_options & 0x1f;
        if requested_types != 0 && (requested_types & self.cfg.types) != requested_types {
            return None;
        }
        let id = self.next_req_id.fetch_add(1, Ordering::Relaxed) as u64;
        Some(Arc::new(VlcPreparserReq {
            id,
            item,
            kind: PreparserReqKind::Parse { type_options },
            state: Mutex::new(PreparserReqState::Idle),
            on_ended_parse: Some(Box::new(on_ended)),
            on_subtree: Some(Box::new(on_subtree)),
            on_attachments: Some(Box::new(on_attachments)),
            on_ended_thumb: None,
        }))
    }

    /// Create a thumbnail request (`vlc_preparser_req_NewThumbnail`).
    pub fn new_thumbnail_req(
        &self,
        item: Arc<InputItem>,
        arg: VlcThumbnailerArg,
        on_ended: impl Fn(&Arc<VlcPreparserReq>, PreparserEndStatus, Option<Picture>)
        + Send
        + Sync
        + 'static,
    ) -> Option<Arc<VlcPreparserReq>> {
        if self.destroyed.load(Ordering::SeqCst) {
            return None;
        }
        if (self.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL) == 0 {
            return None;
        }
        let id = self.next_req_id.fetch_add(1, Ordering::Relaxed) as u64;
        Some(Arc::new(VlcPreparserReq {
            id,
            item,
            kind: PreparserReqKind::Thumbnail { arg },
            state: Mutex::new(PreparserReqState::Idle),
            on_ended_parse: None,
            on_subtree: None,
            on_attachments: None,
            on_ended_thumb: Some(Box::new(on_ended)),
        }))
    }

    /// Submit a preparser request (`vlc_preparser_Submit`).
    pub fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
        if self.destroyed.load(Ordering::SeqCst) {
            return Err(VlcError::Generic("preparser destroyed".to_string()));
        }
        {
            let mut state = req.state.lock().unwrap_or_else(|e| e.into_inner());
            if *state != PreparserReqState::Idle {
                return Err(VlcError::InvalidArg(
                    "request already submitted or terminated".to_string(),
                ));
            }
            *state = PreparserReqState::Queued;
        }
        let mut queue = self.requests.lock().unwrap_or_else(|e| e.into_inner());
        queue.push(Arc::clone(req));
        Ok(())
    }

    /// Emit a subtree event for a queued parse request.
    pub fn notify_subtree(&self, req: &Arc<VlcPreparserReq>, node: InputItemNode) {
        if req.state() != PreparserReqState::Queued {
            return;
        }
        if let Some(cb) = &req.on_subtree {
            cb(req, node);
        }
    }

    /// Emit an attachments event for a queued parse request.
    pub fn notify_attachments(&self, req: &Arc<VlcPreparserReq>, attachments: &[InputAttachment]) {
        if req.state() != PreparserReqState::Queued {
            return;
        }
        if let Some(cb) = &req.on_attachments {
            cb(req, attachments);
        }
    }

    /// Complete a queued parse request with a terminal status.
    pub fn complete_parse(&self, req: &Arc<VlcPreparserReq>, status: PreparserEndStatus) -> bool {
        {
            let mut state = req.state.lock().unwrap_or_else(|e| e.into_inner());
            if *state != PreparserReqState::Queued {
                return false;
            }
            *state = match status {
                PreparserEndStatus::Cancelled => PreparserReqState::Cancelled,
                _ => PreparserReqState::Completed,
            };
        }
        self.remove_from_queue(req.id);
        if let Some(cb) = &req.on_ended_parse {
            cb(req, status);
        }
        true
    }

    /// Complete a queued thumbnail request with an optional generated picture.
    pub fn complete_thumbnail(
        &self,
        req: &Arc<VlcPreparserReq>,
        status: PreparserEndStatus,
        thumbnail: Option<Picture>,
    ) -> bool {
        {
            let mut state = req.state.lock().unwrap_or_else(|e| e.into_inner());
            if *state != PreparserReqState::Queued {
                return false;
            }
            *state = match status {
                PreparserEndStatus::Cancelled => PreparserReqState::Cancelled,
                _ => PreparserReqState::Completed,
            };
        }
        self.remove_from_queue(req.id);
        if let Some(cb) = &req.on_ended_thumb {
            cb(req, status, thumbnail);
        }
        true
    }

    /// Cancel a specific request, or all queued requests when `req` is `None` (`vlc_preparser_Cancel`).
    pub fn cancel(&self, req: Option<&Arc<VlcPreparserReq>>) -> usize {
        let to_cancel: Vec<Arc<VlcPreparserReq>> = match req {
            Some(target) => {
                let mut state = target.state.lock().unwrap_or_else(|e| e.into_inner());
                if *state != PreparserReqState::Queued {
                    return 0;
                }
                *state = PreparserReqState::Cancelled;
                drop(state);
                self.remove_from_queue(target.id);
                vec![Arc::clone(target)]
            }
            None => {
                let mut queue = self.requests.lock().unwrap_or_else(|e| e.into_inner());
                let drained: Vec<Arc<VlcPreparserReq>> = queue.drain(..).collect();
                drop(queue);
                let mut active = Vec::with_capacity(drained.len());
                for r in drained {
                    let was_queued = {
                        let mut state = r.state.lock().unwrap_or_else(|e| e.into_inner());
                        if *state == PreparserReqState::Queued {
                            *state = PreparserReqState::Cancelled;
                            true
                        } else {
                            false
                        }
                    };
                    if was_queued {
                        active.push(r);
                    }
                }
                active
            }
        };

        let count = to_cancel.len();
        for r in to_cancel {
            if let Some(cb) = &r.on_ended_parse {
                cb(&r, PreparserEndStatus::Cancelled);
            }
            if let Some(cb) = &r.on_ended_thumb {
                cb(&r, PreparserEndStatus::Cancelled, None);
            }
        }
        count
    }

    /// Destroy the preparser and cancel any remaining queued requests (`vlc_preparser_Delete`).
    pub fn delete(&self) {
        self.destroyed.store(true, Ordering::SeqCst);
        let _ = self.cancel(None);
    }

    fn remove_from_queue(&self, id: u64) {
        let mut queue = self.requests.lock().unwrap_or_else(|e| e.into_inner());
        queue.retain(|r| r.id != id);
    }
}

// ---------------------------------------------------------------------------
// Public LibVLC Parser API Structs & Callbacks (from `libvlc_parser.h` / `lib/parser.c`)
// ---------------------------------------------------------------------------

/// Configuration for creating a parser (`struct libvlc_parser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcParserCfg {
    pub version: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    /// Timeout in microseconds, `0` for no limits, or `-1` to inherit `preparse-timeout`.
    pub timeout: LibvlcTime,
}

impl Default for LibvlcParserCfg {
    fn default() -> Self {
        Self {
            version: 0,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: -1,
        }
    }
}

/// Request parameters for parsing a media item (`libvlc_parser_request_t`).
#[derive(Debug, Clone)]
pub struct LibvlcParserRequest {
    pub version: u32,
    pub media: Arc<LibvlcMedia>,
    pub parse_flags: LibvlcMediaParseFlag,
}

impl LibvlcParserRequest {
    pub fn new(media: Arc<LibvlcMedia>, parse_flags: LibvlcMediaParseFlag) -> Self {
        Self {
            version: 0,
            media,
            parse_flags,
        }
    }
}

/// Thumbnailer seek value (`libvlc_thumbnailer_seek_value_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum LibvlcThumbnailerSeekValue {
    Time(LibvlcTime),
    Pos(f64),
}

impl Default for LibvlcThumbnailerSeekValue {
    fn default() -> Self {
        Self::Time(0)
    }
}

/// Thumbnailer seek parameters (`libvlc_thumbnailer_request_t::seek`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcThumbnailerSeekParam {
    pub seek_type: LibvlcThumbnailerSeekType,
    pub value: LibvlcThumbnailerSeekValue,
    pub speed: LibvlcThumbnailerSeekSpeed,
}

/// Request parameters for generating a thumbnail (`libvlc_thumbnailer_request_t`).
#[derive(Debug, Clone)]
pub struct LibvlcThumbnailerRequest {
    pub version: u32,
    pub media: Arc<LibvlcMedia>,
    pub width: u32,
    pub height: u32,
    pub crop: bool,
    pub picture_type: LibvlcPictureType,
    pub seek: LibvlcThumbnailerSeekParam,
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
            seek: LibvlcThumbnailerSeekParam::default(),
            hw_dec: false,
        }
    }
}

/// Callbacks for media parsing (`struct libvlc_parser_cbs`).
pub trait LibvlcParserCallbacks: Send + Sync {
    fn version(&self) -> u32 {
        0
    }

    fn on_parsed(&self, task: &Arc<LibvlcParserTask>, status: LibvlcParserStatus);

    fn on_attachments_added(&self, _task: &Arc<LibvlcParserTask>, _list: &LibvlcPictureList) {}
}

/// Callbacks for thumbnail generation (`struct libvlc_thumbnailer_cbs`).
pub trait LibvlcThumbnailerCallbacks: Send + Sync {
    fn version(&self) -> u32 {
        0
    }

    fn on_ended(&self, task: &Arc<LibvlcParserTask>, picture: Option<Arc<LibvlcPicture>>);
}

#[derive(Clone)]
enum TaskCallbacks {
    Parser(Arc<dyn LibvlcParserCallbacks>),
    Thumbnailer(Arc<dyn LibvlcThumbnailerCallbacks>),
}

/// Opaque parser task handle (`struct libvlc_parser_task`).
pub struct LibvlcParserTask {
    instance: Option<Arc<LibvlcInstance>>,
    media: Arc<LibvlcMedia>,
    width: u32,
    height: u32,
    crop: bool,
    picture_type: LibvlcPictureType,
    cbs: TaskCallbacks,
    preparser_req: Mutex<Option<Arc<VlcPreparserReq>>>,
    /// Holds a strong self-reference while submitted so the task remains alive
    /// until its completion callback runs, matching C `libvlc_parser_task_retain`.
    in_flight_ref: Mutex<Option<Arc<LibvlcParserTask>>>,
    /// Tracks explicit `retain` / `release` calls matching `vlc_atomic_rc_t` semantics.
    rc: AtomicUsize,
}

impl LibvlcParserTask {
    fn new_internal(
        media: Arc<LibvlcMedia>,
        thumbnailer_req: Option<&LibvlcThumbnailerRequest>,
        cbs: TaskCallbacks,
    ) -> Arc<Self> {
        let (width, height, crop, picture_type) = match thumbnailer_req {
            Some(r) => (r.width, r.height, r.crop, r.picture_type),
            None => (0, 0, false, LibvlcPictureType::Argb),
        };

        Arc::new(Self {
            instance: None,
            media,
            width,
            height,
            crop,
            picture_type,
            cbs,
            preparser_req: Mutex::new(None),
            in_flight_ref: Mutex::new(None),
            rc: AtomicUsize::new(1),
        })
    }

    fn new_with_instance(
        instance: Arc<LibvlcInstance>,
        media: Arc<LibvlcMedia>,
        thumbnailer_req: &LibvlcThumbnailerRequest,
        cbs: TaskCallbacks,
    ) -> Arc<Self> {
        Arc::new(Self {
            instance: Some(instance),
            media,
            width: thumbnailer_req.width,
            height: thumbnailer_req.height,
            crop: thumbnailer_req.crop,
            picture_type: thumbnailer_req.picture_type,
            cbs,
            preparser_req: Mutex::new(None),
            in_flight_ref: Mutex::new(None),
            rc: AtomicUsize::new(1),
        })
    }

    pub fn ref_count(&self) -> usize {
        self.rc.load(Ordering::Acquire)
    }

    pub fn preparser_req(&self) -> Option<Arc<VlcPreparserReq>> {
        self.preparser_req
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn instance(&self) -> Option<&Arc<LibvlcInstance>> {
        self.instance.as_ref()
    }
}

/// LibVLC parser instance (`struct libvlc_parser_t`).
pub struct LibvlcParser {
    libvlc: Arc<LibvlcInstance>,
    preparser: Arc<VlcPreparser>,
}

impl LibvlcParser {
    pub fn preparser(&self) -> &Arc<VlcPreparser> {
        &self.preparser
    }

    pub fn libvlc(&self) -> &Arc<LibvlcInstance> {
        &self.libvlc
    }
}

impl Drop for LibvlcParser {
    fn drop(&mut self) {
        self.preparser.delete();
    }
}

// ---------------------------------------------------------------------------
// Ported Functions from `lib/parser.c`
// ---------------------------------------------------------------------------

/// Calculate a combination of `VLC_PREPARSER_TYPE_*` and `VLC_PREPARSER_OPTION_*` flags
/// from [`LibvlcMediaParseFlag`]. Returns `None` (`-1` in C) to skip parsing.
pub fn get_parser_type_options(parse_flag: LibvlcMediaParseFlag) -> Option<i32> {
    let mut parse_scope: i32 = 0;
    let mut do_parse = false;
    let mut do_fetch = false;

    if parse_flag.contains(LibvlcMediaParseFlag::PARSE) {
        do_parse = true;
        parse_scope |= VLC_PREPARSER_TYPE_PARSE;
    }

    if parse_flag.contains(LibvlcMediaParseFlag::FETCH_LOCAL) {
        do_fetch = true;
        parse_scope |= VLC_PREPARSER_TYPE_FETCHMETA_LOCAL;
    }

    if parse_flag.contains(LibvlcMediaParseFlag::FETCH_NETWORK) {
        do_fetch = true;
        parse_scope |= VLC_PREPARSER_TYPE_FETCHMETA_NET;
    }

    if !do_parse && !do_fetch {
        return None;
    }

    if parse_flag.contains(LibvlcMediaParseFlag::DO_INTERACT) {
        parse_scope |= VLC_PREPARSER_OPTION_INTERACT;
    }

    parse_scope |= VLC_PREPARSER_OPTION_SUBITEMS;

    Some(parse_scope)
}

/// Retain a reference to the parser task (`libvlc_parser_task_retain`).
pub fn libvlc_parser_task_retain(task: &Arc<LibvlcParserTask>) -> Arc<LibvlcParserTask> {
    let prev = task.rc.fetch_add(1, Ordering::Relaxed);
    assert!(prev > 0, "cannot retain a released parser task");
    Arc::clone(task)
}

/// Release a reference to the parser task (`libvlc_parser_task_release`).
///
/// Returns `true` if the reference count dropped to zero (matching `vlc_atomic_rc_dec`).
pub fn libvlc_parser_task_release(task: &Arc<LibvlcParserTask>) -> bool {
    let prev = task.rc.fetch_sub(1, Ordering::Release);
    assert!(prev > 0, "double release on parser task");
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        return true;
    }
    false
}

/// Fetch the media associated with the task handle (`libvlc_parser_task_get_media`).
pub fn libvlc_parser_task_get_media(task: &Arc<LibvlcParserTask>) -> &Arc<LibvlcMedia> {
    &task.media
}

/// Create a parser (`libvlc_parser_new`).
pub fn libvlc_parser_new(
    inst: &Arc<LibvlcInstance>,
    cfg: &LibvlcParserCfg,
) -> VlcResult<LibvlcParser> {
    if cfg.version > 0 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported libvlc_parser_cfg version: {}",
            cfg.version
        )));
    }

    let timeout: LibvlcTime = if cfg.timeout == -1 {
        // "preparse-timeout" is in ms; libvlc_time_t is in us
        inst.inherit_integer("preparse-timeout").saturating_mul(1000)
    } else {
        cfg.timeout
    };

    let preparser_cfg = VlcPreparserCfg {
        types: VLC_PREPARSER_TYPE_PARSE
            | VLC_PREPARSER_TYPE_FETCHMETA_ALL
            | VLC_PREPARSER_TYPE_THUMBNAIL,
        max_parser_threads: cfg.max_parser_threads,
        max_thumbnailer_threads: cfg.max_thumbnailer_threads,
        timeout: vlc_tick_from_libvlc_time(timeout),
        external_process: false,
    };

    let preparser = VlcPreparser::new(preparser_cfg);
    Ok(LibvlcParser {
        libvlc: Arc::clone(inst),
        preparser,
    })
}

/// Destroy a parser (`libvlc_parser_destroy`).
///
/// Cancels all pending/running tasks and destroys the underlying preparser.
pub fn libvlc_parser_destroy(parser: LibvlcParser) {
    parser.preparser.delete();
    drop(parser);
}

/// Handler mirroring `vlc_preparser_subtree_added`.
fn handle_preparser_subtree_added(
    task: &Arc<LibvlcParserTask>,
    req: &Arc<VlcPreparserReq>,
    node: InputItemNode,
) {
    assert_eq!(task.media.input_item.id, req.item().id);
    task.media.add_subtree(node);
}

/// Handler mirroring `vlc_preparser_ended`.
fn handle_preparser_ended(
    task: &Arc<LibvlcParserTask>,
    req: &Arc<VlcPreparserReq>,
    status: PreparserEndStatus,
) {
    assert_eq!(task.media.input_item.id, req.item().id);

    let parser_status = status.to_parser_status();

    // The media only tracks whether it ended up parsed; the detailed outcome is
    // reported to the caller through parser_status below.
    let parsed_state = if parser_status == LibvlcParserStatus::Done {
        LibvlcMediaParsedStatus::Done
    } else {
        LibvlcMediaParsedStatus::None
    };
    task.media.set_parsed_status(parsed_state);

    if let TaskCallbacks::Parser(cbs) = &task.cbs {
        cbs.on_parsed(task, parser_status);
    }

    let _in_flight = task
        .in_flight_ref
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    libvlc_parser_task_release(task);
}

/// Handler mirroring `vlc_preparser_attachments_added`.
fn handle_preparser_attachments_added(
    task: &Arc<LibvlcParserTask>,
    req: &Arc<VlcPreparserReq>,
    attachments: &[InputAttachment],
) {
    assert_eq!(task.media.input_item.id, req.item().id);

    let TaskCallbacks::Parser(cbs) = &task.cbs else {
        return;
    };

    let list = LibvlcPictureList::from_attachments(attachments);
    if list.count() == 0 {
        return;
    }

    cbs.on_attachments_added(task, &list);
}

/// Handler mirroring `vlc_thumbnailer_ended`.
fn handle_thumbnailer_ended(
    task: &Arc<LibvlcParserTask>,
    req: &Arc<VlcPreparserReq>,
    _status: PreparserEndStatus,
    thumbnail: Option<Picture>,
) {
    assert_eq!(task.media.input_item.id, req.item().id);

    let pic = thumbnail.as_ref().map(|thumb| {
        Arc::new(LibvlcPicture::from_picture(
            thumb,
            task.picture_type,
            task.width,
            task.height,
            task.crop,
        ))
    });

    if let TaskCallbacks::Thumbnailer(cbs) = &task.cbs {
        cbs.on_ended(task, pic);
    }

    let _in_flight = task
        .in_flight_ref
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    libvlc_parser_task_release(task);
}

/// Create a media parsing task (`libvlc_parser_task_new_parse`).
pub fn libvlc_parser_task_new_parse(
    parser: &LibvlcParser,
    req: &LibvlcParserRequest,
    cbs: Arc<dyn LibvlcParserCallbacks>,
) -> VlcResult<Option<Arc<LibvlcParserTask>>> {
    if req.version > 0 || cbs.version() > 0 {
        return Err(VlcError::InvalidArg(
            "unsupported request or callback version".to_string(),
        ));
    }

    let type_options = if req.parse_flags.bits() != 0 {
        match get_parser_type_options(req.parse_flags) {
            Some(opts) => opts,
            None => return Ok(None),
        }
    } else {
        VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS
    };

    let task = LibvlcParserTask::new_internal(
        Arc::clone(&req.media),
        None,
        TaskCallbacks::Parser(cbs),
    );

    let task_for_end = Arc::downgrade(&task);
    let task_for_sub = Arc::downgrade(&task);
    let task_for_att = Arc::downgrade(&task);

    // Keep strong references inside the preparser callbacks for the submitted lifetime,
    // initialized cleanly via Weak upgrade (preventing reference cycles before submit).
    let preparser_req = parser.preparser.new_parse_req(
        Arc::clone(&req.media.input_item),
        type_options,
        move |preq, status| {
            if let Some(t) = task_for_end.upgrade() {
                handle_preparser_ended(&t, preq, status);
            }
        },
        move |preq, node| {
            if let Some(t) = task_for_sub.upgrade() {
                handle_preparser_subtree_added(&t, preq, node);
            }
        },
        move |preq, attachments| {
            if let Some(t) = task_for_att.upgrade() {
                handle_preparser_attachments_added(&t, preq, attachments);
            }
        },
    );

    let Some(preparser_req) = preparser_req else {
        return Ok(None);
    };

    *task
        .preparser_req
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(preparser_req);

    Ok(Some(task))
}

/// Create a thumbnail generation task (`libvlc_parser_task_new_thumbnail`).
pub fn libvlc_parser_task_new_thumbnail(
    parser: &LibvlcParser,
    req: &LibvlcThumbnailerRequest,
    cbs: Arc<dyn LibvlcThumbnailerCallbacks>,
) -> VlcResult<Option<Arc<LibvlcParserTask>>> {
    if req.version > 0 || cbs.version() > 0 {
        return Err(VlcError::InvalidArg(
            "unsupported thumbnailer request or callback version".to_string(),
        ));
    }

    let task = LibvlcParserTask::new_with_instance(
        Arc::clone(&parser.libvlc),
        Arc::clone(&req.media),
        req,
        TaskCallbacks::Thumbnailer(cbs),
    );

    let mut thumb_arg = VlcThumbnailerArg {
        hw_dec: req.hw_dec,
        seek: VlcThumbnailerSeek::default(),
    };

    match req.seek.seek_type {
        LibvlcThumbnailerSeekType::Time => {
            thumb_arg.seek.seek_type = VlcThumbnailerSeekType::Time;
            if let LibvlcThumbnailerSeekValue::Time(t) = req.seek.value {
                thumb_arg.seek.time = vlc_tick_from_libvlc_time(t);
            }
        }
        LibvlcThumbnailerSeekType::Pos => {
            thumb_arg.seek.seek_type = VlcThumbnailerSeekType::Pos;
            if let LibvlcThumbnailerSeekValue::Pos(p) = req.seek.value {
                thumb_arg.seek.pos = p;
            }
        }
        LibvlcThumbnailerSeekType::None => {
            thumb_arg.seek.seek_type = VlcThumbnailerSeekType::None;
        }
    }

    thumb_arg.seek.speed = if req.seek.speed == LibvlcThumbnailerSeekSpeed::Fast {
        VlcThumbnailerSeekSpeed::Fast
    } else {
        VlcThumbnailerSeekSpeed::Precise
    };

    let task_for_end = Arc::downgrade(&task);
    let preparser_req = parser.preparser.new_thumbnail_req(
        Arc::clone(&req.media.input_item),
        thumb_arg,
        move |preq, status, picture| {
            if let Some(t) = task_for_end.upgrade() {
                handle_thumbnailer_ended(&t, preq, status, picture);
            }
        },
    );

    let Some(preparser_req) = preparser_req else {
        return Ok(None);
    };

    *task
        .preparser_req
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(preparser_req);

    Ok(Some(task))
}

/// Start a task created by [`libvlc_parser_task_new_parse`] or
/// [`libvlc_parser_task_new_thumbnail`] (`libvlc_parser_submit`).
pub fn libvlc_parser_submit(
    parser: &LibvlcParser,
    task: &Arc<LibvlcParserTask>,
) -> VlcResult<()> {
    let preq = task
        .preparser_req()
        .ok_or_else(|| VlcError::InvalidArg("task missing preparser request".to_string()))?;

    let retained = libvlc_parser_task_retain(task);
    *task
        .in_flight_ref
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(retained);

    if let Err(err) = parser.preparser.submit(&preq) {
        let _in_flight = task
            .in_flight_ref
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        libvlc_parser_task_release(task);
        return Err(err);
    }

    Ok(())
}

/// Cancel a parser request, or all queued requests when `task` is `None`
/// (`libvlc_parser_cancel_request`).
pub fn libvlc_parser_cancel_request(
    parser: &LibvlcParser,
    task: Option<&Arc<LibvlcParserTask>>,
) -> usize {
    match task {
        None => parser.preparser.cancel(None),
        Some(t) => match t.preparser_req() {
            Some(preq) => parser.preparser.cancel(Some(&preq)),
            None => 0,
        },
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct TestParserCbs {
        statuses: Mutex<Vec<LibvlcParserStatus>>,
        attachment_counts: Mutex<Vec<usize>>,
    }

    impl TestParserCbs {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                statuses: Mutex::new(Vec::new()),
                attachment_counts: Mutex::new(Vec::new()),
            })
        }
    }

    impl LibvlcParserCallbacks for TestParserCbs {
        fn on_parsed(&self, _task: &Arc<LibvlcParserTask>, status: LibvlcParserStatus) {
            self.statuses.lock().unwrap().push(status);
        }

        fn on_attachments_added(&self, _task: &Arc<LibvlcParserTask>, list: &LibvlcPictureList) {
            self.attachment_counts.lock().unwrap().push(list.count());
        }
    }

    struct TestThumbCbs {
        results: Mutex<Vec<Option<Arc<LibvlcPicture>>>>,
    }

    impl TestThumbCbs {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                results: Mutex::new(Vec::new()),
            })
        }
    }

    impl LibvlcThumbnailerCallbacks for TestThumbCbs {
        fn on_ended(&self, _task: &Arc<LibvlcParserTask>, picture: Option<Arc<LibvlcPicture>>) {
            self.results.lock().unwrap().push(picture);
        }
    }

    #[test]
    fn test_get_parser_type_options_mapping() {
        assert_eq!(get_parser_type_options(LibvlcMediaParseFlag::NONE), None);
        assert_eq!(
            get_parser_type_options(LibvlcMediaParseFlag::DO_INTERACT),
            None
        );

        let parse_only = get_parser_type_options(LibvlcMediaParseFlag::PARSE).unwrap();
        assert_eq!(
            parse_only,
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS
        );

        let combined = get_parser_type_options(
            LibvlcMediaParseFlag::PARSE
                | LibvlcMediaParseFlag::FETCH_LOCAL
                | LibvlcMediaParseFlag::FETCH_NETWORK
                | LibvlcMediaParseFlag::DO_INTERACT,
        )
        .unwrap();
        assert_eq!(
            combined,
            VLC_PREPARSER_TYPE_PARSE
                | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
                | VLC_PREPARSER_TYPE_FETCHMETA_NET
                | VLC_PREPARSER_OPTION_INTERACT
                | VLC_PREPARSER_OPTION_SUBITEMS
        );
    }

    #[test]
    fn test_parser_new_timeout_inheritance_and_explicit() {
        let inst = LibvlcInstance::new();
        inst.set_var("preparse-timeout", VlcValue::Int(2500));

        let cfg_inherit = LibvlcParserCfg {
            version: 0,
            max_parser_threads: 2,
            max_thumbnailer_threads: 1,
            timeout: -1,
        };
        let parser = libvlc_parser_new(&inst, &cfg_inherit).unwrap();
        assert_eq!(parser.preparser().cfg.timeout, 2_500_000);
        assert_eq!(parser.preparser().cfg.max_parser_threads, 2);
        assert_eq!(parser.preparser().cfg.max_thumbnailer_threads, 1);
        assert!(!parser.preparser().cfg.external_process);
        libvlc_parser_destroy(parser);

        let cfg_explicit = LibvlcParserCfg {
            version: 0,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: 750_000,
        };
        let parser2 = libvlc_parser_new(&inst, &cfg_explicit).unwrap();
        assert_eq!(parser2.preparser().cfg.timeout, 750_000);
    }

    #[test]
    fn test_parse_task_lifecycle_attachments_subtree_and_status() {
        let inst = LibvlcInstance::new();
        let parser = libvlc_parser_new(&inst, &LibvlcParserCfg::default()).unwrap();
        let media = LibvlcMedia::new(Arc::new(InputItem::new(42, "file:///movie.mkv", "movie")));
        let cbs = TestParserCbs::new();

        let req = LibvlcParserRequest::new(Arc::clone(&media), LibvlcMediaParseFlag::PARSE);
        let task = libvlc_parser_task_new_parse(&parser, &req, Arc::clone(&cbs) as _)
            .unwrap()
            .unwrap();
        assert_eq!(task.ref_count(), 1);
        assert_eq!(libvlc_parser_task_get_media(&task).input_item.id, 42);

        libvlc_parser_submit(&parser, &task).unwrap();
        assert_eq!(task.ref_count(), 2);

        let preq = task.preparser_req().unwrap();
        parser.preparser().notify_subtree(
            &preq,
            InputItemNode {
                item_id: 99,
                uri: "file:///chapter1".to_string(),
                name: "Chapter 1".to_string(),
                children: Vec::new(),
            },
        );
        assert_eq!(media.subitems.lock().unwrap().len(), 1);

        parser.preparser().notify_attachments(
            &preq,
            &[
                InputAttachment {
                    name: "ignored.txt".to_string(),
                    mime: "text/plain".to_string(),
                    description: String::new(),
                    data: vec![1, 2, 3],
                },
                InputAttachment {
                    name: "cover.png".to_string(),
                    mime: "image/png".to_string(),
                    description: "Cover".to_string(),
                    data: vec![0x89, 0x50, 0x4E, 0x47],
                },
            ],
        );
        assert_eq!(*cbs.attachment_counts.lock().unwrap(), vec![1]);

        assert!(
            parser
                .preparser()
                .complete_parse(&preq, PreparserEndStatus::Success)
        );
        assert!(media.is_parsed());
        assert_eq!(*cbs.statuses.lock().unwrap(), vec![LibvlcParserStatus::Done]);
        assert_eq!(task.ref_count(), 1);
        assert!(libvlc_parser_task_release(&task));
    }

    #[test]
    fn test_cancel_and_failed_parse_reset_media_parsed_status() {
        let inst = LibvlcInstance::new();
        let parser = libvlc_parser_new(&inst, &LibvlcParserCfg::default()).unwrap();
        let media = LibvlcMedia::new(Arc::new(InputItem::new(7, "file:///a.mp4", "a")));
        media.set_parsed_status(LibvlcMediaParsedStatus::Done);
        let cbs = TestParserCbs::new();

        let req = LibvlcParserRequest::new(Arc::clone(&media), LibvlcMediaParseFlag::NONE);
        let task = libvlc_parser_task_new_parse(&parser, &req, Arc::clone(&cbs) as _)
            .unwrap()
            .unwrap();
        libvlc_parser_submit(&parser, &task).unwrap();

        let cancelled = libvlc_parser_cancel_request(&parser, Some(&task));
        assert_eq!(cancelled, 1);
        assert_eq!(
            *cbs.statuses.lock().unwrap(),
            vec![LibvlcParserStatus::Cancelled]
        );
        assert!(!media.is_parsed());
        assert_eq!(libvlc_parser_cancel_request(&parser, Some(&task)), 0);
        assert!(libvlc_parser_task_release(&task));
    }

    #[test]
    fn test_thumbnail_task_seek_and_picture_output() {
        let inst = LibvlcInstance::new();
        let parser = libvlc_parser_new(&inst, &LibvlcParserCfg::default()).unwrap();
        let media = LibvlcMedia::new(Arc::new(InputItem::new(11, "file:///v.mp4", "v")));
        let cbs = TestThumbCbs::new();

        let mut req = LibvlcThumbnailerRequest::new(Arc::clone(&media));
        req.width = 320;
        req.height = 0;
        req.crop = false;
        req.picture_type = LibvlcPictureType::Png;
        req.seek = LibvlcThumbnailerSeekParam {
            seek_type: LibvlcThumbnailerSeekType::Time,
            value: LibvlcThumbnailerSeekValue::Time(1_500_000),
            speed: LibvlcThumbnailerSeekSpeed::Fast,
        };
        req.hw_dec = true;

        let task = libvlc_parser_task_new_thumbnail(&parser, &req, Arc::clone(&cbs) as _)
            .unwrap()
            .unwrap();
        libvlc_parser_submit(&parser, &task).unwrap();

        let preq = task.preparser_req().unwrap();
        match &preq.kind {
            PreparserReqKind::Thumbnail { arg } => {
                assert!(arg.hw_dec);
                assert_eq!(arg.seek.seek_type, VlcThumbnailerSeekType::Time);
                assert_eq!(arg.seek.time, 1_500_000);
                assert_eq!(arg.seek.speed, VlcThumbnailerSeekSpeed::Fast);
            }
            _ => panic!("expected thumbnail request"),
        }

        let raw_pic = Picture {
            width: 1920,
            height: 1080,
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            date: 1_500_000,
            data: vec![1, 2, 3, 4],
        };
        assert!(parser.preparser().complete_thumbnail(
            &preq,
            PreparserEndStatus::Success,
            Some(raw_pic)
        ));

        let results = cbs.results.lock().unwrap();
        assert_eq!(results.len(), 1);
        let pic = results[0].as_ref().unwrap();
        assert_eq!(pic.picture_type, LibvlcPictureType::Png);
        assert_eq!(pic.width, 320);
        assert_eq!(pic.height, 180);
        assert_eq!(pic.time, 1_500_000);
        assert!(libvlc_parser_task_release(&task));
    }

    #[test]
    fn test_cancel_all_queued_requests() {
        let inst = LibvlcInstance::new();
        let parser = libvlc_parser_new(&inst, &LibvlcParserCfg::default()).unwrap();

        let media1 = LibvlcMedia::new(Arc::new(InputItem::new(21, "file:///1.mp4", "one")));
        let media2 = LibvlcMedia::new(Arc::new(InputItem::new(22, "file:///2.mp4", "two")));
        let parse_cbs = TestParserCbs::new();
        let thumb_cbs = TestThumbCbs::new();

        let parse_req = LibvlcParserRequest::new(Arc::clone(&media1), LibvlcMediaParseFlag::PARSE);
        let parse_task = libvlc_parser_task_new_parse(&parser, &parse_req, Arc::clone(&parse_cbs) as _)
            .unwrap()
            .unwrap();
        let thumb_req = LibvlcThumbnailerRequest::new(Arc::clone(&media2));
        let thumb_task =
            libvlc_parser_task_new_thumbnail(&parser, &thumb_req, Arc::clone(&thumb_cbs) as _)
                .unwrap()
                .unwrap();

        libvlc_parser_submit(&parser, &parse_task).unwrap();
        libvlc_parser_submit(&parser, &thumb_task).unwrap();

        let cancelled = libvlc_parser_cancel_request(&parser, None);
        assert_eq!(cancelled, 2);
        assert_eq!(
            *parse_cbs.statuses.lock().unwrap(),
            vec![LibvlcParserStatus::Cancelled]
        );
        assert_eq!(thumb_cbs.results.lock().unwrap().len(), 1);
        assert!(thumb_cbs.results.lock().unwrap()[0].is_none());
        assert_eq!(libvlc_parser_cancel_request(&parser, None), 0);
        assert!(libvlc_parser_task_release(&parse_task));
        assert!(libvlc_parser_task_release(&thumb_task));
    }
}
