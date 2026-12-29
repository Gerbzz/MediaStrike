//! Pure-Rust port of `videolan/vlc` `src/preparser/preparser.c`
//! (with associated declarations from `src/preparser/preparser.h` and `include/vlc_preparser.h`).
//!
//! Copyright © 2017-2025 VLC authors and VideoLAN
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

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Standard VLC status codes used by preparser callbacks and submit paths.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -2;
pub const VLC_ETIMEOUT: i32 = -3;
pub const VLC_EINTR: i32 = -4;
pub const VLC_ENOENT: i32 = -6;

/// Preparser type & option flags from `include/vlc_preparser.h`.
pub const VLC_PREPARSER_TYPE_PARSE: i32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: i32 = 0x02;
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: i32 = 0x04;
pub const VLC_PREPARSER_TYPE_THUMBNAIL: i32 = 0x08;
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: i32 = 0x10;
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: i32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

pub const VLC_PREPARSER_TYPE_MASK: i32 = VLC_PREPARSER_TYPE_PARSE
    | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
    | VLC_PREPARSER_TYPE_FETCHMETA_NET
    | VLC_PREPARSER_TYPE_THUMBNAIL
    | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES;

pub const VLC_PREPARSER_OPTION_INTERACT: i32 = 0x1000;
pub const VLC_PREPARSER_OPTION_SUBITEMS: i32 = 0x2000;

/// Compile-time capability mirror of `HAVE_VLC_EXTERNAL_PREPARSER`.
pub const HAVE_VLC_EXTERNAL_PREPARSER: bool = cfg!(any(unix, windows));

/// Minimal VLC object handle (`vlc_object_t`) for logging/parent ownership.
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub name: String,
    pub errors: Arc<Mutex<Vec<String>>>,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self::new("preparser")
    }
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            errors: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn msg_err(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.errors.lock() {
            guard.push(msg.into());
        }
    }
}

pub type vlc_object_t = VlcObject;

/// Lightweight representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

pub type input_item_t = InputItem;

/// Subtree node (`input_item_node_t`) delivered via `on_subtree_added`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

pub type input_item_node_t = InputItemNode;

/// Attachment metadata (`input_attachment_t`) delivered via `on_attachments_added`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

pub type input_attachment_t = InputAttachment;

/// Generated thumbnail picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub type picture_t = Picture;

/// Thumbnail seek mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcThumbnailerSeekType {
    #[default]
    None,
    Time,
    Pos,
}

/// Thumbnail seek speed preference.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcThumbnailerSeekSpeed {
    #[default]
    Precise,
    Fast,
}

/// Thumbnail seek target (`struct vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcThumbnailerSeek {
    pub kind: VlcThumbnailerSeekType,
    pub time: VlcTick,
    pub pos: f64,
    pub speed: VlcThumbnailerSeekSpeed,
}

impl Default for VlcThumbnailerSeek {
    fn default() -> Self {
        Self {
            kind: VlcThumbnailerSeekType::None,
            time: VLC_TICK_INVALID,
            pos: 0.0,
            speed: VlcThumbnailerSeekSpeed::Precise,
        }
    }
}

/// Thumbnailer request arguments (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct vlc_thumbnailer_arg {
    pub seek: VlcThumbnailerSeek,
    pub hw_dec: bool,
}

/// Thumbnailer output image format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum vlc_thumbnailer_format {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

/// Thumbnailer file output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct vlc_thumbnailer_output {
    pub format: vlc_thumbnailer_format,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: String,
    pub creat_mode: u32,
}

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct vlc_preparser_cfg {
    pub types: i32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for vlc_preparser_cfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: 0,
            external_process: false,
        }
    }
}

/// Parse callbacks (`struct vlc_preparser_cbs`).
#[derive(Clone)]
pub struct vlc_preparser_cbs {
    pub on_ended: Arc<dyn Fn(u64, i32) + Send + Sync>,
    pub on_subtree_added: Option<Arc<dyn Fn(u64, &InputItemNode) + Send + Sync>>,
    pub on_attachments_added: Option<Arc<dyn Fn(u64, &[InputAttachment]) + Send + Sync>>,
}

