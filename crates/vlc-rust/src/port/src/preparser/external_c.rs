// SPDX-License-Identifier: LGPL-2.1-or-later OR GPL-2.0-or-later
//! Pure-Rust port of `videolan/vlc` `src/preparser/external.c`.
//!
//! Upstream provenance:
//! - Source file: `src/preparser/external.c` (and companion declarations from
//!   `include/vlc_preparser.h`, `include/vlc_preparser_ipc.h`, and
//!   `src/preparser/preparser.h`)
//! - Upstream license: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Original copyright: Copyright (C) 2025 Videolabs, VideoLAN and VLC authors
//!   (Author: Gabriel Lafond Thenaille)
//!
//! Implements the external-process preparser and thumbnailer subsystem:
//! - Process pool management (`PreparserProcessPool`) with bounded worker threads
//!   and automatic process respawn on task failure.
//! - Serialization/deserialization I/O callback context (`SerdesCbsCtx`) with
//!   cooperative cancellation and deadline-based timeout tracking.
//! - Task lifecycle (`PreparserTask`, `PreparserReq`) for `Parse`, `Thumbnail`,
//!   and `ThumbnailToFiles` requests.
//! - Public facade (`ExternalPreparser`) mirroring `vlc_preparser_external_New`
//!   and `vlc_preparser_operations`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::prelude::*;

/// Executable base name for the external preparser daemon (`VLC_PREPARSER_PATH`).
pub const VLC_PREPARSER_PATH: &str = "vlc-preparser";

/// Preparser capability flags (`VLC_PREPARSER_TYPE_*`).
pub const VLC_PREPARSER_TYPE_PARSE: i32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: i32 = 0x02;
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: i32 = 0x04;
pub const VLC_PREPARSER_TYPE_THUMBNAIL: i32 = 0x08;
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: i32 = 0x10;
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: i32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Preparser request option flags (`VLC_PREPARSER_OPTION_*`).
pub const VLC_PREPARSER_OPTION_INTERACT: i32 = 0x1000;
pub const VLC_PREPARSER_OPTION_SUBITEMS: i32 = 0x2000;

/// IPC serdes stream marker flags (`VLC_PREPARSER_MSG_SERDES_TYPE_*`).
pub const VLC_PREPARSER_MSG_SERDES_TYPE_DATA: u32 = 0x1;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT: u32 = 0x2;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA: u32 = 0x4;
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT: u32 = 0x8;

/// Platform-specific executable names `(installed_name, static_build_name)`.
pub const fn preparser_executable_names(is_windows: bool) -> (&'static str, &'static str) {
    if is_windows {
        ("vlc-preparser.exe", "vlc-preparser-static.exe")
    } else {
        ("vlc-preparser", "vlc-preparser-static")
    }
}

/// Resolves the external preparser executable path matching `preparser_pool_SpawnProcess`.
///
/// When `VLC_LIB_PATH` ends with `"/modules"`, resolves `<top_builddir>/bin/<static_name>`.
/// Otherwise uses `sys_libexec_dir/<name>` if provided, falling back to `<name>`.
pub fn resolve_preparser_executable(
    lib_path: Option<&str>,
    sys_libexec_dir: Option<&str>,
    is_windows: bool,
) -> String {
    let (name, static_name) = preparser_executable_names(is_windows);

    if let Some(lp) = lib_path {
        if let Some(prefix) = lp.strip_suffix("/modules") {
            if !prefix.is_empty() {
                return format!("{prefix}/bin/{static_name}");
            }
        }
    }

    if let Some(dir) = sys_libexec_dir {
        if !dir.is_empty() {
            let trimmed = dir.trim_end_matches(['/', '\\']);
            return format!("{trimmed}/{name}");
        }
    }

    name.to_string()
}

/// Builds the CLI arguments passed to `vlc-preparser --daemon`.
pub fn build_preparser_spawn_args(timeout: VlcTick, types: i32) -> Vec<String> {
    vec![
        "--timeout-tick".to_string(),
        timeout.to_string(),
        "--types".to_string(),
        types.to_string(),
        "--daemon".to_string(),
    ]
}

/// Message direction (`enum` inside `struct vlc_preparser_msg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserMsgType {
    Req,
    Res,
}

/// Request/response kind (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserMsgReqType {
    Parse,
    Thumbnail,
    ThumbnailToFiles,
}

/// Status returned by task execution and callbacks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserStatus {
    Success,
    Timeout,
    Canceled,
    NoMem,
    GenericError,
    Code(i32),
}

impl PreparserStatus {
    /// Returns `true` when the task succeeded (`VLC_SUCCESS`).
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    /// Converts a status into a `VlcError` when non-success.
    pub fn into_error(self) -> Option<VlcError> {
        match self {
            Self::Success => None,
            Self::Timeout => Some(VlcError::Timeout),
            Self::Canceled => Some(VlcError::Generic("preparser request canceled".to_string())),
            Self::NoMem => Some(VlcError::NoMem),
            Self::GenericError => Some(VlcError::Generic("preparser failure".to_string())),
            Self::Code(code) => Some(VlcError::Generic(format!("preparser error code {code}"))),
        }
    }
}

/// Thumbnail seek target (`struct vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum ThumbnailerSeekType {
    #[default]
    None,
    Time(VlcTick),
    Pos(f64),
}

/// Thumbnail seek precision (`VLC_THUMBNAILER_SEEK_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailerSeekSpeed {
    #[default]
    Precise,
    Fast,
}

/// Thumbnailer arguments (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ThumbnailerArg {
    pub seek_type: ThumbnailerSeekType,
    pub seek_speed: ThumbnailerSeekSpeed,
    pub hw_dec: bool,
}

/// Thumbnail output image format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

/// Thumbnail output target (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ThumbnailerOutput {
    pub format: ThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: String,
    pub creat_mode: u32,
}

/// Attachment payload (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Simplified input item (`input_item_t`) holding URI, duration, and metadata.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: Option<String>,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with an optional URI.
    pub fn new(uri: Option<impl Into<String>>) -> Self {
        Self {
            uri: uri.map(Into::into),
            name: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Merges parsed metadata, name, and duration from a response item (`input_item_Update`).
    pub fn update_from(&mut self, other: &InputItem) {
        if let Some(ref name) = other.name {
            self.name = Some(name.clone());
        }
        if other.duration != VLC_TICK_INVALID {
            self.duration = other.duration;
        }
        for (k, v) in &other.meta.fields {
            self.meta.set(k.clone(), v.clone());
        }
    }
}

/// Subitem tree node (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// Rendered picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparserPicture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub data: Vec<u8>,
}

/// Request payload (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PreparserMsgReq {
    pub req_type: Option<PreparserMsgReqType>,
    pub options: i32,
    pub arg: ThumbnailerArg,
    pub outputs: Vec<ThumbnailerOutput>,
    pub uri: Option<String>,
}

/// Response payload (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq)]
pub struct PreparserMsgRes {
    pub req_type: Option<PreparserMsgReqType>,
    pub attachments: Vec<InputAttachment>,
    pub subtree: Option<InputItemNode>,
    pub pic: Option<PreparserPicture>,
    pub result: Vec<bool>,
    pub status: PreparserStatus,
    pub item: Option<InputItem>,
}

