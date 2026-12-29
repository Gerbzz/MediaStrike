//! Pure-Rust port of `videolan/vlc` `src/preparser/fetcher.c`.
//!
//! Upstream provenance:
//! - Source: `src/preparser/fetcher.c` (and `src/preparser/fetcher.h`, `include/vlc_preparser.h`,
//!   `include/vlc_meta_fetcher.h`)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//!
//! Implements the asynchronous metadata and album-art fetcher state machine:
//! - Three bounded worker executors: local search (`executor_local`), network search
//!   (`executor_network`), and artwork downloader (`executor_downloader`).
//! - Thread-safe album cache keyed by length-prefixed `(artist, album, date)` tuples to avoid
//!   concatenation collisions (e.g. `{ "dogs", "tick" }` vs `{ "dog", "stick" }`).
//! - Scope-based resolution pipeline (`SearchByScope`): metadata completion via `"meta fetcher"`,
//!   followed by artwork lookup across item meta, album cache, UID cache, item cache, and
//!   `"art finder"` modules, then chunked 2048-byte streaming download and persistence.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Preparser flag: fetch metadata and art locally (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Preparser flag: fetch metadata and art over the network (`VLC_PREPARSER_TYPE_FETCHMETA_NET`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Preparser flag mask combining local and network metadata/art fetching.
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Metadata key constants matching `vlc_meta_*` slots used in `fetcher.c`.
pub const META_KEY_TITLE: &str = "title";
pub const META_KEY_ARTIST: &str = "artist";
pub const META_KEY_ALBUM: &str = "album";
pub const META_KEY_DATE: &str = "date";
pub const META_KEY_ARTWORK_URL: &str = "artwork_url";

/// Configuration variable name inherited from VLC core (`fetch-art-threads`).
pub const FETCH_ART_THREADS_VAR: &str = "fetch-art-threads";

/// Module capability names invoked by `InvokeModule`.
pub const MODULE_CAP_META_FETCHER: &str = "meta fetcher";
pub const MODULE_CAP_ART_FINDER: &str = "art finder";

/// Chunk size (bytes) used by `RunDownloader` when reading artwork streams.
pub const DOWNLOAD_BUFFER_SIZE: usize = 2048;

const SCHEME_FILE: &str = "file://";
const SCHEME_ATTACHMENT: &str = "attachment://";

/// Scope passed to `"meta fetcher"` and `"art finder"` modules (`meta_fetcher_scope_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum MetaFetcherScope {
    Local = 0x01,
    Network = 0x02,
    Any = 0x03,
}

pub type meta_fetcher_scope_t = MetaFetcherScope;

/// Cooperative cancellation token mirroring `vlc_interrupt_t`.
#[derive(Debug, Default)]
pub struct FetcherInterrupt {
    killed: AtomicBool,
}

impl FetcherInterrupt {
    pub fn new() -> Self {
        Self {
            killed: AtomicBool::new(false),
        }
    }

    pub fn kill(&self) {
        self.killed.store(true, Ordering::Release);
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }
}

#[derive(Debug, Default)]
struct FetcherItemInner {
    uid: Option<String>,
    meta: VlcMeta,
    art_fetched: bool,
    art_not_found: bool,
    saved_art: Option<Vec<u8>>,
}

/// Thread-safe input item representation mirroring `input_item_t` fields touched by `fetcher.c`.
#[derive(Debug, Default)]
pub struct FetcherItem {
    inner: Mutex<FetcherItemInner>,
}

pub type input_item_t = FetcherItem;