/// Thumbnail callbacks (`struct vlc_thumbnailer_cbs`).
#[derive(Clone)]
pub struct vlc_thumbnailer_cbs {
    pub on_ended: Arc<dyn Fn(u64, i32, Option<&Picture>) + Send + Sync>,
}

/// Thumbnail-to-files callbacks (`struct vlc_thumbnailer_to_files_cbs`).
#[derive(Clone)]
pub struct vlc_thumbnailer_to_files_cbs {
    pub on_ended: Arc<dyn Fn(u64, i32, Option<&[bool]>) + Send + Sync>,
}

/// Kind and payload of a preparser request.
#[derive(Clone)]
pub enum VlcPreparserReqKind {
    Parse {
        type_option: i32,
        cbs: vlc_preparser_cbs,
    },
    Thumbnail {
        thumb_arg: vlc_thumbnailer_arg,
        cbs: vlc_thumbnailer_cbs,
    },
    ThumbnailToFiles {
        thumb_arg: vlc_thumbnailer_arg,
        outputs: Vec<vlc_thumbnailer_output>,
        cbs: vlc_thumbnailer_to_files_cbs,
    },
}

/// Lifecycle state of an individual request.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcPreparserReqState {
    Idle,
    Queued,
    Completed(i32),
    Cancelled,
}

/// Operations vtable for a preparser request (`struct vlc_preparser_req_operations`).
pub trait VlcPreparserReqOperations: Send + Sync {
    fn get_item<'a>(&self, req: &'a vlc_preparser_req) -> &'a Arc<InputItem>;
    fn release(&mut self, req_id: u64);
}

/// Preparser request handle (`struct vlc_preparser_req`).
pub struct vlc_preparser_req {
    pub id: u64,
    pub item: Arc<InputItem>,
    pub kind: VlcPreparserReqKind,
    /// Re-submission guard matching `req->submitted` in `src/preparser/preparser.h`.
    pub submitted: bool,
    pub released: bool,
    ops: Box<dyn VlcPreparserReqOperations>,
}

/// Operations vtable for a preparser backend (`struct vlc_preparser_operations`).
pub trait VlcPreparserOperations: Send + Sync {
    fn req_new_parse(
        &mut self,
        item: Arc<InputItem>,
        type_option: i32,
        cbs: vlc_preparser_cbs,
    ) -> VlcResult<vlc_preparser_req>;

    fn req_new_thumbnail(
        &mut self,
        item: Arc<InputItem>,
        thumb_arg: Option<&vlc_thumbnailer_arg>,
        cbs: vlc_thumbnailer_cbs,
    ) -> VlcResult<vlc_preparser_req>;

    fn req_new_thumbnail_to_files(
        &mut self,
        item: Arc<InputItem>,
        thumb_arg: Option<&vlc_thumbnailer_arg>,
        outputs: &[vlc_thumbnailer_output],
        cbs: vlc_thumbnailer_to_files_cbs,
    ) -> VlcResult<vlc_preparser_req>;

    fn submit(&mut self, req: &mut vlc_preparser_req) -> VlcResult<()>;

    fn cancel(&mut self, req: Option<&vlc_preparser_req>) -> usize;

    fn delete(&mut self);
}

/// Top-level preparser handle (`vlc_preparser_t`).
pub struct vlc_preparser_t {
    pub external_process: bool,
    ops: Box<dyn VlcPreparserOperations>,
}

struct DefaultReqOps {
    released_flag: Arc<Mutex<bool>>,
}

impl VlcPreparserReqOperations for DefaultReqOps {
    fn get_item<'a>(&self, req: &'a vlc_preparser_req) -> &'a Arc<InputItem> {
        &req.item
    }

    fn release(&mut self, _req_id: u64) {
        if let Ok(mut guard) = self.released_flag.lock() {
            *guard = true;
        }
    }
}

struct QueuedTask {
    state: VlcPreparserReqState,
    kind: VlcPreparserReqKind,
}

/// Self-contained backend shared by the internal and external preparser constructors.
struct PreparserBackend {
    external: bool,
    cfg: vlc_preparser_cfg,
    next_id: AtomicU64,
    tasks: BTreeMap<u64, QueuedTask>,
    deleted: bool,
}