impl Default for PreparserMsgRes {
    fn default() -> Self {
        Self {
            req_type: None,
            attachments: Vec::new(),
            subtree: None,
            pic: None,
            result: Vec::new(),
            status: PreparserStatus::GenericError,
            item: None,
        }
    }
}

/// Preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct PreparserMsg {
    pub msg_type: PreparserMsgType,
    pub req_type: PreparserMsgReqType,
    pub req: PreparserMsgReq,
    pub res: PreparserMsgRes,
}

impl PreparserMsg {
    /// Initializes a message (`vlc_preparser_msg_Init`).
    pub fn init(msg_type: PreparserMsgType, req_type: PreparserMsgReqType) -> Self {
        let mut req = PreparserMsgReq::default();
        req.req_type = Some(req_type);
        let mut res = PreparserMsgRes::default();
        res.req_type = Some(req_type);
        Self {
            msg_type,
            req_type,
            req,
            res,
        }
    }

    /// Cleans message buffers while preserving its type tags (`vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        self.req = PreparserMsgReq {
            req_type: Some(self.req_type),
            ..PreparserMsgReq::default()
        };
        self.res = PreparserMsgRes {
            req_type: Some(self.req_type),
            ..PreparserMsgRes::default()
        };
    }
}

/// Error returned by serdes read/write operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SerdesIoError {
    Canceled,
    TimedOut,
    Interrupted,
    Io(String),
    Eof,
    InvalidMsg(String),
}

impl SerdesIoError {
    /// Maps a serdes I/O error into the corresponding `PreparserStatus`.
    pub fn to_status(&self) -> PreparserStatus {
        match self {
            Self::Canceled => PreparserStatus::Canceled,
            Self::TimedOut => PreparserStatus::Timeout,
            Self::Interrupted => PreparserStatus::Canceled,
            Self::Io(_) | Self::Eof | Self::InvalidMsg(_) => PreparserStatus::GenericError,
        }
    }
}

/// Abstraction over an external `vlc-preparser` child process (`struct vlc_process`).
pub trait PreparserProcess: Send {
    /// Writes bytes to the process IPC channel (`vlc_process_fd_Write`).
    fn write(&mut self, data: &[u8], timeout_ms: Option<i32>) -> Result<usize, SerdesIoError>;

    /// Reads bytes from the process IPC channel (`vlc_process_fd_Read`).
    fn read(&mut self, buf: &mut [u8], timeout_ms: Option<i32>) -> Result<usize, SerdesIoError>;

    /// Sends a kill signal without waiting (`vlc_process_Kill`).
    fn kill(&mut self);

    /// Terminates and reaps the process (`vlc_process_Terminate`).
    fn terminate(&mut self, force: bool);
}

/// Abstraction over the IPC message serializer/deserializer (`struct vlc_preparser_msg_serdes`).
pub trait PreparserMsgSerdes: Send {
    fn serialize(
        &mut self,
        msg: &PreparserMsg,
        ctx: &SerdesCbsCtx,
        process: &mut dyn PreparserProcess,
    ) -> Result<(), SerdesIoError>;

    fn deserialize(
        &mut self,
        msg: &mut PreparserMsg,
        ctx: &SerdesCbsCtx,
        process: &mut dyn PreparserProcess,
    ) -> Result<(), SerdesIoError>;
}

/// Factory creating external processes and serializers for pool worker threads.
pub trait PreparserBackendFactory: Send + Sync {
    fn spawn_process(&self, timeout: VlcTick, types: i32) -> VlcResult<Box<dyn PreparserProcess>>;
    fn create_serdes(&self, bin_data: bool) -> VlcResult<Box<dyn PreparserMsgSerdes>>;
}

/// Context passed to serdes read/write callbacks (`struct preparser_serdes_cbs_ctx`).
pub struct SerdesCbsCtx {
    pub timeout: VlcTick,
    pub start: VlcTick,
    pub canceled: Arc<AtomicBool>,
    clock: Arc<dyn Fn() -> VlcTick + Send + Sync>,
}

impl SerdesCbsCtx {
    /// Creates a new serdes callback context with a clock function.
    pub fn new(
        timeout: VlcTick,
        start: VlcTick,
        canceled: Arc<AtomicBool>,
        clock: Arc<dyn Fn() -> VlcTick + Send + Sync>,
    ) -> Self {
        Self {
            timeout,
            start,
            canceled,
            clock,
        }
    }

    /// Checks whether the request has been canceled (`serdes_cbs_IsCanceled`).
    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    /// Normalizes a raw I/O result (`serdes_cbs_Result`): converts `Interrupted` into
    /// `Canceled` when the request's canceled flag is set.
    pub fn check_result(&self, res: Result<usize, SerdesIoError>) -> Result<usize, SerdesIoError> {
        match res {
            Err(SerdesIoError::Interrupted) if self.is_canceled() => Err(SerdesIoError::Canceled),
            other => other,
        }
    }

    /// Computes remaining timeout in milliseconds (`MS_FROM_VLC_TICK(timeout - elapsed)`).
    pub fn remaining_timeout_ms(&self) -> Result<Option<i32>, SerdesIoError> {
        if self.timeout == VLC_TICK_INVALID {
            return Ok(None);
        }
        let elapsed = (self.clock)().saturating_sub(self.start);
        if elapsed >= self.timeout {
            return Err(SerdesIoError::TimedOut);
        }
        let rem_ms = ms_from_vlc_tick(self.timeout - elapsed).clamp(0, i32::MAX as i64) as i32;
        Ok(Some(rem_ms))
    }

    /// `write_cbs` equivalent: verifies non-canceled & deadline, writes, and normalizes EINTR.
    pub fn write(
        &self,
        process: &mut dyn PreparserProcess,
        data: &[u8],
    ) -> Result<usize, SerdesIoError> {
        if self.is_canceled() {
            return Err(SerdesIoError::Canceled);
        }
        let timeout_ms = self.remaining_timeout_ms()?;
        let res = process.write(data, timeout_ms);
        self.check_result(res)
    }

    /// `read_cbs` equivalent: verifies non-canceled & deadline, reads, and normalizes EINTR.
    pub fn read(
        &self,
        process: &mut dyn PreparserProcess,
        buf: &mut [u8],
    ) -> Result<usize, SerdesIoError> {
        if self.is_canceled() {
            return Err(SerdesIoError::Canceled);
        }
        let timeout_ms = self.remaining_timeout_ms()?;
        let res = process.read(buf, timeout_ms);
        self.check_result(res)
    }
}

/// Default monotonic tick clock anchored at a process-wide instant.
pub fn default_tick_clock() -> Arc<dyn Fn() -> VlcTick + Send + Sync> {
    let origin = Instant::now();
    Arc::new(move || {
        let elapsed = origin.elapsed();
        let micros = elapsed.as_micros().min(i64::MAX as u128 - 1) as i64;
        VLC_TICK_0.saturating_add(micros)
    })
}

