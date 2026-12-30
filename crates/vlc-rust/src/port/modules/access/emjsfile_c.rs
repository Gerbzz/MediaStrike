//! Pure-Rust port of `videolan/vlc` `modules/access/emjsfile.c`
//! (Emscripten JavaScript DOM `<input>` file access plugin).
//!
//! Upstream provenance:
//! - Source: `modules/access/emjsfile.c`
//! - Copyright (C) 2022 VLC authors, Videolabs, and VideoLAN
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! In upstream VLC, `emjsfile.c` runs inside an Emscripten WebAssembly worker
//! thread and communicates with the browser main thread via `postMessage` to
//! obtain a DOM `File` object indexed by numeric `id` (`emjsfile://<id>`),
//! then performs synchronous `File.slice` + `FileReaderSync.readAsArrayBuffer`
//! reads. This pure-Rust port faithfully models the access state machine,
//! message handshake protocol, URI `id` parsing, `Read`/`Seek`/`Control`
//! semantics, and host-bridge trait without `unsafe` or FFI stubs.

use std::collections::HashMap;

use crate::prelude::*;

/// VLC module metadata mirroring `vlc_module_begin()` in `modules/access/emjsfile.c`.
pub const MODULE_NAME: &str = "emjsfile";
pub const MODULE_SHORTNAME: &str = "Emscripten Local File Input";
pub const MODULE_DESCRIPTION: &str =
    "Emscripten module to allow reading local files from the DOM's <input>";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "emjsfile";

/// Upstream timeout in milliseconds while waiting for `FileResult` in `init_js_file`.
pub const INIT_JS_FILE_TIMEOUT_MS: u64 = 1_000;

/// Default `"file-caching"` duration in milliseconds when no override is supplied.
pub const DEFAULT_FILE_CACHING_MS: i64 = 300;

/// URI scheme used to address an Emscripten DOM file (`emjsfile://<id>`).
pub const EMJSFILE_SCHEME: &str = "emjsfile://";

/// Internal access state matching upstream `access_sys_t`.
///
/// Upstream requires 8-byte alignment on `js_file_size` so WebAssembly
/// `BigUint64Array` views can write directly into memory without a `RangeError`.
#[repr(C, align(8))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccessSys {
    pub offset: u64,
    pub js_file_size: u64,
}

/// Message sent from the input worker thread to the browser main thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerToMainMessage {
    RequestFile { id: i64 },
}

/// Message sent from the browser main thread to the input worker thread
/// in response to [`WorkerToMainMessage::RequestFile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainToWorkerMessage {
    FileResult { file_id: Option<i64> },
    ErrorVlcAccessFileUndefined,
    ErrorRequestFileMessageWithoutId,
    ErrorMissingFile,
}

/// Stream control queries handled by `Control()` in `modules/access/emjsfile.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Typed response returned by [`EmJsFileAccess::control`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Abstraction over the browser/DOM `Module.vlcAccess` and `Module.vlc_access_file`
/// bridge used by `emjsfile.c`.
pub trait JsFileBridge {
    /// Initializes a per-access worker slot (`Module.vlcAccess[access] = ...`).
    fn init_access_slot(&mut self, access_id: u64);

    /// Requests the DOM file associated with `id` from the main thread and binds
    /// it to `access_id` (`init_js_file`).
    fn init_js_file(&mut self, access_id: u64, file_id: i64) -> VlcResult<()>;

    /// Returns the total byte size of the bound file (`get_js_file_size`).
    fn get_js_file_size(&self, access_id: u64) -> VlcResult<u64>;

    /// Reads `dst.len()` bytes starting at `offset` into `dst`, returning the
    /// number of bytes actually copied (`File.slice` + `FileReaderSync`).
    fn read_slice(&self, access_id: u64, offset: u64, dst: &mut [u8]) -> VlcResult<usize>;

    /// Clears `worker_js_file` and `reader` references on close (`EmFileClose`).
    fn close_access_slot(&mut self, access_id: u64);
}

/// Deterministic in-memory implementation of [`JsFileBridge`] simulating
/// `Module.vlc_access_file` and `Module.vlcAccess` message passing.
#[derive(Debug, Clone, Default)]
pub struct MemoryJsFileBridge {
    /// Simulated `Module.vlc_access_file` registry (`None` represents `undefined`).
    pub vlc_access_file: Option<HashMap<i64, Vec<u8>>>,
    /// Active per-access bound file IDs (`Module.vlcAccess[access_id]`).
    slots: HashMap<u64, Option<i64>>,
    /// When true, simulates the 1000ms `Promise.race` timeout in `init_js_file`.
    pub force_timeout: bool,
    /// When true, simulates an undefined `File` payload in `FileResult`.
    pub force_undefined_file_result: bool,
}