impl PreparserBackend {
    fn new(external: bool, cfg: &vlc_preparser_cfg) -> VlcResult<Self> {
        if cfg.types == 0 {
            return Err(VlcError::InvalidArg(
                "preparser cfg.types must enable at least one preparser domain".to_string(),
            ));
        }
        Ok(Self {
            external,
            cfg: *cfg,
            next_id: AtomicU64::new(1),
            tasks: BTreeMap::new(),
            deleted: false,
        })
    }

    fn alloc_req(
        &mut self,
        item: Arc<InputItem>,
        kind: VlcPreparserReqKind,
    ) -> VlcResult<vlc_preparser_req> {
        if self.deleted {
            return Err(VlcError::Generic("preparser has been deleted".to_string()));
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.tasks.insert(
            id,
            QueuedTask {
                state: VlcPreparserReqState::Idle,
                kind: kind.clone(),
            },
        );
        Ok(vlc_preparser_req {
            id,
            item,
            kind,
            submitted: false,
            released: false,
            ops: Box::new(DefaultReqOps {
                released_flag: Arc::new(Mutex::new(false)),
            }),
        })
    }

    fn fire_ended(kind: &VlcPreparserReqKind, req_id: u64, status: i32) {
        match kind {
            VlcPreparserReqKind::Parse { cbs, .. } => (cbs.on_ended)(req_id, status),
            VlcPreparserReqKind::Thumbnail { cbs, .. } => (cbs.on_ended)(req_id, status, None),
            VlcPreparserReqKind::ThumbnailToFiles { cbs, .. } => {
                (cbs.on_ended)(req_id, status, None)
            }
        }
    }
}

impl VlcPreparserOperations for PreparserBackend {
    fn req_new_parse(
        &mut self,
        item: Arc<InputItem>,
        type_option: i32,
        cbs: vlc_preparser_cbs,
    ) -> VlcResult<vlc_preparser_req> {
        let req_types = type_option & VLC_PREPARSER_TYPE_MASK;
        if req_types == 0 || (req_types & !self.cfg.types) != 0 {
            return Err(VlcError::InvalidArg(
                "requested parse types are not enabled in preparser cfg".to_string(),
            ));
        }
        self.alloc_req(item, VlcPreparserReqKind::Parse { type_option, cbs })
    }

    fn req_new_thumbnail(
        &mut self,
        item: Arc<InputItem>,
        thumb_arg: Option<&vlc_thumbnailer_arg>,
        cbs: vlc_thumbnailer_cbs,
    ) -> VlcResult<vlc_preparser_req> {
        if (self.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL) == 0 {
            return Err(VlcError::InvalidArg(
                "thumbnailer type is not enabled in preparser cfg".to_string(),
            ));
        }
        let arg = thumb_arg.copied().unwrap_or_default();
        self.alloc_req(item, VlcPreparserReqKind::Thumbnail { thumb_arg: arg, cbs })
    }

    fn req_new_thumbnail_to_files(
        &mut self,
        item: Arc<InputItem>,
        thumb_arg: Option<&vlc_thumbnailer_arg>,
        outputs: &[vlc_thumbnailer_output],
        cbs: vlc_thumbnailer_to_files_cbs,
    ) -> VlcResult<vlc_preparser_req> {
        if (self.cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES) == 0 {
            return Err(VlcError::InvalidArg(
                "thumbnailer-to-files type is not enabled in preparser cfg".to_string(),
            ));
        }
        if outputs.is_empty() {
            return Err(VlcError::InvalidArg(
                "thumbnailer-to-files requires at least one output".to_string(),
            ));
        }
        let arg = thumb_arg.copied().unwrap_or_default();
        self.alloc_req(
            item,
            VlcPreparserReqKind::ThumbnailToFiles {
                thumb_arg: arg,
                outputs: outputs.to_vec(),
                cbs,
            },
        )
    }

    fn submit(&mut self, req: &mut vlc_preparser_req) -> VlcResult<()> {
        if self.deleted {
            return Err(VlcError::Generic("preparser has been deleted".to_string()));
        }
        let task = self.tasks.get_mut(&req.id).ok_or_else(|| {
            VlcError::NotFound(format!("unknown preparser request {}", req.id))
        })?;
        match task.state {
            VlcPreparserReqState::Idle => {
                task.state = VlcPreparserReqState::Queued;
                let _is_external = self.external;
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "request is not in an idle submittable state".to_string(),
            )),
        }
    }