/// Callbacks for parse requests (`struct vlc_preparser_cbs`).
#[derive(Clone)]
pub struct PreparserCbs {
    pub on_ended: Arc<dyn Fn(&PreparserReq, PreparserStatus) + Send + Sync>,
    pub on_subtree_added: Option<Arc<dyn Fn(&PreparserReq, InputItemNode) + Send + Sync>>,
    pub on_attachments_added: Option<Arc<dyn Fn(&PreparserReq, &[InputAttachment]) + Send + Sync>>,
}

/// Callbacks for thumbnail requests (`struct vlc_thumbnailer_cbs`).
#[derive(Clone)]
pub struct ThumbnailerCbs {
    pub on_ended: Arc<dyn Fn(&PreparserReq, PreparserStatus, Option<&PreparserPicture>) + Send + Sync>,
}

/// Callbacks for thumbnail-to-files requests (`struct vlc_thumbnailer_to_files_cbs`).
#[derive(Clone)]
pub struct ThumbnailerToFilesCbs {
    pub on_ended: Arc<dyn Fn(&PreparserReq, PreparserStatus, &[bool]) + Send + Sync>,
}

#[derive(Clone)]
enum PreparserTaskCbs {
    Parser(PreparserCbs),
    Thumbnailer(ThumbnailerCbs),
    ThumbnailerToFiles(ThumbnailerToFilesCbs),
}

struct PreparserTaskState {
    req_msg: PreparserMsg,
    res_msg: PreparserMsg,
}

/// Internal task backing a `PreparserReq` (`struct preparser_task`).
pub struct PreparserTask {
    id: u64,
    req_type: PreparserMsgReqType,
    item: Arc<Mutex<InputItem>>,
    canceled: Arc<AtomicBool>,
    submitted: AtomicBool,
    cbs: PreparserTaskCbs,
    state: Mutex<PreparserTaskState>,
}

impl PreparserTask {
    fn new(
        id: u64,
        item: Arc<Mutex<InputItem>>,
        req_type: PreparserMsgReqType,
        cbs: PreparserTaskCbs,
    ) -> Arc<Self> {
        let mut req_msg = PreparserMsg::init(PreparserMsgType::Req, req_type);
        if let Ok(guard) = item.lock() {
            req_msg.req.uri = guard.uri.clone();
        }
        let res_msg = PreparserMsg::init(PreparserMsgType::Res, req_type);
        Arc::new(Self {
            id,
            req_type,
            item,
            canceled: Arc::new(AtomicBool::new(false)),
            submitted: AtomicBool::new(false),
            cbs,
            state: Mutex::new(PreparserTaskState { req_msg, res_msg }),
        })
    }

    fn exec_callback(self: &Arc<Self>, status: PreparserStatus) {
        let req_handle = PreparserReq {
            task: Arc::clone(self),
        };

        let (subtree, attachments, pic, result_flags, final_status) = {
            let mut state = self.state.lock().expect("task state mutex poisoned");
            if status != PreparserStatus::Success {
                // Canceled or failed requests can have partial/complete reply data; reset cleanly.
                state.res_msg.clean();
                state.res_msg.res.status = status;
                if let Ok(item_guard) = self.item.lock() {
                    state.res_msg.res.item = Some(item_guard.clone());
                }
            } else if let Some(ref updated) = state.res_msg.res.item {
                if let Ok(mut item_guard) = self.item.lock() {
                    item_guard.update_from(updated);
                }
            }

            let subtree = state.res_msg.res.subtree.take();
            let attachments = std::mem::take(&mut state.res_msg.res.attachments);
            let pic = state.res_msg.res.pic.take();
            let result_flags = std::mem::take(&mut state.res_msg.res.result);
            let final_status = state.res_msg.res.status;
            (subtree, attachments, pic, result_flags, final_status)
        };

        match &self.cbs {
            PreparserTaskCbs::Parser(cbs) => {
                if let (Some(on_subtree), Some(tree)) = (&cbs.on_subtree_added, subtree) {
                    on_subtree(&req_handle, tree);
                }
                if let Some(on_attach) = &cbs.on_attachments_added {
                    if !attachments.is_empty() {
                        on_attach(&req_handle, &attachments);
                    }
                }
                (cbs.on_ended)(&req_handle, final_status);
            }
            PreparserTaskCbs::Thumbnailer(cbs) => {
                (cbs.on_ended)(&req_handle, final_status, pic.as_ref());
            }
            PreparserTaskCbs::ThumbnailerToFiles(cbs) => {
                (cbs.on_ended)(&req_handle, final_status, &result_flags);
            }
        }
    }

    fn run(
        &self,
        process: &mut dyn PreparserProcess,
        serdes: &mut dyn PreparserMsgSerdes,
        timeout: VlcTick,
        clock: &Arc<dyn Fn() -> VlcTick + Send + Sync>,
    ) -> PreparserStatus {
        let start = clock();
        let serdes_ctx = SerdesCbsCtx::new(
            timeout,
            start,
            Arc::clone(&self.canceled),
            Arc::clone(clock),
        );

        let req_snapshot = {
            let state = self.state.lock().expect("task state mutex poisoned");
            state.req_msg.clone()
        };

        if let Err(err) = serdes.serialize(&req_snapshot, &serdes_ctx, process) {
            return err.to_status();
        }

        let mut res_msg = PreparserMsg::init(PreparserMsgType::Res, self.req_type);
        if let Err(err) = serdes.deserialize(&mut res_msg, &serdes_ctx, process) {
            return err.to_status();
        }

        let mut state = self.state.lock().expect("task state mutex poisoned");
        state.res_msg = res_msg;
        PreparserStatus::Success
    }
}

/// Opaque request handle (`struct vlc_preparser_req`).
#[derive(Clone)]
pub struct PreparserReq {
    task: Arc<PreparserTask>,
}

impl PreparserReq {
    /// Returns the request ID.
    pub fn id(&self) -> u64 {
        self.task.id
    }

    /// Returns the request kind.
    pub fn req_type(&self) -> PreparserMsgReqType {
        self.task.req_type
    }

    /// Returns a handle to the underlying `InputItem` (`vlc_preparser_req_GetItem`).
    pub fn item(&self) -> Arc<Mutex<InputItem>> {
        Arc::clone(&self.task.item)
    }

    /// Returns `true` if this request has already been submitted.
    pub fn is_submitted(&self) -> bool {
        self.task.submitted.load(Ordering::Acquire)
    }

    /// Returns `true` if this request was canceled.
    pub fn is_canceled(&self) -> bool {
        self.task.canceled.load(Ordering::Acquire)
    }
}

struct ThreadRecord {
    id: usize,
    stopped: bool,
    process_kill: Arc<Mutex<Option<Box<dyn FnMut() + Send>>>>,
    handle: Option<JoinHandle<()>>,
}

struct PoolInner {
    max_threads: usize,
    threads: Vec<ThreadRecord>,
    nthreads: usize,
    nthreads_stopped: usize,
    unfinished: usize,
    running: Vec<Arc<PreparserTask>>,
    queue: VecDeque<Arc<PreparserTask>>,
    closing: bool,
    timeout: VlcTick,
    types: i32,
    next_thread_id: usize,
}