impl MemoryJsFileBridge {
    /// Creates a new bridge with an initialized empty `vlc_access_file` table.
    pub fn new() -> Self {
        Self {
            vlc_access_file: Some(HashMap::new()),
            slots: HashMap::new(),
            force_timeout: false,
            force_undefined_file_result: false,
        }
    }

    /// Registers a file buffer under `id` in `Module.vlc_access_file`.
    pub fn insert_file(&mut self, id: i64, data: Vec<u8>) {
        let map = self.vlc_access_file.get_or_insert_with(HashMap::new);
        map.insert(id, data);
    }

    /// Processes a [`WorkerToMainMessage`] on the simulated main thread,
    /// matching the `MAIN_THREAD_EM_ASM` `handleFileRequest` logic.
    pub fn handle_main_thread_request(&self, msg: WorkerToMainMessage) -> MainToWorkerMessage {
        match msg {
            WorkerToMainMessage::RequestFile { id } => {
                let Some(files) = &self.vlc_access_file else {
                    return MainToWorkerMessage::ErrorVlcAccessFileUndefined;
                };
                if !files.contains_key(&id) {
                    return MainToWorkerMessage::ErrorMissingFile;
                }
                if self.force_undefined_file_result {
                    return MainToWorkerMessage::FileResult { file_id: None };
                }
                MainToWorkerMessage::FileResult { file_id: Some(id) }
            }
        }
    }
}

impl JsFileBridge for MemoryJsFileBridge {
    fn init_access_slot(&mut self, access_id: u64) {
        self.slots.insert(access_id, None);
    }

    fn init_js_file(&mut self, access_id: u64, file_id: i64) -> VlcResult<()> {
        if self.force_timeout {
            return Err(VlcError::Timeout);
        }

        let response = self.handle_main_thread_request(WorkerToMainMessage::RequestFile {
            id: file_id,
        });

        match response {
            MainToWorkerMessage::FileResult { file_id: Some(bound_id) } => {
                self.slots.insert(access_id, Some(bound_id));
                Ok(())
            }
            MainToWorkerMessage::FileResult { file_id: None } => Err(VlcError::Generic(
                "error: sent an undefined File object from the main thread".to_string(),
            )),
            MainToWorkerMessage::ErrorVlcAccessFileUndefined => Err(VlcError::Generic(
                "error: vlc_access_file object is not defined".to_string(),
            )),
            MainToWorkerMessage::ErrorRequestFileMessageWithoutId => Err(VlcError::Generic(
                "error: request file message send without an id".to_string(),
            )),
            MainToWorkerMessage::ErrorMissingFile => Err(VlcError::NotFound(
                "error: missing file, bad id or vlc_access_file[id] is not defined".to_string(),
            )),
        }
    }

    fn get_js_file_size(&self, access_id: u64) -> VlcResult<u64> {
        let bound_id = self
            .slots
            .get(&access_id)
            .and_then(|v| *v)
            .ok_or_else(|| VlcError::Generic("get_js_file_size: missing worker_js_file".into()))?;
        let files = self
            .vlc_access_file
            .as_ref()
            .ok_or_else(|| VlcError::Generic("vlc_access_file is undefined".into()))?;
        let data = files
            .get(&bound_id)
            .ok_or_else(|| VlcError::NotFound(format!("missing file id {bound_id}")))?;
        Ok(data.len() as u64)
    }

    fn read_slice(&self, access_id: u64, offset: u64, dst: &mut [u8]) -> VlcResult<usize> {
        let bound_id = self
            .slots
            .get(&access_id)
            .and_then(|v| *v)
            .ok_or_else(|| VlcError::Generic("read_slice: missing worker_js_file".into()))?;
        let files = self
            .vlc_access_file
            .as_ref()
            .ok_or_else(|| VlcError::Generic("vlc_access_file is undefined".into()))?;
        let data = files
            .get(&bound_id)
            .ok_or_else(|| VlcError::NotFound(format!("missing file id {bound_id}")))?;

        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        if start >= data.len() {
            return Ok(0);
        }
        let available = data.len() - start;
        let to_copy = dst.len().min(available);
        dst[..to_copy].copy_from_slice(&data[start..start + to_copy]);
        Ok(to_copy)
    }