    fn cancel(&mut self, req: Option<&vlc_preparser_req>) -> usize {
        let mut cancelled = 0usize;
        if let Some(target) = req {
            if let Some(task) = self.tasks.get_mut(&target.id)
                && task.state == VlcPreparserReqState::Queued
            {
                task.state = VlcPreparserReqState::Cancelled;
                Self::fire_ended(&task.kind, target.id, VLC_EINTR);
                cancelled = 1;
            }
            return cancelled;
        }

        let to_cancel: Vec<(u64, VlcPreparserReqKind)> = self
            .tasks
            .iter_mut()
            .filter_map(|(&id, task)| {
                if task.state == VlcPreparserReqState::Queued {
                    task.state = VlcPreparserReqState::Cancelled;
                    Some((id, task.kind.clone()))
                } else {
                    None
                }
            })
            .collect();

        for (id, kind) in to_cancel {
            Self::fire_ended(&kind, id, VLC_EINTR);
            cancelled += 1;
        }
        cancelled
    }

    fn delete(&mut self) {
        self.tasks.clear();
        self.deleted = true;
    }
}

/// Internal in-process preparser backend constructor (`vlc_preparser_internal_New`).
pub fn vlc_preparser_internal_New(
    _parent: &vlc_object_t,
    cfg: &vlc_preparser_cfg,
) -> VlcResult<Box<dyn VlcPreparserOperations>> {
    Ok(Box::new(PreparserBackend::new(false, cfg)?))
}

/// External out-of-process preparser backend constructor (`vlc_preparser_external_New`).
pub fn vlc_preparser_external_New(
    _parent: &vlc_object_t,
    cfg: &vlc_preparser_cfg,
) -> VlcResult<Box<dyn VlcPreparserOperations>> {
    Ok(Box::new(PreparserBackend::new(true, cfg)?))
}

/// Helper implementing `vlc_preparser_New` with explicit platform external-process support.
pub fn vlc_preparser_new_with_external_support(
    obj: &vlc_object_t,
    cfg: &vlc_preparser_cfg,
    external_supported: bool,
) -> VlcResult<vlc_preparser_t> {
    let external_process = if external_supported {
        // Must reflect cfg->external_process: forcing this to true would cause
        // vlc-preparser child processes to spawn further children, resulting in
        // an infinite fork bomb.
        cfg.external_process
    } else {
        if cfg.external_process {
            obj.msg_err("external preparser requested on unsupported platform");
            return Err(VlcError::Unsupported(
                "external preparser requested on unsupported platform".to_string(),
            ));
        }
        false
    };

    let ops = if external_process {
        vlc_preparser_external_New(obj, cfg)?
    } else {
        vlc_preparser_internal_New(obj, cfg)?
    };

    Ok(vlc_preparser_t {
        external_process,
        ops,
    })
}

/// Construct a preparser with a caller-supplied backend operations implementation.
pub fn vlc_preparser_new_with_ops(
    external_process: bool,
    ops: Box<dyn VlcPreparserOperations>,
) -> vlc_preparser_t {
    vlc_preparser_t {
        external_process,
        ops,
    }
}

/// Create a preparser object (`vlc_preparser_New` in `src/preparser/preparser.c`).
pub fn vlc_preparser_New(
    obj: &vlc_object_t,
    cfg: &vlc_preparser_cfg,
) -> VlcResult<vlc_preparser_t> {
    vlc_preparser_new_with_external_support(obj, cfg, HAVE_VLC_EXTERNAL_PREPARSER)
}

/// Create a parse/fetch request (`vlc_preparser_req_NewParse`).
pub fn vlc_preparser_req_NewParse(
    preparser: &mut vlc_preparser_t,
    item: Arc<InputItem>,
    type_option: i32,
    cbs: vlc_preparser_cbs,
) -> VlcResult<vlc_preparser_req> {
    preparser.ops.req_new_parse(item, type_option, cbs)
}

