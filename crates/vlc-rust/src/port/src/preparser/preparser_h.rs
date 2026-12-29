//! Pure-Rust port of `videolan/vlc` `src/preparser/preparser.h` (internal header for preparser).
//!
//! Upstream file: `src/preparser/preparser.h` (incorporating supporting request, config,
//! thumbnailer, and callback contracts from `include/vlc_preparser.h` for self-containment).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream author: Gabriel Lafond Thenaille <gabriel@videolabs.io>

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Parse item metadata and elementary streams (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Fetch metadata from local sources (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Fetch metadata from network sources (`VLC_PREPARSER_TYPE_FETCHMETA_NET`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Generate an in-memory thumbnail picture (`VLC_PREPARSER_TYPE_THUMBNAIL`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Generate thumbnails directly to output files (`VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Fetch metadata from both local and network sources (`VLC_PREPARSER_TYPE_FETCHMETA_ALL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Allow user interaction during preparsing (`VLC_PREPARSER_OPTION_INTERACT`).
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Parse subitems when present (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// Bitmask covering all `VLC_PREPARSER_TYPE_*` domain flags.
pub const VLC_PREPARSER_TYPE_MASK: u32 = VLC_PREPARSER_TYPE_PARSE
    | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
    | VLC_PREPARSER_TYPE_FETCHMETA_NET
    | VLC_PREPARSER_TYPE_THUMBNAIL
    | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES;

/// Bitmask covering all `VLC_PREPARSER_OPTION_*` flags.
pub const VLC_PREPARSER_OPTION_MASK: u32 =
    VLC_PREPARSER_OPTION_INTERACT | VLC_PREPARSER_OPTION_SUBITEMS;

/// Attachment extracted during preparsing (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Media item metadata and identification (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item with the given URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Subitem hierarchy node (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a leaf node wrapping `item`.
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// Decoded thumbnail picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub fourcc: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub date: VlcTick,
}

/// Seek target for thumbnail extraction (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum VlcThumbnailerSeekTarget {
    /// Don't seek (`VLC_THUMBNAILER_SEEK_NONE`).
    #[default]
    None,
    /// Seek by media timestamp (`VLC_THUMBNAILER_SEEK_TIME`).
    Time(VlcTick),
    /// Seek by normalized position in `[0.0, 1.0]` (`VLC_THUMBNAILER_SEEK_POS`).
    Pos(f64),
}

/// Seek accuracy/speed preference (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcThumbnailerSeekSpeed {
    /// Precise, potentially slower (`VLC_THUMBNAILER_SEEK_PRECISE`).
    #[default]
    Precise,
    /// Fast, potentially imprecise (`VLC_THUMBNAILER_SEEK_FAST`).
    Fast,
}

/// Seek specification inside [`VlcThumbnailerArg`].
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerSeek {
    pub target: VlcThumbnailerSeekTarget,
    pub speed: VlcThumbnailerSeekSpeed,
}

/// Thumbnailer request parameters (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    /// True to enable hardware decoding (`false` by default).
    pub hw_dec: bool,
}

/// Thumbnailer output encoding format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

impl VlcThumbnailerFormat {
    /// Returns the canonical lowercase file extension for this format.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Jpeg => "jpg",
            Self::Rgba => "rgba",
            Self::Argb => "argb",
        }
    }
}

/// Output specification for file-based thumbnail generation (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: String,
    pub creat_mode: u32,
}

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcPreparserCfg {
    /// Bitmask of `VLC_PREPARSER_TYPE_*` flags enabling executors for each domain.
    pub types: u32,
    /// Maximum parser worker threads (`0` means default of 1 thread).
    pub max_parser_threads: u32,
    /// Maximum thumbnailer worker threads (`0` means default of 1 thread).
    pub max_thumbnailer_threads: u32,
    /// Timeout for preparser/thumbnailer jobs (`0` / `VLC_TICK_INVALID` for no limit).
    pub timeout: VlcTick,
    /// Whether to isolate preparsing inside an external process.
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: VLC_TICK_INVALID,
            external_process: false,
        }
    }
}