    fn close_access_slot(&mut self, access_id: u64) {
        if let Some(slot) = self.slots.get_mut(&access_id) {
            *slot = None;
        }
    }
}

/// Parses the base-10 file ID from `p_access->psz_location` (or `emjsfile://<id>`).
///
/// Mirrors `strtol(p_access->psz_location, &endPtr, 10)` in `EmFileOpen`:
/// rejects empty strings and any trailing non-digit characters.
pub fn parse_js_file_id(location: &str) -> VlcResult<i64> {
    let raw = location.strip_prefix(EMJSFILE_SCHEME).unwrap_or(location);
    let trimmed = raw.trim_start();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "failed init uri has invalid id!".to_string(),
        ));
    }

    // `strtol(..., 10)` rejects trailing non-digits via `*endPtr != '\0'`.
    let digits = trimmed
        .strip_prefix('-')
        .or_else(|| trimmed.strip_prefix('+'))
        .unwrap_or(trimmed);

    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::InvalidArg(
            "failed init uri has invalid id!".to_string(),
        ));
    }

    trimmed
        .parse::<i64>()
        .map_err(|_| VlcError::InvalidArg("failed init uri id out of range!".to_string()))
}

/// Pure-Rust representation of an opened `emjsfile` access stream.
#[derive(Debug, Clone)]
pub struct EmJsFileAccess<B: JsFileBridge> {
    access_id: u64,
    file_id: i64,
    sys: AccessSys,
    file_caching_ms: i64,
    bridge: B,
    closed: bool,
}

impl<B: JsFileBridge> EmJsFileAccess<B> {
    /// Opens an `emjsfile` access instance (`EmFileOpen` in `modules/access/emjsfile.c`).
    pub fn open(
        access_id: u64,
        location: &str,
        file_caching_ms: Option<i64>,
        mut bridge: B,
    ) -> VlcResult<Self> {
        bridge.init_access_slot(access_id);

        let file_id = match parse_js_file_id(location) {
            Ok(id) => id,
            Err(_) => {
                bridge.close_access_slot(access_id);
                return Err(VlcError::Generic(
                    "error: failed init uri has invalid id!".to_string(),
                ));
            }
        };

        if let Err(err) = bridge.init_js_file(access_id, file_id) {
            bridge.close_access_slot(access_id);
            return Err(match err {
                VlcError::Timeout => VlcError::Timeout,
                _ => VlcError::Generic("EMJsFile error: failed init!".to_string()),
            });
        }

        let js_file_size = match bridge.get_js_file_size(access_id) {
            Ok(size) => size,
            Err(_) => {
                bridge.close_access_slot(access_id);
                return Err(VlcError::Generic(
                    "EMJsFile error: could not get file size!".to_string(),
                ));
            }
        };

        Ok(Self {
            access_id,
            file_id,
            sys: AccessSys {
                offset: 0,
                js_file_size,
            },
            file_caching_ms: file_caching_ms.unwrap_or(DEFAULT_FILE_CACHING_MS).max(0),
            bridge,
            closed: false,
        })
    }