impl FetcherItem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_meta(meta: VlcMeta) -> Self {
        Self {
            inner: Mutex::new(FetcherItemInner {
                meta,
                ..Default::default()
            }),
        }
    }

    pub fn with_uid_and_meta(uid: Option<String>, meta: VlcMeta) -> Self {
        Self {
            inner: Mutex::new(FetcherItemInner {
                uid,
                meta,
                ..Default::default()
            }),
        }
    }

    pub fn uid(&self) -> Option<String> {
        self.inner.lock().expect("item lock poisoned").uid.clone()
    }

    pub fn set_uid(&self, uid: Option<String>) {
        self.inner.lock().expect("item lock poisoned").uid = uid;
    }

    pub fn meta_snapshot(&self) -> VlcMeta {
        self.inner.lock().expect("item lock poisoned").meta.clone()
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.inner
            .lock()
            .expect("item lock poisoned")
            .meta
            .get(key)
            .map(str::to_owned)
    }

    pub fn set_meta(&self, key: impl Into<String>, val: impl Into<String>) {
        self.inner
            .lock()
            .expect("item lock poisoned")
            .meta
            .set(key, val);
    }

    pub fn art_url(&self) -> Option<String> {
        self.get_meta(META_KEY_ARTWORK_URL)
    }

    pub fn set_art_url(&self, url: impl Into<String>) {
        self.set_meta(META_KEY_ARTWORK_URL, url);
    }

    pub fn set_art_fetched(&self, fetched: bool) {
        self.inner.lock().expect("item lock poisoned").art_fetched = fetched;
    }

    pub fn is_art_fetched(&self) -> bool {
        self.inner.lock().expect("item lock poisoned").art_fetched
    }

    pub fn set_art_not_found(&self, not_found: bool) {
        self.inner.lock().expect("item lock poisoned").art_not_found = not_found;
    }

    pub fn is_art_not_found(&self) -> bool {
        self.inner.lock().expect("item lock poisoned").art_not_found
    }

    pub fn set_saved_art(&self, data: Vec<u8>) {
        self.inner.lock().expect("item lock poisoned").saved_art = Some(data);
    }

    pub fn saved_art(&self) -> Option<Vec<u8>> {
        self.inner
            .lock()
            .expect("item lock poisoned")
            .saved_art
            .clone()
    }

    /// Equivalent to C `CheckMeta`: returns `true` when title, artist, or album is missing.
    pub fn check_meta_missing(&self) -> bool {
        let guard = self.inner.lock().expect("item lock poisoned");
        guard.meta.get(META_KEY_TITLE).is_none()
            || guard.meta.get(META_KEY_ARTIST).is_none()
            || guard.meta.get(META_KEY_ALBUM).is_none()
    }

    /// Equivalent to C `CheckArt`: returns `true` when `ArtworkURL` is missing.
    pub fn check_art_missing(&self) -> bool {
        let guard = self.inner.lock().expect("item lock poisoned");
        guard.meta.get(META_KEY_ARTWORK_URL).is_none()
    }
}

/// Callback structure mirroring `input_fetcher_callbacks_t`.
pub struct FetcherCallbacks {
    pub on_art_fetch_ended: Option<Box<dyn Fn(Arc<FetcherItem>, bool) + Send + Sync>>,
}

pub type input_fetcher_callbacks_t = FetcherCallbacks;

impl FetcherCallbacks {
    pub fn new<F>(on_art_fetch_ended: F) -> Self
    where
        F: Fn(Arc<FetcherItem>, bool) + Send + Sync + 'static,
    {
        Self {
            on_art_fetch_ended: Some(Box::new(on_art_fetch_ended)),
        }
    }

    pub fn empty() -> Self {
        Self {
            on_art_fetch_ended: None,
        }
    }
}

/// Stream abstraction used by `RunDownloader` to read chunks of up to `DOWNLOAD_BUFFER_SIZE`.
pub trait ArtStream: Send {
    /// Reads up to `buf.len()` bytes; returns `Ok(0)` at EOF.
    fn read_chunk(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// In-memory `ArtStream` helper backed by a byte slice/vector.
pub struct MemoryArtStream {
    data: Vec<u8>,
    pos: usize,
}

impl MemoryArtStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }
}