impl VlcPreparserCfg {
    /// Effective parser thread count (minimum 1 when `max_parser_threads == 0`).
    pub const fn effective_parser_threads(&self) -> u32 {
        if self.max_parser_threads == 0 {
            1
        } else {
            self.max_parser_threads
        }
    }

    /// Effective thumbnailer thread count (minimum 1 when `max_thumbnailer_threads == 0`).
    pub const fn effective_thumbnailer_threads(&self) -> u32 {
        if self.max_thumbnailer_threads == 0 {
            1
        } else {
            self.max_thumbnailer_threads
        }
    }
}

/// Callbacks for parse/fetch requests (`struct vlc_preparser_cbs`).
pub trait VlcPreparserCbs: Send + Sync {
    /// Mandatory callback invoked once when the parse request ends.
    fn on_ended(&self, req: &VlcPreparserReq, status: VlcResult<()>);

    /// Optional callback invoked when a new subitem tree is discovered.
    fn on_subtree_added(&self, _req: &VlcPreparserReq, _subtree: InputItemNode) {}

    /// Optional callback invoked when new attachments are discovered.
    fn on_attachments_added(&self, _req: &VlcPreparserReq, _attachments: &[InputAttachment]) {}
}

/// Callbacks for in-memory thumbnail requests (`struct vlc_thumbnailer_cbs`).
pub trait VlcThumbnailerCbs: Send + Sync {
    /// Mandatory callback invoked once when thumbnail generation finishes.
    fn on_ended(&self, req: &VlcPreparserReq, status: VlcResult<()>, thumbnail: Option<Picture>);
}

/// Callbacks for file-export thumbnail requests (`struct vlc_thumbnailer_to_files_cbs`).
pub trait VlcThumbnailerToFilesCbs: Send + Sync {
    /// Mandatory callback invoked once when thumbnail export finishes.
    fn on_ended(&self, req: &VlcPreparserReq, status: VlcResult<()>, results: &[bool]);
}

/// Preparser request operations vtable (`struct vlc_preparser_req_operations`).
pub trait VlcPreparserReqOperations: Send + Sync {
    /// Called by `vlc_preparser_req_GetItem`.
    fn get_item(&self) -> &InputItem;

    /// Called by `vlc_preparser_req_Release`.
    fn release(&self);
}

/// Preparser request handle (`struct vlc_preparser_req`).
pub struct VlcPreparserReq {
    ops: Arc<dyn VlcPreparserReqOperations>,
    /// Re-submission guard matching `bool submitted` in `struct vlc_preparser_req`.
    submitted: AtomicBool,
}

impl VlcPreparserReq {
    /// Creates a new idle request wrapping the given operations implementation.
    pub fn new(ops: Arc<dyn VlcPreparserReqOperations>) -> Arc<Self> {
        Arc::new(Self {
            ops,
            submitted: AtomicBool::new(false),
        })
    }

    /// Returns whether this request has currently been submitted.
    pub fn is_submitted(&self) -> bool {
        self.submitted.load(Ordering::Acquire)
    }

    /// Fetches the input item associated with the request (`vlc_preparser_req_GetItem`).
    pub fn get_item(&self) -> &InputItem {
        self.ops.get_item()
    }

    /// Releases the request handle (`vlc_preparser_req_Release`).
    pub fn release(self: Arc<Self>) {
        self.ops.release();
    }
}