    /// Reads up to `buf.len()` bytes starting at the current stream offset (`Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Generic("emjsfile access is closed".to_string()));
        }

        let offset = self.sys.offset;
        let js_file_size = self.sys.js_file_size;

        if offset >= js_file_size {
            return Ok(0);
        }

        let remaining = js_file_size - offset;
        let max_size = usize::try_from(remaining).unwrap_or(usize::MAX);
        let to_read = buf.len().min(max_size);
        if to_read == 0 {
            return Ok(0);
        }

        let read_bytes = self
            .bridge
            .read_slice(self.access_id, offset, &mut buf[..to_read])?;
        self.sys.offset = self.sys.offset.saturating_add(read_bytes as u64);
        Ok(read_bytes)
    }

    /// Seeks to `offset` (`Seek` in `modules/access/emjsfile.c`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("emjsfile access is closed".to_string()));
        }
        self.sys.offset = offset;
        Ok(())
    }

    /// Handles `STREAM_*` control queries (`Control` in `modules/access/emjsfile.c`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        if self.closed {
            return Err(VlcError::Generic("emjsfile access is closed".to_string()));
        }

        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanFastSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlValue::Bool(true)),
            StreamControlQuery::GetSize => Ok(StreamControlValue::Size(self.sys.js_file_size)),
            StreamControlQuery::GetPtsDelay => {
                Ok(StreamControlValue::PtsDelay(vlc_tick_from_ms(self.file_caching_ms)))
            }
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
        }
    }

    /// Closes the access stream (`EmFileClose` in `modules/access/emjsfile.c`).
    pub fn close(&mut self) {
        if !self.closed {
            self.bridge.close_access_slot(self.access_id);
            self.closed = true;
        }
    }

    /// Returns the immutable `AccessSys` state snapshot.
    pub fn sys(&self) -> &AccessSys {
        &self.sys
    }

    /// Returns the resolved numeric file ID.
    pub fn file_id(&self) -> i64 {
        self.file_id
    }

    /// Returns whether `close` has been invoked.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl<B: JsFileBridge> Drop for EmJsFileAccess<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_invalid_file_ids() {
        assert_eq!(parse_js_file_id("0"), Ok(0));
        assert_eq!(parse_js_file_id("42"), Ok(42));
        assert_eq!(parse_js_file_id("emjsfile://123"), Ok(123));
        assert_eq!(parse_js_file_id("  +7"), Ok(7));
        assert!(parse_js_file_id("").is_err());
        assert!(parse_js_file_id("12abc").is_err());
        assert!(parse_js_file_id("emjsfile://notanid").is_err());
    }

    #[test]
    fn open_read_seek_and_eof_clamp() {
        let mut bridge = MemoryJsFileBridge::new();
        bridge.insert_file(7, b"Hello, Emscripten!".to_vec());

        let mut access = EmJsFileAccess::open(1, "emjsfile://7", Some(450), bridge).unwrap();
        assert_eq!(access.file_id(), 7);
        assert_eq!(access.sys().js_file_size, 18);
        assert_eq!(access.sys().offset, 0);

        let mut head = [0u8; 5];
        assert_eq!(access.read(&mut head).unwrap(), 5);
        assert_eq!(&head, b"Hello");
        assert_eq!(access.sys().offset, 5);

        access.seek(7).unwrap();
        let mut tail = [0u8; 32];
        let n = access.read(&mut tail).unwrap();
        assert_eq!(n, 11);
        assert_eq!(&tail[..n], b"Emscripten!");
        assert_eq!(access.sys().offset, 18);

        assert_eq!(access.read(&mut tail).unwrap(), 0);
        access.seek(100).unwrap();
        assert_eq!(access.read(&mut tail).unwrap(), 0);
    }

    #[test]
    fn control_queries_match_upstream_capabilities_and_pts_delay() {
        let mut bridge = MemoryJsFileBridge::new();
        bridge.insert_file(3, vec![1, 2, 3, 4]);

        let access = EmJsFileAccess::open(9, "3", Some(250), bridge).unwrap();
        assert_eq!(
            access.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanControlPace).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlValue::Size(4)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlValue::PtsDelay(vlc_tick_from_ms(250))
        );
        assert_eq!(
            access
                .control(StreamControlQuery::SetPauseState(true))
                .unwrap(),
            StreamControlValue::Ack
        );
    }

    #[test]
    fn handles_missing_file_undefined_registry_and_timeout_errors() {
        let bridge_missing = MemoryJsFileBridge::new();
        assert!(EmJsFileAccess::open(1, "99", None, bridge_missing).is_err());

        let mut bridge_undef = MemoryJsFileBridge::new();
        bridge_undef.vlc_access_file = None;
        assert!(EmJsFileAccess::open(2, "0", None, bridge_undef).is_err());

        let mut bridge_timeout = MemoryJsFileBridge::new();
        bridge_timeout.insert_file(0, vec![42]);
        bridge_timeout.force_timeout = true;
        assert_eq!(
            EmJsFileAccess::open(3, "0", None, bridge_timeout).unwrap_err(),
            VlcError::Timeout
        );
    }

    #[test]
    fn close_marks_stream_closed_and_clears_slot() {
        let mut bridge = MemoryJsFileBridge::new();
        bridge.insert_file(1, vec![9, 8, 7]);
        let mut access = EmJsFileAccess::open(5, "1", None, bridge).unwrap();

        assert!(!access.is_closed());
        access.close();
        assert!(access.is_closed());

        let mut buf = [0u8; 2];
        assert!(access.read(&mut buf).is_err());
        assert!(access.seek(0).is_err());
        assert!(access.control(StreamControlQuery::GetSize).is_err());
    }
}