/// Worker pool managing external `vlc-preparser` processes (`struct preparser_process_pool`).
pub struct PreparserProcessPool {
    inner: Mutex<PoolInner>,
    queue_wait: Condvar,
    factory: Arc<dyn PreparserBackendFactory>,
    clock: Arc<dyn Fn() -> VlcTick + Send + Sync>,
}

impl PreparserProcessPool {
    /// Creates and primes a process pool (`preparser_pool_New`).
    pub fn new(
        max_threads: usize,
        timeout: VlcTick,
        types: i32,
        factory: Arc<dyn PreparserBackendFactory>,
        clock: Arc<dyn Fn() -> VlcTick + Send + Sync>,
    ) -> VlcResult<Arc<Self>> {
        if max_threads == 0 {
            return Err(VlcError::InvalidArg("max_threads must be > 0".to_string()));
        }

        let pool = Arc::new(Self {
            inner: Mutex::new(PoolInner {
                max_threads,
                threads: Vec::new(),
                nthreads: 0,
                nthreads_stopped: 0,
                unfinished: 0,
                running: Vec::new(),
                queue: VecDeque::new(),
                closing: false,
                timeout,
                types,
                next_thread_id: 1,
            }),
            queue_wait: Condvar::new(),
            factory,
            clock,
        });

        // Spawn one initial thread so submit starts ready.
        {
            let mut inner = pool.inner.lock().expect("pool mutex poisoned");
            Self::spawn_thread_locked(&pool, &mut inner)?;
        }

        Ok(pool)
    }

    fn spawn_thread_locked(pool: &Arc<Self>, inner: &mut PoolInner) -> VlcResult<()> {
        if inner.nthreads >= inner.max_threads {
            return Err(VlcError::Generic("max_threads reached".to_string()));
        }

        let serdes = pool.factory.create_serdes(true)?;
        let process = pool.factory.spawn_process(inner.timeout, inner.types)?;
        let thread_id = inner.next_thread_id;
        inner.next_thread_id += 1;

        let process_slot = Arc::new(Mutex::new(Some(process)));
        let kill_slot = Arc::clone(&process_slot);
        let process_kill: Arc<Mutex<Option<Box<dyn FnMut() + Send>>>> =
            Arc::new(Mutex::new(Some(Box::new(move || {
                if let Ok(mut guard) = kill_slot.lock() {
                    if let Some(proc_ref) = guard.as_mut() {
                        proc_ref.kill();
                    }
                }
            }))));

        let pool_weak = Arc::downgrade(pool);
        let handle = thread::Builder::new()
            .name(format!("vlc-pool-run-{thread_id}"))
            .spawn(move || {
                if let Some(pool_arc) = pool_weak.upgrade() {
                    pool_arc.run_worker(thread_id, process_slot, serdes);
                }
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn pool thread: {e}")))?;

        inner.nthreads += 1;
        inner.threads.push(ThreadRecord {
            id: thread_id,
            stopped: false,
            process_kill,
            handle: Some(handle),
        });
        Ok(())
    }

    fn join_stopped_threads_locked<'a>(
        &'a self,
        mut inner: std::sync::MutexGuard<'a, PoolInner>,
    ) -> std::sync::MutexGuard<'a, PoolInner> {
        if inner.nthreads_stopped == 0 {
            return inner;
        }
        let mut to_join = Vec::new();
        let mut remaining = Vec::with_capacity(inner.threads.len());
        let mut joined_count = 0usize;
        for rec in std::mem::take(&mut inner.threads) {
            if rec.stopped {
                joined_count += 1;
                to_join.push(rec);
            } else {
                remaining.push(rec);
            }
        }
        inner.nthreads_stopped = inner.nthreads_stopped.saturating_sub(joined_count);
        inner.threads = remaining;
        drop(inner);

        for mut rec in to_join {
            if let Some(handle) = rec.handle.take() {
                let _ = handle.join();
            }
        }
        self.inner.lock().expect("pool mutex poisoned")
    }

    fn queue_take(&self) -> Option<Arc<PreparserTask>> {
        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        while !inner.closing && inner.queue.is_empty() {
            inner = self.queue_wait.wait(inner).expect("pool condvar poisoned");
        }
        if inner.closing {
            return None;
        }
        let task = inner.queue.pop_front()?;
        inner.running.push(Arc::clone(&task));
        Some(task)
    }

    fn run_worker(
        &self,
        thread_id: usize,
        process_slot: Arc<Mutex<Option<Box<dyn PreparserProcess>>>>,
        mut serdes: Box<dyn PreparserMsgSerdes>,
    ) {
        while let Some(task) = self.queue_take() {
            let timeout = {
                let inner = self.inner.lock().expect("pool mutex poisoned");
                inner.timeout
            };

            let mut status = {
                let mut proc_guard = process_slot.lock().expect("process slot poisoned");
                match proc_guard.as_mut() {
                    Some(proc_ref) => {
                        task.run(proc_ref.as_mut(), serdes.as_mut(), timeout, &self.clock)
                    }
                    None => PreparserStatus::GenericError,
                }
            };

            {
                let mut inner = self.inner.lock().expect("pool mutex poisoned");
                if task.canceled.load(Ordering::Acquire) {
                    status = PreparserStatus::Canceled;
                }
                inner.running.retain(|t| t.id != task.id);
            }

            // Invoke callback outside pool lock to prevent lock-order inversions.
            task.exec_callback(status);

            let (closing, types) = {
                let mut inner = self.inner.lock().expect("pool mutex poisoned");
                inner.unfinished = inner.unfinished.saturating_sub(1);
                (inner.closing, inner.types)
            };

            if closing {
                break;
            }
            if status == PreparserStatus::Success {
                continue;
            }

            // Task failed or timed out: terminate current process and spawn a fresh one.
            {
                let mut proc_guard = process_slot.lock().expect("process slot poisoned");
                if let Some(mut old_proc) = proc_guard.take() {
                    old_proc.terminate(true);
                }
            }
            match self.factory.spawn_process(timeout, types) {
                Ok(new_proc) => {
                    let mut proc_guard = process_slot.lock().expect("process slot poisoned");
                    *proc_guard = Some(new_proc);
                }
                Err(_) => break,
            }
        }

        // Terminate any remaining process on worker exit.
        {
            let mut proc_guard = process_slot.lock().expect("process slot poisoned");
            if let Some(mut proc_ref) = proc_guard.take() {
                proc_ref.terminate(false);
            }
        }

        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        inner.nthreads = inner.nthreads.saturating_sub(1);
        inner.nthreads_stopped += 1;
        if let Some(rec) = inner.threads.iter_mut().find(|r| r.id == thread_id) {
            rec.stopped = true;
        }
    }

    /// Submits a task to the pool queue (`preparser_pool_Submit`).
    pub fn submit(self: &Arc<Self>, task: Arc<PreparserTask>) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        if inner.closing {
            return Err(VlcError::Generic("preparser pool is closing".to_string()));
        }

        inner = self.join_stopped_threads_locked(inner);

        if inner.closing {
            return Err(VlcError::Generic("preparser pool is closing".to_string()));
        }