/// Preparser backend operations vtable (`struct vlc_preparser_operations`).
pub trait VlcPreparserOperations: Send + Sync {
    /// Called by `vlc_preparser_req_NewParse`.
    fn req_new_parse(
        &self,
        item: InputItem,
        type_options: u32,
        cbs: Arc<dyn VlcPreparserCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>>;

    /// Called by `vlc_preparser_req_NewThumbnail`.
    fn req_new_thumbnail(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>>;

    /// Called by `vlc_preparser_req_NewThumbnailToFiles`.
    fn req_new_thumbnail_to_files(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        outputs: &[VlcThumbnailerOutput],
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>>;

    /// Called by `vlc_preparser_Submit`.
    fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()>;

    /// Called by `vlc_preparser_Cancel`. Pass `None` to cancel all pending tasks.
    fn cancel(&self, req: Option<&Arc<VlcPreparserReq>>) -> usize;

    /// Called by `vlc_preparser_Delete`.
    fn delete(&self);
}

/// Distinguishes whether a preparser backend runs in-process or externally.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PreparserBackendKind {
    Internal,
    External,
}

/// Preparser handle (`struct vlc_preparser_t`).
pub struct VlcPreparser {
    ops: Arc<dyn VlcPreparserOperations>,
    kind: PreparserBackendKind,
    cfg: VlcPreparserCfg,
    deleted: AtomicBool,
}

impl VlcPreparser {
    /// Creates a new preparser configured by `cfg` (`vlc_preparser_New`).
    pub fn new(cfg: VlcPreparserCfg) -> VlcResult<Self> {
        if cfg.external_process {
            Self::external_new(cfg)
        } else {
            Self::internal_new(cfg)
        }
    }

    /// Creates an in-process preparser (`vlc_preparser_internal_New`).
    pub fn internal_new(cfg: VlcPreparserCfg) -> VlcResult<Self> {
        validate_cfg(&cfg)?;
        let ops: Arc<dyn VlcPreparserOperations> =
            Arc::new(QueuePreparserSys::new(cfg, PreparserBackendKind::Internal));
        Ok(Self::with_operations(ops, PreparserBackendKind::Internal, cfg))
    }

    /// Creates an external-process preparser (`vlc_preparser_external_New`).
    pub fn external_new(cfg: VlcPreparserCfg) -> VlcResult<Self> {
        validate_cfg(&cfg)?;
        let ops: Arc<dyn VlcPreparserOperations> =
            Arc::new(QueuePreparserSys::new(cfg, PreparserBackendKind::External));
        Ok(Self::with_operations(ops, PreparserBackendKind::External, cfg))
    }

    /// Wraps a custom [`VlcPreparserOperations`] implementation (`struct vlc_preparser_t`).
    pub fn with_operations(
        ops: Arc<dyn VlcPreparserOperations>,
        kind: PreparserBackendKind,
        cfg: VlcPreparserCfg,
    ) -> Self {
        Self {
            ops,
            kind,
            cfg,
            deleted: AtomicBool::new(false),
        }
    }

    /// Returns the backend mode (`Internal` or `External`).
    pub const fn backend_kind(&self) -> PreparserBackendKind {
        self.kind
    }

    /// Returns the preparser configuration.
    pub const fn config(&self) -> &VlcPreparserCfg {
        &self.cfg
    }

    /// Creates an idle parse/fetch request (`vlc_preparser_req_NewParse`).
    pub fn req_new_parse(
        &self,
        item: InputItem,
        type_options: u32,
        cbs: Arc<dyn VlcPreparserCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        self.ops.req_new_parse(item, type_options, cbs)
    }

    /// Creates an idle thumbnail request (`vlc_preparser_req_NewThumbnail`).
    pub fn req_new_thumbnail(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        self.ops.req_new_thumbnail(item, thumb_arg, cbs)
    }

    /// Creates an idle file-export thumbnail request (`vlc_preparser_req_NewThumbnailToFiles`).
    pub fn req_new_thumbnail_to_files(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        outputs: &[VlcThumbnailerOutput],
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        self.ops
            .req_new_thumbnail_to_files(item, thumb_arg, outputs, cbs)
    }

    /// Submits a previously idle request (`vlc_preparser_Submit`).
    ///
    /// Enforces the single-submission invariant from `preparser.c`: a request
    /// cannot be submitted twice unless a prior submission failed.
    pub fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
        if self.deleted.load(Ordering::Acquire) {
            return Err(VlcError::InvalidArg(
                "cannot submit to deleted preparser".to_string(),
            ));
        }
        if req
            .submitted
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(VlcError::InvalidArg(
                "preparser request already submitted".to_string(),
            ));
        }

        match self.ops.submit(req) {
            Ok(()) => Ok(()),
            Err(err) => {
                req.submitted.store(false, Ordering::Release);
                Err(err)
            }
        }
    }