impl ArtStream for MemoryArtStream {
    fn read_chunk(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let n = (self.data.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Backend hooks abstracting VLC module invocation, local art caches, URL streams, and storage.
pub trait FetcherBackend: Send + Sync {
    /// Invokes a VLC module of capability `module_type` (`"meta fetcher"` or `"art finder"`).
    fn invoke_module(
        &self,
        _item: &Arc<FetcherItem>,
        _scope: MetaFetcherScope,
        _module_type: &str,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Equivalent to `input_FindArtInCacheUsingItemUID`. Returns `true` if artwork was found.
    fn find_art_in_cache_using_uid(&self, _item: &Arc<FetcherItem>) -> bool {
        false
    }

    /// Equivalent to `input_FindArtInCache`. Returns `true` if artwork was found.
    fn find_art_in_cache(&self, _item: &Arc<FetcherItem>) -> bool {
        false
    }

    /// Equivalent to `vlc_stream_NewURL`.
    fn open_art_stream(&self, url: &str) -> VlcResult<Box<dyn ArtStream>> {
        Err(VlcError::Unsupported(format!(
            "no stream handler configured for artwork URL: {url}"
        )))
    }

    /// Equivalent to `input_SaveArt`. Default implementation stores the bytes on `FetcherItem`.
    fn save_art(&self, item: &Arc<FetcherItem>, data: &[u8]) -> VlcResult<()> {
        item.set_saved_art(data.to_vec());
        Ok(())
    }
}

/// Default no-op backend for environments without external art/meta modules.
#[derive(Debug, Default)]
pub struct DefaultFetcherBackend;

impl FetcherBackend for DefaultFetcherBackend {}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ExecutorKind {
    Local,
    Network,
    Downloader,
}

type QueuedJob = Box<dyn FnOnce() + Send + 'static>;

struct QueuedTask {
    id: u64,
    job: QueuedJob,
}

struct ExecutorState {
    queue: VecDeque<QueuedTask>,
    stopped: bool,
}

struct FetcherExecutor {
    state: Mutex<ExecutorState>,
    cv: Condvar,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl FetcherExecutor {
    fn new(max_threads: usize, thread_name_prefix: &'static str) -> Arc<Self> {
        let count = max_threads.max(1);
        let exec = Arc::new(Self {
            state: Mutex::new(ExecutorState {
                queue: VecDeque::new(),
                stopped: false,
            }),
            cv: Condvar::new(),
            workers: Mutex::new(Vec::with_capacity(count)),
        });

        let mut handles = Vec::with_capacity(count);
        for idx in 0..count {
            let exec_ref = Arc::clone(&exec);
            let name = format!("{thread_name_prefix}-{idx}");
            let handle = thread::Builder::new()
                .name(name)
                .spawn(move || {
                    loop {
                        let task = {
                            let mut guard = exec_ref.state.lock().expect("executor lock poisoned");
                            while guard.queue.is_empty() && !guard.stopped {
                                guard = exec_ref.cv.wait(guard).expect("executor cv poisoned");
                            }
                            if let Some(next) = guard.queue.pop_front() {
                                next
                            } else {
                                break;
                            }
                        };
                        (task.job)();
                    }
                })
                .expect("failed to spawn fetcher executor thread");
            handles.push(handle);
        }

        *exec.workers.lock().expect("workers lock poisoned") = handles;
        exec
    }

    fn submit(&self, id: u64, job: QueuedJob) -> VlcResult<()> {
        let mut guard = self.state.lock().expect("executor lock poisoned");
        if guard.stopped {
            return Err(VlcError::Generic(
                "fetcher executor is shutting down".to_owned(),
            ));
        }
        guard.queue.push_back(QueuedTask { id, job });
        self.cv.notify_one();
        Ok(())
    }

    /// Cancels a queued task if it has not yet started executing (`vlc_executor_Cancel` semantics).
    fn cancel(&self, id: u64) -> bool {
        let mut guard = self.state.lock().expect("executor lock poisoned");
        if let Some(pos) = guard.queue.iter().position(|t| t.id == id) {
            guard.queue.remove(pos);
            true
        } else {
            false
        }
    }

    fn shutdown(&self) {
        {
            let mut guard = self.state.lock().expect("executor lock poisoned");
            guard.stopped = true;
            self.cv.notify_all();
        }
        let handles = {
            let mut guard = self.workers.lock().expect("workers lock poisoned");
            std::mem::take(&mut *guard)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

struct FetcherTask {
    id: u64,
    executor_kind: ExecutorKind,
    item: Arc<FetcherItem>,
    options: u32,
    cbs: Option<Arc<FetcherCallbacks>>,
    interrupt: Arc<FetcherInterrupt>,
}

struct FetcherProtected {
    album_cache: HashMap<String, String>,
    submitted_tasks: HashMap<u64, Arc<FetcherTask>>,
}

struct FetcherShared {
    next_task_id: AtomicU64,
    executor_local: Option<Arc<FetcherExecutor>>,
    executor_network: Option<Arc<FetcherExecutor>>,
    executor_downloader: Arc<FetcherExecutor>,
    backend: Arc<dyn FetcherBackend>,
    protected: Mutex<FetcherProtected>,
}

/// Asynchronous album-art and metadata fetcher (`input_fetcher_t`).
pub struct InputFetcher {
    shared: Arc<FetcherShared>,
    deleted: AtomicBool,
}

pub type input_fetcher_t = InputFetcher;

/// Builds the collision-free album cache key (`CreateCacheKey`).
///
/// Format: `"<artist>:<artist_len>:<album>:<album_len>:<date_or_0000>"`.
/// Returns `None` if `artist` or `album` metadata is absent.
pub fn create_cache_key(item: &FetcherItem) -> Option<String> {
    let guard = item.inner.lock().expect("item lock poisoned");
    let artist = guard.meta.get(META_KEY_ARTIST)?;
    let album = guard.meta.get(META_KEY_ALBUM)?;
    let date = guard.meta.get(META_KEY_DATE).unwrap_or("0000");

    // Simple concatenation of artist and album can collide for pairs like
    // { "dogs", "tick" } and { "dog", "stick" }, so embed explicit lengths.
    Some(format!(
        "{}:{}:{}:{}:{}",
        artist,
        artist.len(),
        album,
        album.len(),
        date
    ))
}

/// Case-insensitive prefix check matching `strncasecmp(url, "attachment://", 13) == 0`.
pub fn is_attachment_art_url(url: &str) -> bool {
    url.get(..SCHEME_ATTACHMENT.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(SCHEME_ATTACHMENT))
}

/// Case-insensitive check for `"file://"` or `"attachment://"` URLs requiring no download.
pub fn is_local_or_attachment_art_url(url: &str) -> bool {
    url.get(..SCHEME_FILE.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(SCHEME_FILE))
        || is_attachment_art_url(url)
}

fn read_album_cache(shared: &FetcherShared, item: &FetcherItem) -> VlcResult<()> {
    let key = create_cache_key(item)
        .ok_or_else(|| VlcError::Generic("missing artist or album for cache key".to_owned()))?;

    let guard = shared.protected.lock().expect("fetcher lock poisoned");
    if let Some(art) = guard.album_cache.get(&key) {
        item.set_art_url(art.clone());
        Ok(())
    } else {
        Err(VlcError::Generic("album cache miss".to_owned()))
    }
}

fn add_album_cache(shared: &FetcherShared, item: &FetcherItem, overwrite: bool) {
    let art = item.art_url();
    let key = create_cache_key(item);

    if let (Some(key), Some(art)) = (key, art) {
        if !is_attachment_art_url(&art) {
            let mut guard = shared.protected.lock().expect("fetcher lock poisoned");
            if overwrite || !guard.album_cache.contains_key(&key) {
                guard.album_cache.insert(key, art);
            }
        }
    }
}

fn notify_art_fetch_ended(task: &FetcherTask, fetched: bool) {
    if let Some(cbs) = &task.cbs {
        if let Some(cb) = &cbs.on_art_fetch_ended {
            cb(Arc::clone(&task.item), fetched);
        }
    }
}

fn fetcher_remove_task(shared: &FetcherShared, task_id: u64) {
    let mut guard = shared.protected.lock().expect("fetcher lock poisoned");
    guard.submitted_tasks.remove(&task_id);
}

fn search_art(shared: &FetcherShared, item: &Arc<FetcherItem>, scope: MetaFetcherScope) -> bool {
    let _ = shared
        .backend
        .invoke_module(item, scope, MODULE_CAP_ART_FINDER);
    item.check_art_missing()
}

fn search_by_scope(
    shared: &Arc<FetcherShared>,
    task: &FetcherTask,
    scope: MetaFetcherScope,
) -> VlcResult<()> {
    let item = &task.item;

    if item.check_meta_missing()
        && shared
            .backend
            .invoke_module(item, scope, MODULE_CAP_META_FETCHER)
            .is_err()
    {
        return Err(VlcError::Generic("meta fetcher failed".to_owned()));
    }

    let art_available = !item.check_art_missing()
        || read_album_cache(shared, item).is_ok()
        || shared.backend.find_art_in_cache_using_uid(item)
        || shared.backend.find_art_in_cache(item)
        || !search_art(shared, item, scope);

    if art_available {
        add_album_cache(shared, item, false);
        if submit_task(
            shared,
            ExecutorKind::Downloader,
            Arc::clone(item),
            task.options,
            task.cbs.clone(),
        )
        .is_ok()
        {
            return Ok(());
        }
    }

    Err(VlcError::Generic(
        "artwork not found in current scope".to_owned(),
    ))
}

fn run_downloader(shared: Arc<FetcherShared>, task: Arc<FetcherTask>) {
    let mut fetched = false;

    let _ = read_album_cache(&shared, &task.item);

    if let Some(art_url) = task.item.art_url() {
        if is_local_or_attachment_art_url(&art_url) {
            fetched = true;
        } else if let Ok(mut stream) = shared.backend.open_art_stream(&art_url) {
            let mut output = Vec::new();
            let mut buffer = [0u8; DOWNLOAD_BUFFER_SIZE];
            let mut stream_ok = true;

            loop {
                if task.interrupt.is_killed() {
                    break;
                }
                match stream.read_chunk(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => output.extend_from_slice(&buffer[..n]),
                    Err(_) => {
                        stream_ok = false;
                        break;
                    }
                }
            }

            if stream_ok
                && !task.interrupt.is_killed()
                && shared.backend.save_art(&task.item, &output).is_ok()
            {
                add_album_cache(&shared, &task.item, true);
                fetched = true;
            }
        }
    }

    if fetched {
        task.item.set_art_fetched(true);
    }
    notify_art_fetch_ended(&task, fetched);
    fetcher_remove_task(&shared, task.id);
}

fn run_search_local(shared: Arc<FetcherShared>, task: Arc<FetcherTask>) {
    if search_by_scope(&shared, &task, MetaFetcherScope::Local).is_err() {
        if (task.options & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0 {
            if submit_task(
                &shared,
                ExecutorKind::Network,
                Arc::clone(&task.item),
                task.options,
                task.cbs.clone(),
            )
            .is_err()
            {
                notify_art_fetch_ended(&task, false);
            }
        } else {
            task.item.set_art_not_found(true);
            notify_art_fetch_ended(&task, false);
        }
    }

    fetcher_remove_task(&shared, task.id);
}

fn run_search_network(shared: Arc<FetcherShared>, task: Arc<FetcherTask>) {
    if search_by_scope(&shared, &task, MetaFetcherScope::Network).is_err() {
        task.item.set_art_not_found(true);
        notify_art_fetch_ended(&task, false);
    }

    fetcher_remove_task(&shared, task.id);
}

fn executor_for_kind(shared: &FetcherShared, kind: ExecutorKind) -> VlcResult<&Arc<FetcherExecutor>> {
    match kind {
        ExecutorKind::Local => shared
            .executor_local
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("local executor is not enabled".to_owned())),
        ExecutorKind::Network => shared
            .executor_network
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("network executor is not enabled".to_owned())),
        ExecutorKind::Downloader => Ok(&shared.executor_downloader),
    }
}

fn submit_task(
    shared: &Arc<FetcherShared>,
    kind: ExecutorKind,
    item: Arc<FetcherItem>,
    options: u32,
    cbs: Option<Arc<FetcherCallbacks>>,
) -> VlcResult<()> {
    let executor = executor_for_kind(shared, kind)?;
    let id = shared.next_task_id.fetch_add(1, Ordering::Relaxed);
    let task = Arc::new(FetcherTask {
        id,
        executor_kind: kind,
        item,
        options,
        cbs,
        interrupt: Arc::new(FetcherInterrupt::new()),
    });

    {
        let mut guard = shared.protected.lock().expect("fetcher lock poisoned");
        guard.submitted_tasks.insert(id, Arc::clone(&task));
    }

    let shared_for_job = Arc::clone(shared);
    let task_for_job = Arc::clone(&task);
    let job: QueuedJob = match kind {
        ExecutorKind::Local => Box::new(move || run_search_local(shared_for_job, task_for_job)),
        ExecutorKind::Network => Box::new(move || run_search_network(shared_for_job, task_for_job)),
        ExecutorKind::Downloader => Box::new(move || run_downloader(shared_for_job, task_for_job)),
    };

    if let Err(err) = executor.submit(id, job) {
        fetcher_remove_task(shared, id);
        return Err(err);
    }

    Ok(())
}

fn cancel_all_tasks(shared: &FetcherShared) {
    let canceled_tasks = {
        let mut guard = shared.protected.lock().expect("fetcher lock poisoned");
        let task_ids: Vec<u64> = guard.submitted_tasks.keys().copied().collect();
        let mut removed = Vec::new();

        for id in task_ids {
            if let Some(task) = guard.submitted_tasks.get(&id).cloned() {
                task.interrupt.kill();
                let canceled = match task.executor_kind {
                    ExecutorKind::Local => shared
                        .executor_local
                        .as_ref()
                        .is_some_and(|e| e.cancel(task.id)),
                    ExecutorKind::Network => shared
                        .executor_network
                        .as_ref()
                        .is_some_and(|e| e.cancel(task.id)),
                    ExecutorKind::Downloader => shared.executor_downloader.cancel(task.id),
                };
                if canceled {
                    guard.submitted_tasks.remove(&id);
                    removed.push(task);
                }
            }
        }
        removed
    };

    for task in canceled_tasks {
        notify_art_fetch_ended(&task, false);
    }
}

impl InputFetcher {
    /// Creates a new `InputFetcher` using `DefaultFetcherBackend` (`input_fetcher_New`).
    pub fn new(request_type: u32, max_threads: usize) -> VlcResult<Self> {
        Self::with_backend(request_type, max_threads, Arc::new(DefaultFetcherBackend))
    }

    /// Creates a new `InputFetcher` with an explicit `FetcherBackend`.
    pub fn with_backend(
        request_type: u32,
        max_threads: usize,
        backend: Arc<dyn FetcherBackend>,
    ) -> VlcResult<Self> {
        if (request_type & VLC_PREPARSER_TYPE_FETCHMETA_ALL) == 0 {
            return Err(VlcError::InvalidArg(
                "request_type must include FETCHMETA_LOCAL and/or FETCHMETA_NET".to_owned(),
            ));
        }

        let threads = max_threads.max(1);
        let executor_local = if (request_type & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0 {
            Some(FetcherExecutor::new(threads, "vlc-run-searchl"))
        } else {
            None
        };
        let executor_network = if (request_type & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0 {
            Some(FetcherExecutor::new(threads, "vlc-run-searchn"))
        } else {
            None
        };
        let executor_downloader = FetcherExecutor::new(threads, "vlc-run-fetcher");

        Ok(Self {
            shared: Arc::new(FetcherShared {
                next_task_id: AtomicU64::new(1),
                executor_local,
                executor_network,
                executor_downloader,
                backend,
                protected: Mutex::new(FetcherProtected {
                    album_cache: HashMap::new(),
                    submitted_tasks: HashMap::new(),
                }),
            }),
            deleted: AtomicBool::new(false),
        })
    }

    /// Enqueues an input item for asynchronous metadata/art fetching (`input_fetcher_Push`).
    pub fn push(
        &self,
        item: Arc<FetcherItem>,
        options: u32,
        cbs: Option<Arc<FetcherCallbacks>>,
    ) -> VlcResult<()> {
        if (options & VLC_PREPARSER_TYPE_FETCHMETA_ALL) == 0 {
            return Err(VlcError::InvalidArg(
                "options must include FETCHMETA_LOCAL and/or FETCHMETA_NET".to_owned(),
            ));
        }
        if (options & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0
            && self.shared.executor_local.is_none()
        {
            return Err(VlcError::InvalidArg(
                "FETCHMETA_LOCAL requested without local executor".to_owned(),
            ));
        }
        if (options & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0
            && self.shared.executor_network.is_none()
        {
            return Err(VlcError::InvalidArg(
                "FETCHMETA_NET requested without network executor".to_owned(),
            ));
        }

        let kind = if (options & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0 {
            ExecutorKind::Local
        } else {
            ExecutorKind::Network
        };

        submit_task(&self.shared, kind, item, options, cbs)
    }

    /// Cancels all queued tasks and interrupts running tasks.
    pub fn cancel_all(&self) {
        cancel_all_tasks(&self.shared);
    }

    /// Returns the number of cached album artwork entries.
    pub fn album_cache_len(&self) -> usize {
        self.shared
            .protected
            .lock()
            .expect("fetcher lock poisoned")
            .album_cache
            .len()
    }

    /// Returns the number of currently tracked submitted tasks.
    pub fn pending_task_count(&self) -> usize {
        self.shared
            .protected
            .lock()
            .expect("fetcher lock poisoned")
            .submitted_tasks
            .len()
    }

    fn shutdown_internal(&self) {
        if self.deleted.swap(true, Ordering::AcqRel) {
            return;
        }
        cancel_all_tasks(&self.shared);
        if let Some(local) = &self.shared.executor_local {
            local.shutdown();
        }
        if let Some(net) = &self.shared.executor_network {
            net.shutdown();
        }
        self.shared.executor_downloader.shutdown();
        self.shared
            .protected
            .lock()
            .expect("fetcher lock poisoned")
            .album_cache
            .clear();
    }

    /// Destroys the fetcher, cancelling pending tasks and joining worker pools (`input_fetcher_Delete`).
    pub fn delete(self) {
        self.shutdown_internal();
    }
}

impl Drop for InputFetcher {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

/// C-API named wrapper for `InputFetcher::new`.
pub fn input_fetcher_new(request_type: u32, max_threads: usize) -> VlcResult<InputFetcher> {
    InputFetcher::new(request_type, max_threads)
}

/// C-API named wrapper for `InputFetcher::with_backend`.
pub fn input_fetcher_new_with_backend(
    request_type: u32,
    max_threads: usize,
    backend: Arc<dyn FetcherBackend>,
) -> VlcResult<InputFetcher> {
    InputFetcher::with_backend(request_type, max_threads, backend)
}

/// C-API named wrapper for `InputFetcher::push`.
pub fn input_fetcher_push(
    fetcher: &InputFetcher,
    item: Arc<FetcherItem>,
    options: u32,
    cbs: Option<Arc<FetcherCallbacks>>,
) -> VlcResult<()> {
    fetcher.push(item, options, cbs)
}

/// C-API named wrapper for `InputFetcher::delete`.
pub fn input_fetcher_delete(fetcher: InputFetcher) {
    fetcher.delete();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    struct MockBackend {
        art_finder_calls: Mutex<Vec<MetaFetcherScope>>,
        payload: Vec<u8>,
    }

    impl MockBackend {
        fn new(payload: Vec<u8>) -> Self {
            Self {
                art_finder_calls: Mutex::new(Vec::new()),
                payload,
            }
        }

        fn calls(&self) -> Vec<MetaFetcherScope> {
            self.art_finder_calls
                .lock()
                .expect("mock lock poisoned")
                .clone()
        }
    }

    impl FetcherBackend for MockBackend {
        fn invoke_module(
            &self,
            item: &Arc<FetcherItem>,
            scope: MetaFetcherScope,
            module_type: &str,
        ) -> VlcResult<()> {
            if module_type == MODULE_CAP_ART_FINDER {
                self.art_finder_calls
                    .lock()
                    .expect("mock lock poisoned")
                    .push(scope);
                if scope == MetaFetcherScope::Network {
                    item.set_art_url("https://example.invalid/cover.jpg");
                }
            }
            Ok(())
        }

        fn open_art_stream(&self, url: &str) -> VlcResult<Box<dyn ArtStream>> {
            if url == "https://example.invalid/cover.jpg" {
                Ok(Box::new(MemoryArtStream::new(self.payload.clone())))
            } else {
                Err(VlcError::NotFound(url.to_owned()))
            }
        }
    }

    #[test]
    fn create_cache_key_prevents_boundary_collision() {
        let mut meta_a = VlcMeta::new();
        meta_a.set(META_KEY_ARTIST, "dogs");
        meta_a.set(META_KEY_ALBUM, "tick");
        let item_a = FetcherItem::with_meta(meta_a);

        let mut meta_b = VlcMeta::new();
        meta_b.set(META_KEY_ARTIST, "dog");
        meta_b.set(META_KEY_ALBUM, "stick");
        meta_b.set(META_KEY_DATE, "2024");
        let item_b = FetcherItem::with_meta(meta_b);

        let mut meta_missing = VlcMeta::new();
        meta_missing.set(META_KEY_ARTIST, "only-artist");
        let item_missing = FetcherItem::with_meta(meta_missing);

        let key_a = create_cache_key(&item_a).expect("key_a should exist");
        let key_b = create_cache_key(&item_b).expect("key_b should exist");

        assert_eq!(key_a, "dogs:4:tick:4:0000");
        assert_eq!(key_b, "dog:3:stick:5:2024");
        assert_ne!(key_a, key_b);
        assert_eq!(create_cache_key(&item_missing), None);
    }

    #[test]
    fn url_scheme_detection_is_case_insensitive() {
        assert!(is_local_or_attachment_art_url("file:///tmp/art.png"));
        assert!(is_local_or_attachment_art_url("FILE:///tmp/art.png"));
        assert!(is_local_or_attachment_art_url("attachment://0"));
        assert!(is_attachment_art_url("ATTACHMENT://cover"));
        assert!(!is_local_or_attachment_art_url("https://example.com/a.jpg"));
        assert!(!is_attachment_art_url("file:///tmp/art.png"));
    }

    #[test]
    fn local_fallback_to_network_downloads_and_caches_album_art() {
        let large_payload = vec![0xABu8; DOWNLOAD_BUFFER_SIZE * 2 + 123];
        let backend = Arc::new(MockBackend::new(large_payload.clone()));
        let fetcher = input_fetcher_new_with_backend(
            VLC_PREPARSER_TYPE_FETCHMETA_ALL,
            2,
            Arc::clone(&backend) as Arc<dyn FetcherBackend>,
        )
        .expect("fetcher creation should succeed");

        let mut meta1 = VlcMeta::new();
        meta1.set(META_KEY_TITLE, "Track One");
        meta1.set(META_KEY_ARTIST, "The Band");
        meta1.set(META_KEY_ALBUM, "First Album");
        meta1.set(META_KEY_DATE, "2020");
        let item1 = Arc::new(FetcherItem::with_meta(meta1));

        let (tx1, rx1) = mpsc::channel();
        let cb1 = Arc::new(FetcherCallbacks::new(move |it, fetched| {
            let _ = tx1.send((it, fetched));
        }));

        input_fetcher_push(
            &fetcher,
            Arc::clone(&item1),
            VLC_PREPARSER_TYPE_FETCHMETA_ALL,
            Some(cb1),
        )
        .expect("push item1 should succeed");

        let (done_item1, fetched1) = rx1
            .recv_timeout(Duration::from_secs(5))
            .expect("item1 callback timed out");
        assert!(fetched1);
        assert!(done_item1.is_art_fetched());
        assert_eq!(done_item1.saved_art().as_deref(), Some(large_payload.as_slice()));
        assert_eq!(
            backend.calls(),
            vec![MetaFetcherScope::Local, MetaFetcherScope::Network]
        );
        assert_eq!(fetcher.album_cache_len(), 1);

        // Second track from the same album should hit album_cache in Local scope without Network lookup.
        let mut meta2 = VlcMeta::new();
        meta2.set(META_KEY_TITLE, "Track Two");
        meta2.set(META_KEY_ARTIST, "The Band");
        meta2.set(META_KEY_ALBUM, "First Album");
        meta2.set(META_KEY_DATE, "2020");
        let item2 = Arc::new(FetcherItem::with_meta(meta2));

        let (tx2, rx2) = mpsc::channel();
        let cb2 = Arc::new(FetcherCallbacks::new(move |it, fetched| {
            let _ = tx2.send((it, fetched));
        }));

        fetcher
            .push(Arc::clone(&item2), VLC_PREPARSER_TYPE_FETCHMETA_ALL, Some(cb2))
            .expect("push item2 should succeed");

        let (done_item2, fetched2) = rx2
            .recv_timeout(Duration::from_secs(5))
            .expect("item2 callback timed out");
        assert!(fetched2);
        assert!(done_item2.is_art_fetched());
        assert_eq!(backend.calls().len(), 2);

        input_fetcher_delete(fetcher);
    }

    #[test]
    fn validation_and_local_only_not_found() {
        assert!(matches!(
            input_fetcher_new(0, 1),
            Err(VlcError::InvalidArg(_))
        ));

        let fetcher =
            input_fetcher_new(VLC_PREPARSER_TYPE_FETCHMETA_LOCAL, 0).expect("valid fetcher");
        let item = Arc::new(FetcherItem::new());

        assert!(matches!(
            fetcher.push(Arc::clone(&item), VLC_PREPARSER_TYPE_FETCHMETA_NET, None),
            Err(VlcError::InvalidArg(_))
        ));

        let (tx, rx) = mpsc::channel();
        let cb = Arc::new(FetcherCallbacks::new(move |it, fetched| {
            let _ = tx.send((it, fetched));
        }));

        fetcher
            .push(Arc::clone(&item), VLC_PREPARSER_TYPE_FETCHMETA_LOCAL, Some(cb))
            .expect("local push should succeed");

        let (done_item, fetched) = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("local callback timed out");
        assert!(!fetched);
        assert!(done_item.is_art_not_found());
        assert!(!done_item.is_art_fetched());
    }

    #[test]
    fn cancel_all_notifies_queued_tasks_and_shuts_down_cleanly() {
        struct BlockingBackend {
            entered_tx: Mutex<Option<mpsc::Sender<()>>>,
            release_rx: Mutex<mpsc::Receiver<()>>,
        }

        impl FetcherBackend for BlockingBackend {
            fn invoke_module(
                &self,
                _item: &Arc<FetcherItem>,
                _scope: MetaFetcherScope,
                module_type: &str,
            ) -> VlcResult<()> {
                if module_type == MODULE_CAP_ART_FINDER {
                    if let Some(tx) = self.entered_tx.lock().expect("tx lock").take() {
                        let _ = tx.send(());
                        let _ = self
                            .release_rx
                            .lock()
                            .expect("rx lock")
                            .recv_timeout(Duration::from_secs(2));
                    }
                }
                Ok(())
            }
        }

        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let backend = Arc::new(BlockingBackend {
            entered_tx: Mutex::new(Some(entered_tx)),
            release_rx: Mutex::new(release_rx),
        });

        let fetcher = input_fetcher_new_with_backend(
            VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
            1,
            backend,
        )
        .expect("fetcher creation should succeed");

        let (done_tx, done_rx) = mpsc::channel();
        let make_cb = || {
            let tx = done_tx.clone();
            Arc::new(FetcherCallbacks::new(move |_it, fetched| {
                let _ = tx.send(fetched);
            }))
        };

        let mut meta = VlcMeta::new();
        meta.set(META_KEY_TITLE, "T");
        meta.set(META_KEY_ARTIST, "A");
        meta.set(META_KEY_ALBUM, "B");

        fetcher
            .push(
                Arc::new(FetcherItem::with_meta(meta.clone())),
                VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
                Some(make_cb()),
            )
            .expect("push 1");

        entered_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("first task did not enter backend");

        fetcher
            .push(
                Arc::new(FetcherItem::with_meta(meta)),
                VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
                Some(make_cb()),
            )
            .expect("push 2");

        fetcher.cancel_all();
        assert_eq!(
            done_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("canceled task callback"),
            false
        );

        let _ = release_tx.send(());
        assert_eq!(
            done_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("running task callback"),
            false
        );

        fetcher.delete();
    }
}