        if inner.nthreads == 0 {
            Self::spawn_thread_locked(self, &mut inner)?;
        }

        inner.queue.push_back(task);
        inner.unfinished += 1;
        self.queue_wait.notify_one();

        if inner.unfinished > inner.nthreads && inner.nthreads < inner.max_threads {
            let _ = Self::spawn_thread_locked(self, &mut inner);
        }

        Ok(())
    }

    /// Cancels a specific request or all requests when `target_id` is `None` (`preparser_pool_Cancel`).
    pub fn cancel(&self, target_id: Option<u64>) -> usize {
        let mut canceled_queued = Vec::new();
        let mut count = 0usize;

        {
            let mut inner = self.inner.lock().expect("pool mutex poisoned");
            let mut kept = VecDeque::with_capacity(inner.queue.len());
            let mut found_specific = false;

            while let Some(task) = inner.queue.pop_front() {
                if !found_specific && (target_id.is_none() || target_id == Some(task.id)) {
                    count += 1;
                    inner.unfinished = inner.unfinished.saturating_sub(1);
                    task.canceled.store(true, Ordering::Release);
                    canceled_queued.push(task);
                    if target_id.is_some() {
                        found_specific = true;
                    }
                } else {
                    kept.push_back(task);
                }
            }
            inner.queue = kept;

            if !found_specific {
                for task in &inner.running {
                    if target_id.is_none() || target_id == Some(task.id) {
                        count += 1;
                        task.canceled.store(true, Ordering::Release);
                        if target_id.is_some() {
                            break;
                        }
                    }
                }
            }
        }

        for task in canceled_queued {
            task.exec_callback(PreparserStatus::Canceled);
        }

        count
    }

    /// Shuts down and joins all pool worker threads (`preparser_pool_Delete`).
    pub fn delete(&self) {
        let handles = {
            let mut inner = self.inner.lock().expect("pool mutex poisoned");
            if inner.closing {
                return;
            }
            inner.closing = true;
            self.queue_wait.notify_all();

            for rec in &inner.threads {
                if let Ok(mut kill_guard) = rec.process_kill.lock() {
                    if let Some(kill_fn) = kill_guard.as_mut() {
                        kill_fn();
                    }
                }
            }

            let mut handles = Vec::new();
            for rec in &mut inner.threads {
                if let Some(h) = rec.handle.take() {
                    handles.push(h);
                }
            }
            handles
        };

        for handle in handles {
            let _ = handle.join();
        }
    }

    /// Returns a snapshot of `(nthreads, unfinished)` for inspection.
    pub fn stats(&self) -> (usize, usize) {
        let inner = self.inner.lock().expect("pool mutex poisoned");
        (inner.nthreads, inner.unfinished)
    }
}

/// Configuration passed to `ExternalPreparser::new` (`struct vlc_preparser_cfg`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparserCfg {
    pub types: i32,
    pub max_parser_threads: usize,
    pub max_thumbnailer_threads: usize,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for PreparserCfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: vlc_tick_from_ms(5_000),
            external_process: true,
        }
    }
}

/// External-process preparser controller (`struct preparser_sys` + `vlc_preparser_external_New`).
pub struct ExternalPreparser {
    current_id: AtomicU64,
    pool_preparser: Option<Arc<PreparserProcessPool>>,
    pool_thumbnailer: Option<Arc<PreparserProcessPool>>,
}

impl ExternalPreparser {
    /// Creates a new external preparser (`vlc_preparser_external_New`).
    pub fn new(
        cfg: &PreparserCfg,
        factory: Arc<dyn PreparserBackendFactory>,
    ) -> VlcResult<Self> {
        Self::with_clock(cfg, factory, default_tick_clock())
    }

    /// Creates a new external preparser with an injectable monotonic clock.
    pub fn with_clock(
        cfg: &PreparserCfg,
        factory: Arc<dyn PreparserBackendFactory>,
        clock: Arc<dyn Fn() -> VlcTick + Send + Sync>,
    ) -> VlcResult<Self> {
        let pool_preparser = if (cfg.types & VLC_PREPARSER_TYPE_PARSE) != 0 {
            let nprocess = cfg.max_parser_threads.max(1);
            Some(PreparserProcessPool::new(
                nprocess,
                cfg.timeout,
                cfg.types,
                Arc::clone(&factory),
                Arc::clone(&clock),
            )?)
        } else {
            None
        };

        let pool_thumbnailer = if (cfg.types
            & (VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES))
            != 0
        {
            let nprocess = cfg.max_thumbnailer_threads.max(1);
            match PreparserProcessPool::new(
                nprocess,
                cfg.timeout,
                cfg.types,
                factory,
                clock,
            ) {
                Ok(pool) => Some(pool),
                Err(err) => {
                    if let Some(ref p) = pool_preparser {
                        p.cancel(None);
                        p.delete();
                    }
                    return Err(err);
                }
            }
        } else {
            None
        };

        Ok(Self {
            current_id: AtomicU64::new(1),
            pool_preparser,
            pool_thumbnailer,
        })
    }

    /// Creates an idle parse request (`preparser_req_NewParse`).
    pub fn req_new_parse(
        &self,
        item: Arc<Mutex<InputItem>>,
        options: i32,
        cbs: PreparserCbs,
    ) -> VlcResult<PreparserReq> {
        if self.pool_preparser.is_none() {
            return Err(VlcError::Unsupported(
                "preparser parse pool not enabled in cfg".to_string(),
            ));
        }
        let id = self.current_id.fetch_add(1, Ordering::Relaxed);
        let task = PreparserTask::new(
            id,
            item,
            PreparserMsgReqType::Parse,
            PreparserTaskCbs::Parser(cbs),
        );
        {
            let mut state = task.state.lock().expect("task state mutex poisoned");
            state.req_msg.req.options = options;
        }
        Ok(PreparserReq { task })
    }

    /// Creates an idle thumbnail request (`preparser_req_NewThumbnail`).
    pub fn req_new_thumbnail(
        &self,
        item: Arc<Mutex<InputItem>>,
        thumb_arg: Option<ThumbnailerArg>,
        cbs: ThumbnailerCbs,
    ) -> VlcResult<PreparserReq> {
        if self.pool_thumbnailer.is_none() {
            return Err(VlcError::Unsupported(
                "thumbnailer pool not enabled in cfg".to_string(),
            ));
        }
        let id = self.current_id.fetch_add(1, Ordering::Relaxed);
        let task = PreparserTask::new(
            id,
            item,
            PreparserMsgReqType::Thumbnail,
            PreparserTaskCbs::Thumbnailer(cbs),
        );
        if let Some(arg) = thumb_arg {
            let mut state = task.state.lock().expect("task state mutex poisoned");
            state.req_msg.req.arg = arg;
        }
        Ok(PreparserReq { task })
    }