/// Create a thumbnail generation request (`vlc_preparser_req_NewThumbnail`).
pub fn vlc_preparser_req_NewThumbnail(
    preparser: &mut vlc_preparser_t,
    item: Arc<InputItem>,
    thumb_arg: Option<&vlc_thumbnailer_arg>,
    cbs: vlc_thumbnailer_cbs,
) -> VlcResult<vlc_preparser_req> {
    preparser.ops.req_new_thumbnail(item, thumb_arg, cbs)
}

/// Create a thumbnail-to-files generation request (`vlc_preparser_req_NewThumbnailToFiles`).
pub fn vlc_preparser_req_NewThumbnailToFiles(
    preparser: &mut vlc_preparser_t,
    item: Arc<InputItem>,
    thumb_arg: Option<&vlc_thumbnailer_arg>,
    outputs: &[vlc_thumbnailer_output],
    cbs: vlc_thumbnailer_to_files_cbs,
) -> VlcResult<vlc_preparser_req> {
    preparser
        .ops
        .req_new_thumbnail_to_files(item, thumb_arg, outputs, cbs)
}

/// Submit a request (`vlc_preparser_Submit`).
///
/// Enforces the `!req.submitted` guard and rolls back `req.submitted = false`
/// if the underlying `ops.submit` returns an error.
pub fn vlc_preparser_Submit(
    preparser: &mut vlc_preparser_t,
    req: &mut vlc_preparser_req,
) -> VlcResult<()> {
    if req.released {
        return Err(VlcError::InvalidArg(
            "cannot submit a released preparser request".to_string(),
        ));
    }
    if req.submitted {
        return Err(VlcError::InvalidArg(
            "preparser request has already been submitted".to_string(),
        ));
    }

    req.submitted = true;
    let res = preparser.ops.submit(req);
    if res.is_err() {
        req.submitted = false;
    }
    res
}

/// Cancel a specific request, or all pending/running requests when `req` is `None` (`vlc_preparser_Cancel`).
pub fn vlc_preparser_Cancel(
    preparser: &mut vlc_preparser_t,
    req: Option<&vlc_preparser_req>,
) -> usize {
    preparser.ops.cancel(req)
}

/// Delete a preparser instance (`vlc_preparser_Delete`).
pub fn vlc_preparser_Delete(mut preparser: vlc_preparser_t) {
    preparser.ops.delete();
}

/// Get the input item associated with a request (`vlc_preparser_req_GetItem`).
pub fn vlc_preparser_req_GetItem(req: &vlc_preparser_req) -> &Arc<InputItem> {
    req.ops.get_item(req)
}