    /// Cancels a specific request or all pending requests when `req` is `None`
    /// (`vlc_preparser_Cancel`).
    pub fn cancel(&self, req: Option<&Arc<VlcPreparserReq>>) -> usize {
        self.ops.cancel(req)
    }

    /// Destroys the preparser and cancels pending work (`vlc_preparser_Delete`).
    pub fn delete(mut self) {
        self.delete_inner();
    }

    fn delete_inner(&mut self) {
        if self
            .deleted
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.ops.delete();
        }
    }
}

impl Drop for VlcPreparser {
    fn drop(&mut self) {
        self.delete_inner();
    }
}

/// Free-function constructor mirroring `vlc_preparser_internal_New`.
pub fn vlc_preparser_internal_new(cfg: VlcPreparserCfg) -> VlcResult<VlcPreparser> {
    VlcPreparser::internal_new(cfg)
}

/// Free-function constructor mirroring `vlc_preparser_external_New`.
pub fn vlc_preparser_external_new(cfg: VlcPreparserCfg) -> VlcResult<VlcPreparser> {
    VlcPreparser::external_new(cfg)
}

fn validate_cfg(cfg: &VlcPreparserCfg) -> VlcResult<()> {
    if (cfg.types & VLC_PREPARSER_TYPE_MASK) == 0 {
        return Err(VlcError::InvalidArg(
            "preparser configuration must enable at least one VLC_PREPARSER_TYPE_* flag"
                .to_string(),
        ));
    }
    if cfg.timeout < 0 {
        return Err(VlcError::InvalidArg(
            "preparser timeout must be non-negative".to_string(),
        ));
    }
    Ok(())
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ReqState {
    Idle,
    Queued,
    Cancelled,
    Completed,
}

enum ReqPayload {
    Parse {
        _type_options: u32,
        cbs: Arc<dyn VlcPreparserCbs>,
    },
    Thumbnail {
        _arg: VlcThumbnailerArg,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    },
    ThumbnailToFiles {
        _arg: VlcThumbnailerArg,
        outputs: Vec<VlcThumbnailerOutput>,
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    },
}

struct QueueReqOps {
    item: InputItem,
    state: Mutex<ReqState>,
    payload: ReqPayload,
}

impl QueueReqOps {
    fn new(item: InputItem, payload: ReqPayload) -> Self {
        Self {
            item,
            state: Mutex::new(ReqState::Idle),
            payload,
        }
    }

    fn notify_ended(&self, req: &VlcPreparserReq, status: VlcResult<()>) {
        match &self.payload {
            ReqPayload::Parse { cbs, .. } => {
                cbs.on_ended(req, status);
            }
            ReqPayload::Thumbnail { cbs, .. } => {
                let pic = if status.is_ok() {
                    Some(Picture {
                        fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                        width: 0,
                        height: 0,
                        data: Vec::new(),
                        date: VLC_TICK_INVALID,
                    })
                } else {
                    None
                };
                cbs.on_ended(req, status, pic);
            }
            ReqPayload::ThumbnailToFiles { outputs, cbs, .. } => {
                if status.is_ok() {
                    let results = vec![true; outputs.len()];
                    cbs.on_ended(req, Ok(()), &results);
                } else {
                    cbs.on_ended(req, status, &[]);
                }
            }
        }
    }
}

impl VlcPreparserReqOperations for QueueReqOps {
    fn get_item(&self) -> &InputItem {
        &self.item
    }

    fn release(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if *st == ReqState::Idle {
            *st = ReqState::Completed;
        }
    }
}

type CreatedEntry = (Weak<VlcPreparserReq>, Arc<QueueReqOps>);
type PendingEntry = (Arc<VlcPreparserReq>, Arc<QueueReqOps>);

/// Self-contained queued preparser backend backing `internal_new` and `external_new`.
struct QueuePreparserSys {
    cfg: VlcPreparserCfg,
    _kind: PreparserBackendKind,
    closed: AtomicBool,
    created: Mutex<Vec<CreatedEntry>>,
    pending: Mutex<Vec<PendingEntry>>,
}

impl QueuePreparserSys {
    fn new(cfg: VlcPreparserCfg, kind: PreparserBackendKind) -> Self {
        Self {
            cfg,
            _kind: kind,
            closed: AtomicBool::new(false),
            created: Mutex::new(Vec::new()),
            pending: Mutex::new(Vec::new()),
        }
    }

    fn register_req(&self, item: InputItem, payload: ReqPayload) -> Arc<VlcPreparserReq> {
        let ops = Arc::new(QueueReqOps::new(item, payload));
        let req = VlcPreparserReq::new(ops.clone());
        let mut created = self.created.lock().unwrap_or_else(|e| e.into_inner());
        created.retain(|(weak, _)| weak.strong_count() > 0);
        created.push((Arc::downgrade(&req), ops));
        req
    }

    fn lookup_ops(&self, req: &Arc<VlcPreparserReq>) -> Option<Arc<QueueReqOps>> {
        let created = self.created.lock().unwrap_or_else(|e| e.into_inner());
        created.iter().find_map(|(weak, ops)| {
            weak.upgrade()
                .filter(|candidate| Arc::ptr_eq(candidate, req))
                .map(|_| Arc::clone(ops))
        })
    }
}

impl VlcPreparserOperations for QueuePreparserSys {
    fn req_new_parse(
        &self,
        item: InputItem,
        type_options: u32,
        cbs: Arc<dyn VlcPreparserCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        let requested_types = type_options & VLC_PREPARSER_TYPE_MASK;
        if requested_types == 0 || (requested_types & !self.cfg.types) != 0 {
            return Err(VlcError::InvalidArg(
                "requested preparser types are not enabled in configuration".to_string(),
            ));
        }
        let unknown_bits = type_options & !(VLC_PREPARSER_TYPE_MASK | VLC_PREPARSER_OPTION_MASK);
        if unknown_bits != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unknown preparser flags: 0x{unknown_bits:x}"
            )));
        }

        Ok(self.register_req(
            item,
            ReqPayload::Parse {
                _type_options: type_options,
                cbs,
            },
        ))
    }

    fn req_new_thumbnail(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        cbs: Arc<dyn VlcThumbnailerCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        if (self.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL) == 0 {
            return Err(VlcError::Unsupported(
                "VLC_PREPARSER_TYPE_THUMBNAIL not enabled".to_string(),
            ));
        }
        let arg = thumb_arg.copied().unwrap_or_default();
        Ok(self.register_req(item, ReqPayload::Thumbnail { _arg: arg, cbs }))
    }

    fn req_new_thumbnail_to_files(
        &self,
        item: InputItem,
        thumb_arg: Option<&VlcThumbnailerArg>,
        outputs: &[VlcThumbnailerOutput],
        cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
    ) -> VlcResult<Arc<VlcPreparserReq>> {
        if (self.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES) == 0 {
            return Err(VlcError::Unsupported(
                "VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES not enabled".to_string(),
            ));
        }
        if outputs.is_empty() {
            return Err(VlcError::InvalidArg(
                "output_count must be > 0".to_string(),
            ));
        }
        let arg = thumb_arg.copied().unwrap_or_default();
        Ok(self.register_req(
            item,
            ReqPayload::ThumbnailToFiles {
                _arg: arg,
                outputs: outputs.to_vec(),
                cbs,
            },
        ))
    }

    fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
        if self.closed.load(Ordering::Acquire) {
            return Err(VlcError::Generic("preparser is closed".to_string()));
        }
        let Some(ops) = self.lookup_ops(req) else {
            return Err(VlcError::InvalidArg(
                "request does not belong to this preparser".to_string(),
            ));
        };

        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if self.closed.load(Ordering::Acquire) {
            return Err(VlcError::Generic("preparser is closed".to_string()));
        }
        {
            let mut state = ops.state.lock().unwrap_or_else(|e| e.into_inner());
            if *state != ReqState::Idle {
                return Err(VlcError::InvalidArg(
                    "request is not in an idle state".to_string(),
                ));
            }
            *state = ReqState::Queued;
        }
        pending.push((Arc::clone(req), ops));
        Ok(())
    }

    fn cancel(&self, req: Option<&Arc<VlcPreparserReq>>) -> usize {
        let cancelled: Vec<PendingEntry> = {
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            match req {
                Some(target) => {
                    if let Some(pos) = pending.iter().position(|(entry, _)| Arc::ptr_eq(entry, target)) {
                        vec![pending.remove(pos)]
                    } else {
                        Vec::new()
                    }
                }
                None => std::mem::take(&mut *pending),
            }
        };

        let mut count = 0;
        for (entry_req, ops) in cancelled {
            let should_notify = {
                let mut state = ops.state.lock().unwrap_or_else(|e| e.into_inner());
                if *state == ReqState::Queued {
                    *state = ReqState::Cancelled;
                    true
                } else {
                    false
                }
            };
            if should_notify {
                count += 1;
                ops.notify_ended(&entry_req, Err(VlcError::Generic("cancelled".to_string())));
            }
        }
        count
    }

    fn delete(&self) {
        self.closed.store(true, Ordering::Release);
        let _ = self.cancel(None);
        let mut created = self.created.lock().unwrap_or_else(|e| e.into_inner());
        created.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct TestParseCbs {
        ended_count: AtomicUsize,
        last_cancelled: AtomicBool,
    }

    impl TestParseCbs {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                ended_count: AtomicUsize::new(0),
                last_cancelled: AtomicBool::new(false),
            })
        }
    }

    impl VlcPreparserCbs for TestParseCbs {
        fn on_ended(&self, _req: &VlcPreparserReq, status: VlcResult<()>) {
            self.ended_count.fetch_add(1, Ordering::Relaxed);
            if status.is_err() {
                self.last_cancelled.store(true, Ordering::Relaxed);
            }
        }
    }

    struct FailingSubmitOps {
        inner: QueuePreparserSys,
    }

    impl VlcPreparserOperations for FailingSubmitOps {
        fn req_new_parse(
            &self,
            item: InputItem,
            type_options: u32,
            cbs: Arc<dyn VlcPreparserCbs>,
        ) -> VlcResult<Arc<VlcPreparserReq>> {
            self.inner.req_new_parse(item, type_options, cbs)
        }

        fn req_new_thumbnail(
            &self,
            item: InputItem,
            thumb_arg: Option<&VlcThumbnailerArg>,
            cbs: Arc<dyn VlcThumbnailerCbs>,
        ) -> VlcResult<Arc<VlcPreparserReq>> {
            self.inner.req_new_thumbnail(item, thumb_arg, cbs)
        }

        fn req_new_thumbnail_to_files(
            &self,
            item: InputItem,
            thumb_arg: Option<&VlcThumbnailerArg>,
            outputs: &[VlcThumbnailerOutput],
            cbs: Arc<dyn VlcThumbnailerToFilesCbs>,
        ) -> VlcResult<Arc<VlcPreparserReq>> {
            self.inner
                .req_new_thumbnail_to_files(item, thumb_arg, outputs, cbs)
        }

        fn submit(&self, _req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
            Err(VlcError::Generic("simulated queue failure".to_string()))
        }

        fn cancel(&self, req: Option<&Arc<VlcPreparserReq>>) -> usize {
            self.inner.cancel(req)
        }

        fn delete(&self) {
            self.inner.delete();
        }
    }

    #[test]
    fn test_internal_and_external_constructors_and_cfg_defaults() {
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL,
            ..Default::default()
        };
        assert_eq!(cfg.effective_parser_threads(), 1);
        assert_eq!(cfg.effective_thumbnailer_threads(), 1);

        let internal = vlc_preparser_internal_new(cfg).expect("internal preparser");
        assert_eq!(internal.backend_kind(), PreparserBackendKind::Internal);

        let mut ext_cfg = cfg;
        ext_cfg.external_process = true;
        let external = vlc_preparser_external_new(ext_cfg).expect("external preparser");
        assert_eq!(external.backend_kind(), PreparserBackendKind::External);

        let invalid_cfg = VlcPreparserCfg {
            types: 0,
            ..Default::default()
        };
        assert!(VlcPreparser::new(invalid_cfg).is_err());
    }

    #[test]
    fn test_submit_guard_and_cancel_invokes_callback_once() {
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            ..Default::default()
        };
        let preparser = VlcPreparser::new(cfg).expect("preparser");
        let cbs = TestParseCbs::new();
        let item = InputItem::new("file:///media/clip.mkv", "clip.mkv");

        let req = preparser
            .req_new_parse(item, VLC_PREPARSER_TYPE_PARSE, cbs.clone())
            .expect("create parse request");
        assert_eq!(req.get_item().uri, "file:///media/clip.mkv");
        assert!(!req.is_submitted());

        preparser.submit(&req).expect("first submit succeeds");
        assert!(req.is_submitted());
        assert!(
            preparser.submit(&req).is_err(),
            "duplicate submit must be rejected"
        );

        let cancelled = preparser.cancel(Some(&req));
        assert_eq!(cancelled, 1);
        assert_eq!(cbs.ended_count.load(Ordering::Relaxed), 1);
        assert!(cbs.last_cancelled.load(Ordering::Relaxed));

        // Cancelling an already terminated request is a no-op.
        assert_eq!(preparser.cancel(Some(&req)), 0);
        assert_eq!(cbs.ended_count.load(Ordering::Relaxed), 1);

        req.release();
        preparser.delete();
    }

    #[test]
    fn test_failed_submit_resets_submitted_guard() {
        let cfg = VlcPreparserCfg::default();
        let ops = Arc::new(FailingSubmitOps {
            inner: QueuePreparserSys::new(cfg, PreparserBackendKind::Internal),
        });
        let preparser = VlcPreparser::with_operations(ops, PreparserBackendKind::Internal, cfg);
        let cbs = TestParseCbs::new();
        let req = preparser
            .req_new_parse(
                InputItem::new("file:///media/audio.flac", "audio.flac"),
                VLC_PREPARSER_TYPE_PARSE,
                cbs.clone(),
            )
            .expect("request created");

        assert!(preparser.submit(&req).is_err());
        assert!(
            !req.is_submitted(),
            "failed submit must clear submitted flag for retry"
        );
        assert_eq!(cbs.ended_count.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn test_thumbnail_validation_and_format_extensions() {
        assert_eq!(VlcThumbnailerFormat::Png.extension(), "png");
        assert_eq!(VlcThumbnailerFormat::Webp.extension(), "webp");
        assert_eq!(VlcThumbnailerFormat::Jpeg.extension(), "jpg");

        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            ..Default::default()
        };
        let preparser = VlcPreparser::new(cfg).expect("thumbnail preparser");

        struct FileCbs(AtomicUsize);
        impl VlcThumbnailerToFilesCbs for FileCbs {
            fn on_ended(&self, _req: &VlcPreparserReq, status: VlcResult<()>, results: &[bool]) {
                assert!(status.is_err());
                assert!(results.is_empty());
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        let file_cbs = Arc::new(FileCbs(AtomicUsize::new(0)));
        assert!(
            preparser
                .req_new_thumbnail_to_files(
                    InputItem::new("file:///media/v.mp4", "v.mp4"),
                    None,
                    &[],
                    file_cbs.clone(),
                )
                .is_err(),
            "empty outputs slice must fail"
        );

        let outputs = [VlcThumbnailerOutput {
            format: VlcThumbnailerFormat::Png,
            width: 320,
            height: 180,
            crop: false,
            file_path: "/tmp/thumb.png".to_string(),
            creat_mode: 0o644,
        }];
        let req = preparser
            .req_new_thumbnail_to_files(
                InputItem::new("file:///media/v.mp4", "v.mp4"),
                None,
                &outputs,
                file_cbs.clone(),
            )
            .expect("valid thumbnail-to-files request");
        preparser.submit(&req).expect("submit");
        assert_eq!(preparser.cancel(None), 1);
        assert_eq!(file_cbs.0.load(Ordering::Relaxed), 1);
    }
}