    /// Creates an idle thumbnail-to-files request (`preparser_req_NewThumbnailToFiles`).
    pub fn req_new_thumbnail_to_files(
        &self,
        item: Arc<Mutex<InputItem>>,
        thumb_arg: Option<ThumbnailerArg>,
        outputs: Vec<ThumbnailerOutput>,
        cbs: ThumbnailerToFilesCbs,
    ) -> VlcResult<PreparserReq> {
        if self.pool_thumbnailer.is_none() {
            return Err(VlcError::Unsupported(
                "thumbnailer pool not enabled in cfg".to_string(),
            ));
        }
        let id = self.current_id.fetch_add(1, Ordering::Relaxed);
        let task = PreparserTask::new(
            id,
            item,
            PreparserMsgReqType::ThumbnailToFiles,
            PreparserTaskCbs::ThumbnailerToFiles(cbs),
        );
        {
            let mut state = task.state.lock().expect("task state mutex poisoned");
            if let Some(arg) = thumb_arg {
                state.req_msg.req.arg = arg;
            }
            state.req_msg.req.outputs = outputs;
        }
        Ok(PreparserReq { task })
    }

    /// Submits a previously created request to the matching pool (`preparser_Submit`).
    pub fn submit(&self, req: &PreparserReq) -> VlcResult<()> {
        if req
            .task
            .submitted
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(VlcError::InvalidArg("request already submitted".to_string()));
        }

        let pool = match req.task.req_type {
            PreparserMsgReqType::Parse => self.pool_preparser.as_ref(),
            PreparserMsgReqType::Thumbnail | PreparserMsgReqType::ThumbnailToFiles => {
                self.pool_thumbnailer.as_ref()
            }
        }
        .ok_or_else(|| VlcError::Unsupported("target pool not initialized".to_string()))?;

        if let Err(err) = pool.submit(Arc::clone(&req.task)) {
            req.task.submitted.store(false, Ordering::Release);
            return Err(err);
        }
        Ok(())
    }

    /// Cancels a single request or all pending/running requests (`preparser_Cancel`).
    pub fn cancel(&self, req: Option<&PreparserReq>) -> usize {
        let target_id = req.map(|r| r.id());
        let mut count = 0usize;
        if let Some(ref pool) = self.pool_preparser {
            count += pool.cancel(target_id);
        }
        if let Some(ref pool) = self.pool_thumbnailer {
            count += pool.cancel(target_id);
        }
        count
    }

    /// Cancels all requests and deletes all process pools (`preparser_Delete`).
    pub fn delete(&mut self) {
        if let Some(pool) = self.pool_preparser.take() {
            pool.cancel(None);
            pool.delete();
        }
        if let Some(pool) = self.pool_thumbnailer.take() {
            pool.cancel(None);
            pool.delete();
        }
    }
}