/// Release a preparser request handle (`vlc_preparser_req_Release`).
pub fn vlc_preparser_req_Release(req: &mut vlc_preparser_req) {
    if !req.released {
        req.ops.release(req.id);
        req.released = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noop_parse_cbs(ended: Arc<Mutex<Vec<(u64, i32)>>>) -> vlc_preparser_cbs {
        vlc_preparser_cbs {
            on_ended: Arc::new(move |id, status| {
                ended.lock().unwrap().push((id, status));
            }),
            on_subtree_added: None,
            on_attachments_added: None,
        }
    }

    #[test]
    fn new_dispatches_internal_external_and_unsupported_platform() {
        let obj = VlcObject::new("test");
        let internal_cfg = vlc_preparser_cfg::default();
        let internal = vlc_preparser_New(&obj, &internal_cfg).expect("internal preparser");
        assert!(!internal.external_process);
        vlc_preparser_Delete(internal);

        let external_cfg = vlc_preparser_cfg {
            external_process: true,
            ..Default::default()
        };
        let err = vlc_preparser_new_with_external_support(&obj, &external_cfg, false)
            .err()
            .expect("unsupported platform must fail");
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(
            obj.errors.lock().unwrap().last().map(String::as_str),
            Some("external preparser requested on unsupported platform")
        );

        let external = vlc_preparser_new_with_external_support(&obj, &external_cfg, true)
            .expect("supported external preparser");
        assert!(external.external_process);
        vlc_preparser_Delete(external);
    }

    #[test]
    fn submit_enforces_guard_and_rolls_back_on_backend_failure() {
        struct FailingSubmitOps;
        impl VlcPreparserOperations for FailingSubmitOps {
            fn req_new_parse(
                &mut self,
                item: Arc<InputItem>,
                type_option: i32,
                cbs: vlc_preparser_cbs,
            ) -> VlcResult<vlc_preparser_req> {
                Ok(vlc_preparser_req {
                    id: 42,
                    item,
                    kind: VlcPreparserReqKind::Parse { type_option, cbs },
                    submitted: false,
                    released: false,
                    ops: Box::new(DefaultReqOps {
                        released_flag: Arc::new(Mutex::new(false)),
                    }),
                })
            }
            fn req_new_thumbnail(
                &mut self,
                _item: Arc<InputItem>,
                _thumb_arg: Option<&vlc_thumbnailer_arg>,
                _cbs: vlc_thumbnailer_cbs,
            ) -> VlcResult<vlc_preparser_req> {
                Err(VlcError::Unsupported("unused".to_string()))
            }
            fn req_new_thumbnail_to_files(
                &mut self,
                _item: Arc<InputItem>,
                _thumb_arg: Option<&vlc_thumbnailer_arg>,
                _outputs: &[vlc_thumbnailer_output],
                _cbs: vlc_thumbnailer_to_files_cbs,
            ) -> VlcResult<vlc_preparser_req> {
                Err(VlcError::Unsupported("unused".to_string()))
            }
            fn submit(&mut self, _req: &mut vlc_preparser_req) -> VlcResult<()> {
                Err(VlcError::Generic("queue full".to_string()))
            }
            fn cancel(&mut self, _req: Option<&vlc_preparser_req>) -> usize {
                0
            }
            fn delete(&mut self) {}
        }

        let ended = Arc::new(Mutex::new(Vec::new()));
        let mut p = vlc_preparser_new_with_ops(false, Box::new(FailingSubmitOps));
        let item = Arc::new(InputItem::new("file:///sample.mkv", "sample"));
        let mut req = vlc_preparser_req_NewParse(
            &mut p,
            item,
            VLC_PREPARSER_TYPE_PARSE,
            noop_parse_cbs(ended),
        )
        .unwrap();
        assert_eq!(vlc_preparser_req_GetItem(&req).uri, "file:///sample.mkv");

        // Backend failure must reset `submitted` back to false.
        assert!(vlc_preparser_Submit(&mut p, &mut req).is_err());
        assert!(!req.submitted);

        // Normal backend succeeds on first submit and rejects duplicate submit.
        let obj = VlcObject::default();
        let mut normal = vlc_preparser_New(&obj, &vlc_preparser_cfg::default()).unwrap();
        let mut req2 = vlc_preparser_req_NewParse(
            &mut normal,
            Arc::new(InputItem::new("file:///a.mp4", "a")),
            VLC_PREPARSER_TYPE_PARSE,
            noop_parse_cbs(Arc::new(Mutex::new(Vec::new()))),
        )
        .unwrap();
        assert!(vlc_preparser_Submit(&mut normal, &mut req2).is_ok());
        assert!(req2.submitted);
        assert!(vlc_preparser_Submit(&mut normal, &mut req2).is_err());
        vlc_preparser_req_Release(&mut req);
        vlc_preparser_req_Release(&mut req2);
        vlc_preparser_Delete(normal);
        vlc_preparser_Delete(p);
    }

    #[test]
    fn cancel_single_and_all_fires_on_ended_once_with_eintr() {
        let obj = VlcObject::default();
        let mut p = vlc_preparser_New(&obj, &vlc_preparser_cfg::default()).unwrap();
        let ended = Arc::new(Mutex::new(Vec::new()));

        let mut req1 = vlc_preparser_req_NewParse(
            &mut p,
            Arc::new(InputItem::new("file:///1.mp4", "1")),
            VLC_PREPARSER_TYPE_PARSE,
            noop_parse_cbs(ended.clone()),
        )
        .unwrap();
        let mut req2 = vlc_preparser_req_NewParse(
            &mut p,
            Arc::new(InputItem::new("file:///2.mp4", "2")),
            VLC_PREPARSER_TYPE_PARSE,
            noop_parse_cbs(ended.clone()),
        )
        .unwrap();
        let mut unsubmitted = vlc_preparser_req_NewParse(
            &mut p,
            Arc::new(InputItem::new("file:///3.mp4", "3")),
            VLC_PREPARSER_TYPE_PARSE,
            noop_parse_cbs(ended.clone()),
        )
        .unwrap();

        vlc_preparser_Submit(&mut p, &mut req1).unwrap();
        vlc_preparser_Submit(&mut p, &mut req2).unwrap();

        // Cancel single request.
        assert_eq!(vlc_preparser_Cancel(&mut p, Some(&req1)), 1);
        assert_eq!(vlc_preparser_Cancel(&mut p, Some(&req1)), 0);
        // Cancelling unsubmitted request is a no-op.
        assert_eq!(vlc_preparser_Cancel(&mut p, Some(&unsubmitted)), 0);
        // Cancel all remaining queued requests (`None` = NULL).
        assert_eq!(vlc_preparser_Cancel(&mut p, None), 1);

        let log = ended.lock().unwrap();
        assert_eq!(log.as_slice(), &[(req1.id, VLC_EINTR), (req2.id, VLC_EINTR)]);

        vlc_preparser_req_Release(&mut req1);
        vlc_preparser_req_Release(&mut req2);
        vlc_preparser_req_Release(&mut unsubmitted);
        vlc_preparser_Delete(p);
    }

    #[test]
    fn thumbnail_and_thumbnail_to_files_dispatch_and_validation() {
        let obj = VlcObject::default();
        let cfg = vlc_preparser_cfg {
            types: VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            ..Default::default()
        };
        let mut p = vlc_preparser_New(&obj, &cfg).unwrap();
        let item = Arc::new(InputItem::new("file:///video.mp4", "video"));
        let thumb_ended = Arc::new(Mutex::new(Vec::new()));
        let file_ended = Arc::new(Mutex::new(Vec::new()));

        let arg = vlc_thumbnailer_arg {
            seek: VlcThumbnailerSeek {
                kind: VlcThumbnailerSeekType::Time,
                time: vlc_tick_from_sec(5),
                pos: 0.0,
                speed: VlcThumbnailerSeekSpeed::Fast,
            },
            hw_dec: false,
        };

        let mut thumb_req = vlc_preparser_req_NewThumbnail(
            &mut p,
            item.clone(),
            Some(&arg),
            vlc_thumbnailer_cbs {
                on_ended: {
                    let thumb_ended = thumb_ended.clone();
                    Arc::new(move |id, status, pic| {
                        thumb_ended.lock().unwrap().push((id, status, pic.is_some()));
                    })
                },
            },
        )
        .unwrap();

        // Empty outputs slice must fail validation per `output_count > 0`.
        assert!(vlc_preparser_req_NewThumbnailToFiles(
            &mut p,
            item.clone(),
            Some(&arg),
            &[],
            vlc_thumbnailer_to_files_cbs {
                on_ended: Arc::new(|_, _, _| {}),
            },
        )
        .is_err());

        let outputs = [vlc_thumbnailer_output {
            format: vlc_thumbnailer_format::Png,
            width: 320,
            height: 180,
            crop: true,
            file_path: "/tmp/thumb.png".to_string(),
            creat_mode: 0o644,
        }];

        let mut files_req = vlc_preparser_req_NewThumbnailToFiles(
            &mut p,
            item,
            Some(&arg),
            &outputs,
            vlc_thumbnailer_to_files_cbs {
                on_ended: {
                    let file_ended = file_ended.clone();
                    Arc::new(move |id, status, _| {
                        file_ended.lock().unwrap().push((id, status));
                    })
                },
            },
        )
        .unwrap();

        vlc_preparser_Submit(&mut p, &mut thumb_req).unwrap();
        vlc_preparser_Submit(&mut p, &mut files_req).unwrap();
        assert_eq!(vlc_preparser_Cancel(&mut p, None), 2);
        assert_eq!(thumb_ended.lock().unwrap().as_slice(), &[(thumb_req.id, VLC_EINTR, false)]);
        assert_eq!(file_ended.lock().unwrap().as_slice(), &[(files_req.id, VLC_EINTR)]);

        vlc_preparser_req_Release(&mut thumb_req);
        vlc_preparser_req_Release(&mut files_req);
        assert!(thumb_req.released);
        assert!(files_req.released);
        vlc_preparser_Delete(p);
    }
}