impl Drop for ExternalPreparser {
    fn drop(&mut self) {
        self.delete();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc;
    use std::time::Duration;

    struct MockProcess {
        fail_next_write: bool,
        terminated: Arc<AtomicBool>,
    }

    impl PreparserProcess for MockProcess {
        fn write(&mut self, data: &[u8], _timeout_ms: Option<i32>) -> Result<usize, SerdesIoError> {
            if self.fail_next_write {
                return Err(SerdesIoError::Io("simulated pipe break".to_string()));
            }
            Ok(data.len())
        }

        fn read(&mut self, buf: &mut [u8], _timeout_ms: Option<i32>) -> Result<usize, SerdesIoError> {
            Ok(buf.len())
        }

        fn kill(&mut self) {}

        fn terminate(&mut self, _force: bool) {
            self.terminated.store(true, Ordering::Release);
        }
    }

    struct MockSerdes {
        slow_delay: Option<Duration>,
        last_req: Option<PreparserMsg>,
    }

    impl PreparserMsgSerdes for MockSerdes {
        fn serialize(
            &mut self,
            msg: &PreparserMsg,
            ctx: &SerdesCbsCtx,
            process: &mut dyn PreparserProcess,
        ) -> Result<(), SerdesIoError> {
            ctx.write(process, b"REQ")?;
            self.last_req = Some(msg.clone());
            Ok(())
        }

        fn deserialize(
            &mut self,
            msg: &mut PreparserMsg,
            ctx: &SerdesCbsCtx,
            process: &mut dyn PreparserProcess,
        ) -> Result<(), SerdesIoError> {
            if let Some(delay) = self.slow_delay {
                thread::sleep(delay);
            }
            let mut buf = [0u8; 3];
            ctx.read(process, &mut buf)?;

            let req_type = self
                .last_req
                .as_ref()
                .map(|r| r.req_type)
                .unwrap_or(PreparserMsgReqType::Parse);
            *msg = PreparserMsg::init(PreparserMsgType::Res, req_type);
            msg.res.status = PreparserStatus::Success;

            match req_type {
                PreparserMsgReqType::Parse => {
                    let mut parsed = InputItem::new(Some("file:///media/song.flac"));
                    parsed.name = Some("Song Title".to_string());
                    parsed.duration = vlc_tick_from_sec(180);
                    parsed.meta.set("Artist", "VLC Test");
                    msg.res.item = Some(parsed.clone());

                    let mut root = InputItemNode::new(parsed);
                    root.children
                        .push(InputItemNode::new(InputItem::new(Some("file:///media/sub.srt"))));
                    msg.res.subtree = Some(root);
                    msg.res.attachments.push(InputAttachment {
                        name: "cover.png".to_string(),
                        mime: "image/png".to_string(),
                        description: "Album art".to_string(),
                        data: vec![1, 2, 3, 4],
                    });
                }
                PreparserMsgReqType::Thumbnail => {
                    msg.res.pic = Some(PreparserPicture {
                        width: 128,
                        height: 72,
                        chroma: VlcFourcc::from_bytes(*b"RGBA"),
                        data: vec![0xAA; 16],
                    });
                }
                PreparserMsgReqType::ThumbnailToFiles => {
                    let count = self
                        .last_req
                        .as_ref()
                        .map(|r| r.req.outputs.len())
                        .unwrap_or(0);
                    msg.res.result = (0..count).map(|i| i % 2 == 0).collect();
                }
            }
            Ok(())
        }
    }

    struct MockFactory {
        fail_first_spawn_write: AtomicBool,
        slow_delay: Option<Duration>,
        terminations: Arc<AtomicUsize>,
    }

    impl MockFactory {
        fn new() -> Self {
            Self {
                fail_first_spawn_write: AtomicBool::new(false),
                slow_delay: None,
                terminations: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    struct CountingProcess {
        inner: MockProcess,
        terminations: Arc<AtomicUsize>,
    }

    impl PreparserProcess for CountingProcess {
        fn write(&mut self, data: &[u8], timeout_ms: Option<i32>) -> Result<usize, SerdesIoError> {
            self.inner.write(data, timeout_ms)
        }

        fn read(&mut self, buf: &mut [u8], timeout_ms: Option<i32>) -> Result<usize, SerdesIoError> {
            self.inner.read(buf, timeout_ms)
        }

        fn kill(&mut self) {
            self.inner.kill();
        }

        fn terminate(&mut self, force: bool) {
            if !self.inner.terminated.swap(true, Ordering::AcqRel) {
                self.terminations.fetch_add(1, Ordering::Relaxed);
            }
            let _ = force;
        }
    }

    impl PreparserBackendFactory for MockFactory {
        fn spawn_process(
            &self,
            _timeout: VlcTick,
            _types: i32,
        ) -> VlcResult<Box<dyn PreparserProcess>> {
            let fail_write = self.fail_first_spawn_write.swap(false, Ordering::AcqRel);
            Ok(Box::new(CountingProcess {
                inner: MockProcess {
                    fail_next_write: fail_write,
                    terminated: Arc::new(AtomicBool::new(false)),
                },
                terminations: Arc::clone(&self.terminations),
            }))
        }

        fn create_serdes(&self, _bin_data: bool) -> VlcResult<Box<dyn PreparserMsgSerdes>> {
            Ok(Box::new(MockSerdes {
                slow_delay: self.slow_delay,
                last_req: None,
            }))
        }
    }

    #[test]
    fn test_preparser_executable_resolution_and_args() {
        assert_eq!(VLC_PREPARSER_PATH, "vlc-preparser");
        assert_eq!(
            resolve_preparser_executable(Some("/tmp/build/modules"), Some("/usr/libexec"), false),
            "/tmp/build/bin/vlc-preparser-static"
        );
        assert_eq!(
            resolve_preparser_executable(Some("C:/build/modules"), Some("C:/vlc"), true),
            "C:/build/bin/vlc-preparser-static.exe"
        );
        assert_eq!(
            resolve_preparser_executable(None, Some("/usr/local/libexec/vlc/"), false),
            "/usr/local/libexec/vlc/vlc-preparser"
        );
        assert_eq!(resolve_preparser_executable(None, None, true), "vlc-preparser.exe");

        let args = build_preparser_spawn_args(vlc_tick_from_ms(2500), VLC_PREPARSER_TYPE_PARSE);
        assert_eq!(
            args,
            vec!["--timeout-tick", "2500000", "--types", "1", "--daemon"]
        );
    }

    #[test]
    fn test_serdes_cbs_timeout_and_cancel() {
        let now_tick = Arc::new(AtomicU64::new(VLC_TICK_0 as u64));
        let now_clone = Arc::clone(&now_tick);
        let clock: Arc<dyn Fn() -> VlcTick + Send + Sync> =
            Arc::new(move || now_clone.load(Ordering::Acquire) as VlcTick);

        let canceled = Arc::new(AtomicBool::new(false));
        let ctx = SerdesCbsCtx::new(
            vlc_tick_from_ms(100),
            VLC_TICK_0,
            Arc::clone(&canceled),
            clock,
        );

        assert_eq!(ctx.remaining_timeout_ms(), Ok(Some(100)));
        now_tick.store((VLC_TICK_0 + vlc_tick_from_ms(40)) as u64, Ordering::Release);
        assert_eq!(ctx.remaining_timeout_ms(), Ok(Some(60)));

        // Interrupted without cancel remains Interrupted.
        assert_eq!(
            ctx.check_result(Err(SerdesIoError::Interrupted)),
            Err(SerdesIoError::Interrupted)
        );

        // Elapsed past timeout produces TimedOut.
        now_tick.store((VLC_TICK_0 + vlc_tick_from_ms(100)) as u64, Ordering::Release);
        assert_eq!(ctx.remaining_timeout_ms(), Err(SerdesIoError::TimedOut));

        // Canceled flag overrides both write/read and Interrupted normalization.
        canceled.store(true, Ordering::Release);
        assert!(ctx.is_canceled());
        assert_eq!(
            ctx.check_result(Err(SerdesIoError::Interrupted)),
            Err(SerdesIoError::Canceled)
        );
    }

    #[test]
    fn test_external_preparser_parse_and_callbacks() {
        let factory = Arc::new(MockFactory::new());
        let cfg = PreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: vlc_tick_from_sec(5),
            external_process: true,
        };
        let mut preparser = ExternalPreparser::new(&cfg, factory).expect("preparser creation");

        let item = Arc::new(Mutex::new(InputItem::new(Some("file:///media/song.flac"))));
        let (tx, rx) = mpsc::channel();
        let subtree_seen = Arc::new(AtomicBool::new(false));
        let attach_count = Arc::new(AtomicUsize::new(0));

        let subtree_flag = Arc::clone(&subtree_seen);
        let attach_flag = Arc::clone(&attach_count);

        let req = preparser
            .req_new_parse(
                Arc::clone(&item),
                VLC_PREPARSER_OPTION_SUBITEMS,
                PreparserCbs {
                    on_ended: Arc::new(move |r, status| {
                        let _ = tx.send((r.id(), status));
                    }),
                    on_subtree_added: Some(Arc::new(move |_r, node| {
                        assert_eq!(node.children.len(), 1);
                        subtree_flag.store(true, Ordering::Release);
                    })),
                    on_attachments_added: Some(Arc::new(move |_r, atts| {
                        attach_flag.store(atts.len(), Ordering::Release);
                    })),
                },
            )
            .expect("create parse request");

        preparser.submit(&req).expect("submit parse request");
        let (id, status) = rx.recv_timeout(Duration::from_secs(2)).expect("callback");
        assert_eq!(id, req.id());
        assert_eq!(status, PreparserStatus::Success);
        assert!(subtree_seen.load(Ordering::Acquire));
        assert_eq!(attach_count.load(Ordering::Acquire), 1);

        let guard = item.lock().unwrap();
        assert_eq!(guard.name.as_deref(), Some("Song Title"));
        assert_eq!(guard.duration, vlc_tick_from_sec(180));
        assert_eq!(guard.meta.get("Artist"), Some("VLC Test"));

        preparser.delete();
    }

    #[test]
    fn test_external_preparser_thumbnail_and_to_files() {
        let factory = Arc::new(MockFactory::new());
        let cfg = PreparserCfg {
            types: VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            max_parser_threads: 0,
            max_thumbnailer_threads: 2,
            timeout: vlc_tick_from_sec(5),
            external_process: true,
        };
        let mut preparser = ExternalPreparser::new(&cfg, factory).expect("preparser creation");

        let item = Arc::new(Mutex::new(InputItem::new(Some("file:///media/video.mp4"))));
        let (tx1, rx1) = mpsc::channel();
        let req1 = preparser
            .req_new_thumbnail(
                Arc::clone(&item),
                Some(ThumbnailerArg {
                    seek_type: ThumbnailerSeekType::Pos(0.5),
                    seek_speed: ThumbnailerSeekSpeed::Fast,
                    hw_dec: true,
                }),
                ThumbnailerCbs {
                    on_ended: Arc::new(move |_r, status, pic| {
                        let dims = pic.map(|p| (p.width, p.height));
                        let _ = tx1.send((status, dims));
                    }),
                },
            )
            .expect("create thumbnail req");

        preparser.submit(&req1).expect("submit thumbnail req");
        let (status1, dims) = rx1.recv_timeout(Duration::from_secs(2)).expect("thumb cb");
        assert_eq!(status1, PreparserStatus::Success);
        assert_eq!(dims, Some((128, 72)));

        let (tx2, rx2) = mpsc::channel();
        let outputs = vec![
            ThumbnailerOutput {
                format: ThumbnailerFormat::Png,
                width: 320,
                height: 180,
                crop: false,
                file_path: "/tmp/out1.png".to_string(),
                creat_mode: 0o644,
            },
            ThumbnailerOutput {
                format: ThumbnailerFormat::Jpeg,
                width: 640,
                height: 360,
                crop: true,
                file_path: "/tmp/out2.jpg".to_string(),
                creat_mode: 0o644,
            },
        ];
        let req2 = preparser
            .req_new_thumbnail_to_files(
                item,
                None,
                outputs,
                ThumbnailerToFilesCbs {
                    on_ended: Arc::new(move |_r, status, results| {
                        let _ = tx2.send((status, results.to_vec()));
                    }),
                },
            )
            .expect("create thumbnail_to_files req");

        preparser.submit(&req2).expect("submit thumbnail_to_files req");
        let (status2, results) = rx2.recv_timeout(Duration::from_secs(2)).expect("files cb");
        assert_eq!(status2, PreparserStatus::Success);
        assert_eq!(results, vec![true, false]);

        preparser.delete();
    }

    #[test]
    fn test_external_preparser_cancel_and_process_respawn() {
        let factory = Arc::new(MockFactory::new());
        factory.fail_first_spawn_write.store(true, Ordering::Release);
        let terminations = Arc::clone(&factory.terminations);

        let cfg = PreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: vlc_tick_from_sec(5),
            external_process: true,
        };
        let mut preparser = ExternalPreparser::new(&cfg, factory).expect("preparser creation");

        let (tx1, rx1) = mpsc::channel();
        let req1 = preparser
            .req_new_parse(
                Arc::new(Mutex::new(InputItem::new(Some("file:///fail_first.mp3")))),
                0,
                PreparserCbs {
                    on_ended: Arc::new(move |_r, status| {
                        let _ = tx1.send(status);
                    }),
                    on_subtree_added: None,
                    on_attachments_added: None,
                },
            )
            .expect("req1");

        let (tx2, rx2) = mpsc::channel();
        let req2 = preparser
            .req_new_parse(
                Arc::new(Mutex::new(InputItem::new(Some("file:///succeed_second.mp3")))),
                0,
                PreparserCbs {
                    on_ended: Arc::new(move |_r, status| {
                        let _ = tx2.send(status);
                    }),
                    on_subtree_added: None,
                    on_attachments_added: None,
                },
            )
            .expect("req2");

        preparser.submit(&req1).expect("submit req1");
        preparser.submit(&req2).expect("submit req2");

        let s1 = rx1.recv_timeout(Duration::from_secs(2)).expect("s1");
        let s2 = rx2.recv_timeout(Duration::from_secs(2)).expect("s2");
        assert_eq!(s1, PreparserStatus::GenericError);
        assert_eq!(s2, PreparserStatus::Success);
        assert!(terminations.load(Ordering::Acquire) >= 1);

        // Cancel a request cleanly via cancel-all on a slow worker.
        let slow_factory = Arc::new(MockFactory {
            fail_first_spawn_write: AtomicBool::new(false),
            slow_delay: Some(Duration::from_millis(80)),
            terminations: Arc::new(AtomicUsize::new(0)),
        });
        let mut slow_preparser =
            ExternalPreparser::new(&cfg, slow_factory).expect("slow preparser");
        let (tx3, rx3) = mpsc::channel();
        let req3 = slow_preparser
            .req_new_parse(
                Arc::new(Mutex::new(InputItem::new(Some("file:///slow.mp3")))),
                0,
                PreparserCbs {
                    on_ended: Arc::new(move |_r, status| {
                        let _ = tx3.send(status);
                    }),
                    on_subtree_added: None,
                    on_attachments_added: None,
                },
            )
            .expect("req3");
        slow_preparser.submit(&req3).expect("submit req3");
        let canceled_count = slow_preparser.cancel(Some(&req3));
        assert_eq!(canceled_count, 1);
        let s3 = rx3.recv_timeout(Duration::from_secs(2)).expect("s3");
        assert_eq!(s3, PreparserStatus::Canceled);

        preparser.delete();
        slow_preparser.delete();
    }

    #[test]
    fn test_pool_joins_stopped_threads_on_resubmit() {
        struct FailOnceRespawnFactory {
            spawn_count: AtomicUsize,
        }

        impl PreparserBackendFactory for FailOnceRespawnFactory {
            fn spawn_process(
                &self,
                _timeout: VlcTick,
                _types: i32,
            ) -> VlcResult<Box<dyn PreparserProcess>> {
                let n = self.spawn_count.fetch_add(1, Ordering::AcqRel);
                match n {
                    0 => Ok(Box::new(MockProcess {
                        fail_next_write: true,
                        terminated: Arc::new(AtomicBool::new(false)),
                    })),
                    1 => Err(VlcError::Generic("transient respawn error".to_string())),
                    _ => Ok(Box::new(MockProcess {
                        fail_next_write: false,
                        terminated: Arc::new(AtomicBool::new(false)),
                    })),
                }
            }

            fn create_serdes(&self, _bin_data: bool) -> VlcResult<Box<dyn PreparserMsgSerdes>> {
                Ok(Box::new(MockSerdes {
                    slow_delay: None,
                    last_req: None,
                }))
            }
        }

        let factory = Arc::new(FailOnceRespawnFactory {
            spawn_count: AtomicUsize::new(0),
        });
        let cfg = PreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: vlc_tick_from_sec(5),
            external_process: true,
        };
        let mut preparser = ExternalPreparser::new(&cfg, factory).expect("preparser creation");

        let (tx1, rx1) = mpsc::channel();
        let req1 = preparser
            .req_new_parse(
                Arc::new(Mutex::new(InputItem::new(Some("file:///boom.mp3")))),
                0,
                PreparserCbs {
                    on_ended: Arc::new(move |_r, status| {
                        let _ = tx1.send(status);
                    }),
                    on_subtree_added: None,
                    on_attachments_added: None,
                },
            )
            .expect("req1");
        preparser.submit(&req1).expect("submit req1");
        assert_eq!(
            rx1.recv_timeout(Duration::from_secs(2)).expect("s1"),
            PreparserStatus::GenericError
        );

        // Wait briefly for the worker thread to exit after transient respawn failure.
        let pool = preparser.pool_preparser.as_ref().expect("pool");
        let deadline = Instant::now() + Duration::from_secs(2);
        while pool.stats().0 != 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(pool.stats().0, 0);

        // Submitting a new request must join the stopped worker and spawn a fresh one.
        let (tx2, rx2) = mpsc::channel();
        let req2 = preparser
            .req_new_parse(
                Arc::new(Mutex::new(InputItem::new(Some("file:///recovered.mp3")))),
                0,
                PreparserCbs {
                    on_ended: Arc::new(move |_r, status| {
                        let _ = tx2.send(status);
                    }),
                    on_subtree_added: None,
                    on_attachments_added: None,
                },
            )
            .expect("req2");
        preparser.submit(&req2).expect("submit req2");
        assert_eq!(
            rx2.recv_timeout(Duration::from_secs(2)).expect("s2"),
            PreparserStatus::Success
        );
        assert_eq!(pool.stats().0, 1);

        preparser.delete();
    }
}
