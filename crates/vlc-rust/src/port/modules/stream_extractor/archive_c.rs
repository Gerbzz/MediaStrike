//! Pure-Rust port of `videolan/vlc` `modules/stream_extractor/archive.c`.
//!
//! Upstream source: `videolan/vlc` — `modules/stream_extractor/archive.c`
//! Copyright (C) 2016 VLC authors and VideoLAN (Authors: Filip Roséen <filip@atch.se>)
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).
//!
//! Provides a `libarchive`-compatible stream directory (`ArchiveDirectory`) and
//! stream extractor (`ArchiveExtractor`) abstraction, including archive magic-byte
//! probing, multi-volume callback routing, subentry seeking, buffered block reads,
//! and dumb-seek fallback with two-attempt rollback.

use crate::prelude::*;
use std::io::{self, Read as _, Seek as _, SeekFrom};

/// Upstream module capability string for the directory submodule.
pub const MODULE_CAPABILITY_DIRECTORY: &str = "stream_directory";
/// Upstream module capability string for the extractor submodule.
pub const MODULE_CAPABILITY_EXTRACTOR: &str = "stream_extractor";
/// Upstream module priority score.
pub const MODULE_SCORE: i32 = 99;
/// Upstream subcategory identifier (`SUBCAT_INPUT_STREAM_FILTER`).
pub const SUBCAT_INPUT_STREAM_FILTER: &str = "input/stream_filter";
/// Upstream description for the directory module.
pub const MODULE_DESCRIPTION_DIRECTORY: &str = "libarchive based stream directory";
/// Upstream description for the extractor module.
pub const MODULE_DESCRIPTION_EXTRACTOR: &str = "libarchive based stream extractor";

/// Internal read buffer size (`uint8_t buffer[8192]` in `private_sys_t`).
pub const ARCHIVE_BUFFER_SIZE: usize = 8192;

/// Status codes mirroring `libarchive` (`ARCHIVE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ArchiveStatus {
    Ok = 0,
    Eof = 1,
    Retry = -10,
    Warn = -20,
    Failed = -25,
    Fatal = -30,
}

/// Seek origin mirroring POSIX `SEEK_SET`, `SEEK_CUR`, `SEEK_END`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SeekWhence {
    Set,
    Current,
    End,
}

/// Archive container/compression format identified during header probing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ArchiveFormatKind {
    Tar,
    Rar5,
    Rar4,
    SevenZip,
    Xar,
    Zip,
    Lha,
    Gzip,
    Pax,
    Cpio,
    Cab,
}

/// Single magic-byte signature entry used by [`probe_bytes`] and [`probe_stream`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MagicSignature {
    pub offset: usize,
    pub bytes: &'static [u8],
    pub format: ArchiveFormatKind,
}

/// Magic signatures ported verbatim from `probe()` in `modules/stream_extractor/archive.c`.
/// Ordered with the largest offset (`ustar` at offset 257) first so the peek length
/// can be computed directly from `ARCHIVE_MAGIC_SIGNATURES[0]`.
pub const ARCHIVE_MAGIC_SIGNATURES: &[MagicSignature] = &[
    MagicSignature {
        offset: 257,
        bytes: b"ustar",
        format: ArchiveFormatKind::Tar,
    },
    MagicSignature {
        offset: 0,
        bytes: b"Rar!\x1A\x07\x01\x00",
        format: ArchiveFormatKind::Rar5,
    },
    MagicSignature {
        offset: 0,
        bytes: b"Rar!\x1A\x07\x00",
        format: ArchiveFormatKind::Rar4,
    },
    MagicSignature {
        offset: 0,
        bytes: b"7z\xBC\xAF\x27\x1C",
        format: ArchiveFormatKind::SevenZip,
    },
    MagicSignature {
        offset: 0,
        bytes: b"xar!",
        format: ArchiveFormatKind::Xar,
    },
    MagicSignature {
        offset: 0,
        bytes: b"PK\x03\x04",
        format: ArchiveFormatKind::Zip,
    },
    MagicSignature {
        offset: 0,
        bytes: b"PK\x05\x06",
        format: ArchiveFormatKind::Zip,
    },
    MagicSignature {
        offset: 0,
        bytes: b"PK\x07\x08",
        format: ArchiveFormatKind::Zip,
    },
    MagicSignature {
        offset: 2,
        bytes: b"-lh",
        format: ArchiveFormatKind::Lha,
    },
    MagicSignature {
        offset: 0,
        bytes: b"\x1f\x8b\x08",
        format: ArchiveFormatKind::Gzip,
    },
    MagicSignature {
        offset: 0,
        bytes: b"PAX",
        format: ArchiveFormatKind::Pax,
    },
    MagicSignature {
        offset: 0,
        bytes: b"070707",
        format: ArchiveFormatKind::Cpio,
    },
    MagicSignature {
        offset: 0,
        bytes: b"070701",
        format: ArchiveFormatKind::Cpio,
    },
    MagicSignature {
        offset: 0,
        bytes: b"070702",
        format: ArchiveFormatKind::Cpio,
    },
    MagicSignature {
        offset: 0,
        bytes: b"MSCH",
        format: ArchiveFormatKind::Cab,
    },
];

/// Maximum peek window required by [`ARCHIVE_MAGIC_SIGNATURES`] (`257 + 5 = 262`).
pub const MAX_PROBE_PEEK_LEN: usize =
    ARCHIVE_MAGIC_SIGNATURES[0].offset + ARCHIVE_MAGIC_SIGNATURES[0].bytes.len();

/// Archive entry file type mirroring `AE_IF*` from `archive_entry.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ArchiveFileType {
    Regular,
    Directory,
    Symlink,
    Other(u32),
}

/// Metadata for a single archive entry (`struct archive_entry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveEntry {
    pub pathname: String,
    pub file_type: ArchiveFileType,
    pub size: Option<u64>,
    pub mtime: Option<u64>,
}

impl ArchiveEntry {
    pub fn new(pathname: impl Into<String>, file_type: ArchiveFileType) -> Self {
        Self {
            pathname: pathname.into(),
            file_type,
            size: None,
            mtime: None,
        }
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = Some(size);
        self
    }

    pub fn with_mtime(mut self, mtime: u64) -> Self {
        self.mtime = Some(mtime);
        self
    }

    pub fn size_is_set(&self) -> bool {
        self.size.is_some()
    }

    pub fn mtime_is_set(&self) -> bool {
        self.mtime.is_some()
    }
}

/// Stream control queries handled by [`ArchiveExtractor::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    CanFastSeek,
    CanSeek,
    GetSize,
    GetMtime,
    Other(i32),
}

/// Value returned by [`ArchiveExtractor::control`] and [`ArchiveSourceStream::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    U64(u64),
    None,
}

/// Directory item produced by [`ArchiveDirectory::read_dir`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveDirItem {
    pub mrl: String,
    pub name: String,
    pub mtime: Option<i64>,
    pub size: Option<i64>,
}

/// Log severity level corresponding to `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ArchiveLogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded diagnostic log message from archive operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveLogEntry {
    pub level: ArchiveLogLevel,
    pub message: String,
}

/// Abstraction over VLC's `stream_t` used by `archive.c`.
pub trait ArchiveSourceStream {
    /// Reads up to `buf.len()` bytes (`vlc_stream_Read` with non-NULL destination).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Skips up to `len` bytes by reading and discarding (`vlc_stream_Read(s, NULL, len)`).
    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let mut scratch = [0u8; 4096];
        let mut remaining = len;
        let mut total = 0usize;
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            let n = self.read(&mut scratch[..chunk])?;
            if n == 0 {
                break;
            }
            total += n;
            remaining -= n;
        }
        Ok(total)
    }

    /// Peeks up to `len` bytes without advancing the stream offset (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Seeks to `offset` (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Returns the current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Returns the total stream size if known (`stream_Size`).
    fn size(&self) -> Option<u64>;

    /// Queries whether the underlying stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> VlcResult<bool>;

    /// Generic stream control passthrough (`vlc_stream_vaControl`).
    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek => Ok(StreamControlValue::Bool(self.can_seek()?)),
            StreamQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
            StreamQuery::GetSize => match self.size() {
                Some(sz) => Ok(StreamControlValue::U64(sz)),
                None => Err(VlcError::Generic("stream size unavailable".into())),
            },
            StreamQuery::GetMtime | StreamQuery::Other(_) => {
                Err(VlcError::Unsupported("unsupported stream control query".into()))
            }
        }
    }
}

/// In-memory [`ArchiveSourceStream`] backed by an `io::Cursor<Vec<u8>>`.
#[derive(Debug, Clone)]
pub struct MemorySourceStream {
    cursor: io::Cursor<Vec<u8>>,
    seekable: bool,
    fail_on_seek: bool,
    fail_can_seek_query: bool,
}

impl MemorySourceStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            cursor: io::Cursor::new(data),
            seekable: true,
            fail_on_seek: false,
            fail_can_seek_query: false,
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn with_fail_on_seek(mut self, fail: bool) -> Self {
        self.fail_on_seek = fail;
        self
    }

    pub fn with_fail_can_seek_query(mut self, fail: bool) -> Self {
        self.fail_can_seek_query = fail;
        self
    }
}

impl ArchiveSourceStream for MemorySourceStream {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.cursor
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let pos = self.cursor.position() as usize;
        let slice = self.cursor.get_ref();
        if pos >= slice.len() {
            return Ok(Vec::new());
        }
        let end = pos.saturating_add(len).min(slice.len());
        Ok(slice[pos..end].to_vec())
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.seekable || self.fail_on_seek {
            return Err(VlcError::Generic("stream seek failed".into()));
        }
        self.cursor
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn tell(&self) -> u64 {
        self.cursor.position()
    }

    fn size(&self) -> Option<u64> {
        Some(self.cursor.get_ref().len() as u64)
    }

    fn can_seek(&self) -> VlcResult<bool> {
        if self.fail_can_seek_query {
            Err(VlcError::Generic("STREAM_CAN_SEEK query failed".into()))
        } else {
            Ok(self.seekable)
        }
    }
}

/// Resource node corresponding to `struct libarchive_callback_t`.
pub struct LibarchiveCallback {
    pub url: Option<String>,
    pub is_mother_stream: bool,
    pub source: Option<Box<dyn ArchiveSourceStream>>,
}

/// Callback registry and I/O buffer shared with the archive backend (`libarchive_*_cb`).
pub struct CallbackRegistry {
    pub nodes: Vec<LibarchiveCallback>,
    pub active_idx: usize,
    pub b_dead: bool,
    pub b_seekable_source: bool,
    pub buffer: [u8; ARCHIVE_BUFFER_SIZE],
    pub last_error: Option<String>,
}

impl CallbackRegistry {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            active_idx: 0,
            b_dead: false,
            b_seekable_source: false,
            buffer: [0u8; ARCHIVE_BUFFER_SIZE],
            last_error: None,
        }
    }

    /// Appends a resource node (`archive_push_resource`).
    pub fn push_resource(
        &mut self,
        source: Option<Box<dyn ArchiveSourceStream>>,
        url: Option<String>,
        is_mother_stream: bool,
    ) {
        self.nodes.push(LibarchiveCallback {
            url,
            is_mother_stream,
            source,
        });
    }

    /// `libarchive_exit_cb`: rewinds the mother stream without closing it, or drops
    /// auxiliary multi-volume streams.
    pub fn exit_cb(&mut self, idx: usize) -> ArchiveStatus {
        let Some(cb) = self.nodes.get_mut(idx) else {
            return ArchiveStatus::Fatal;
        };

        if cb.is_mother_stream {
            // DO NOT CLOSE OUR MOTHER STREAM
            if !self.b_dead {
                let Some(source) = cb.source.as_mut() else {
                    return ArchiveStatus::Fatal;
                };
                if source.seek(0).is_err() {
                    return ArchiveStatus::Fatal;
                }
            }
        } else if cb.source.is_some() {
            cb.source = None;
        }

        ArchiveStatus::Ok
    }

    /// `libarchive_jump_cb`: exits the current volume stream and opens `next_idx`.
    pub fn jump_cb(
        &mut self,
        current_idx: usize,
        next_idx: usize,
        opener: &dyn Fn(&str) -> VlcResult<Box<dyn ArchiveSourceStream>>,
    ) -> ArchiveStatus {
        if self.exit_cb(current_idx) != ArchiveStatus::Ok {
            return ArchiveStatus::Fatal;
        }

        let Some(next_cb) = self.nodes.get_mut(next_idx) else {
            return ArchiveStatus::Fatal;
        };

        if next_cb.source.is_none() {
            if let Some(url) = next_cb.url.as_deref() {
                if let Ok(stream) = opener(url) {
                    next_cb.source = Some(stream);
                }
            }
        }

        if next_cb.source.is_some() {
            self.active_idx = next_idx;
            ArchiveStatus::Ok
        } else {
            ArchiveStatus::Fatal
        }
    }

    /// `libarchive_skip_cb`: seeks forward when seekable, otherwise reads/discards.
    pub fn skip_cb(&mut self, idx: usize, request: i64) -> Result<i64, ArchiveStatus> {
        if request < 0 {
            return Err(ArchiveStatus::Fatal);
        }
        let cb = self.nodes.get_mut(idx).ok_or(ArchiveStatus::Fatal)?;
        let source = cb.source.as_mut().ok_or(ArchiveStatus::Fatal)?;

        if self.b_seekable_source {
            let cur = source.tell();
            let target = cur
                .checked_add(request as u64)
                .ok_or(ArchiveStatus::Fatal)?;
            if source.seek(target).is_err() {
                return Err(ArchiveStatus::Fatal);
            }
            return Ok(request);
        }

        match source.skip(request as usize) {
            Ok(read) => Ok(read as i64),
            Err(_) => Err(ArchiveStatus::Fatal),
        }
    }

    /// `libarchive_seek_cb`: resolves `SEEK_SET`/`SEEK_CUR`/`SEEK_END` and seeks.
    pub fn seek_cb(
        &mut self,
        idx: usize,
        offset: i64,
        whence: SeekWhence,
    ) -> Result<i64, ArchiveStatus> {
        let cb = self.nodes.get_mut(idx).ok_or(ArchiveStatus::Fatal)?;
        let source = cb.source.as_mut().ok_or(ArchiveStatus::Fatal)?;

        let whence_pos = match whence {
            SeekWhence::Set => 0i64,
            SeekWhence::Current => {
                i64::try_from(source.tell()).map_err(|_| ArchiveStatus::Fatal)?
            }
            SeekWhence::End => {
                let sz = source.size().ok_or(ArchiveStatus::Fatal)?;
                i64::try_from(sz).map_err(|_| ArchiveStatus::Fatal)?
            }
        };

        // Mirrors `whence_pos < -offset` without signed overflow.
        let target = whence_pos.checked_add(offset).ok_or(ArchiveStatus::Fatal)?;
        if target < 0 {
            return Err(ArchiveStatus::Fatal);
        }

        if source.seek(target as u64).is_err() {
            return Err(ArchiveStatus::Fatal);
        }

        i64::try_from(source.tell()).map_err(|_| ArchiveStatus::Fatal)
    }

    /// `libarchive_read_cb`: reads into `self.buffer` and returns the populated slice.
    pub fn read_cb(&mut self, idx: usize) -> Result<&[u8], ArchiveStatus> {
        let cb = self.nodes.get_mut(idx).ok_or(ArchiveStatus::Fatal)?;
        let source = cb.source.as_mut().ok_or(ArchiveStatus::Fatal)?;

        match source.read(&mut self.buffer) {
            Ok(n) => Ok(&self.buffer[..n]),
            Err(err) => {
                self.last_error = Some(format!("libarchive_read_cb failed = {err}"));
                Err(ArchiveStatus::Fatal)
            }
        }
    }
}

impl Default for CallbackRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Data block yielded by `archive_read_data_block`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveDataBlock {
    pub data: Vec<u8>,
    pub offset: i64,
}

/// Backend interface modeling the `libarchive` read handle (`struct archive *`).
pub trait ArchiveBackend {
    fn set_seek_enabled(&mut self, enabled: bool) -> Result<(), ArchiveStatus>;
    fn support_filter_all(&mut self);
    fn support_format_all(&mut self);
    fn set_switch_enabled(&mut self, enabled: bool) -> Result<(), ArchiveStatus>;
    fn append_callback_data(&mut self, callback_index: usize) -> Result<(), ArchiveStatus>;
    fn open(&mut self, callbacks: &mut CallbackRegistry) -> Result<(), ArchiveStatus>;
    fn next_header(
        &mut self,
        callbacks: &mut CallbackRegistry,
    ) -> (ArchiveStatus, Option<ArchiveEntry>);
    fn read_data_block(
        &mut self,
        callbacks: &mut CallbackRegistry,
    ) -> (ArchiveStatus, Option<ArchiveDataBlock>);
    fn data_skip(&mut self, callbacks: &mut CallbackRegistry) -> ArchiveStatus;
    fn seek_data(
        &mut self,
        callbacks: &mut CallbackRegistry,
        offset: i64,
        whence: SeekWhence,
    ) -> i64;
    fn error_string(&self) -> &str;
    fn set_error(&mut self, status: ArchiveStatus, message: String);
    fn close(&mut self, callbacks: &mut CallbackRegistry);
}

/// Factory creating fresh [`ArchiveBackend`] handles (used on open and reset).
pub trait ArchiveBackendFactory {
    fn create(&self) -> VlcResult<Box<dyn ArchiveBackend>>;
}

/// Probes an in-memory header slice against [`ARCHIVE_MAGIC_SIGNATURES`].
pub fn probe_bytes(peek: &[u8]) -> Option<ArchiveFormatKind> {
    for sig in ARCHIVE_MAGIC_SIGNATURES {
        let end = sig.offset.saturating_add(sig.bytes.len());
        if peek.len() < end {
            continue;
        }
        if &peek[sig.offset..end] == sig.bytes {
            return Some(sig.format);
        }
    }
    None
}

/// Probes a stream for known archive signatures (`probe()` in `archive.c`).
pub fn probe_stream(source: &mut dyn ArchiveSourceStream) -> VlcResult<ArchiveFormatKind> {
    let peeked = source.peek(MAX_PROBE_PEEK_LEN)?;
    probe_bytes(&peeked).ok_or_else(|| VlcError::Generic("unrecognized archive header".into()))
}

/// Encodes a subentry path into a VLC stream-extractor MRL (`vlc_stream_extractor_CreateMRL`).
pub fn create_extractor_mrl(
    base_url: Option<&str>,
    subentry: &str,
    volumes: &[String],
) -> String {
    let mut encoded = String::with_capacity(subentry.len());
    for byte in subentry.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~' | '/') {
            encoded.push(ch);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{byte:02X}"));
        }
    }

    let prefix = base_url.unwrap_or("");
    let mut mrl = format!("{prefix}#!{encoded}");
    if !volumes.is_empty() {
        mrl.push_str("?volumes=");
        mrl.push_str(&volumes.join(","));
    }
    mrl
}

/// Core internal state mirroring `struct private_sys_t` in `archive.c`.
pub struct ArchiveSys {
    pub archive: Option<Box<dyn ArchiveBackend>>,
    pub entry: Option<ArchiveEntry>,
    pub b_dead: bool,
    pub b_eof: bool,
    pub offset: u64,
    pub b_seekable_source: bool,
    pub b_seekable_archive: bool,
    pub callbacks: CallbackRegistry,
    pub last_arcbuf: Option<(Vec<u8>, usize)>,
    pub base_url: Option<String>,
    pub volumes: Vec<String>,
    pub logs: Vec<ArchiveLogEntry>,
    factory: Box<dyn ArchiveBackendFactory>,
}

impl ArchiveSys {
    fn log(&mut self, level: ArchiveLogLevel, message: impl Into<String>) {
        self.logs.push(ArchiveLogEntry {
            level,
            message: message.into(),
        });
    }

    /// `setup()`: allocates `ArchiveSys` and registers the mother stream + volume URLs.
    pub fn setup(
        source: Box<dyn ArchiveSourceStream>,
        volumes: Vec<String>,
        base_url: Option<String>,
        factory: Box<dyn ArchiveBackendFactory>,
    ) -> Self {
        let mut callbacks = CallbackRegistry::new();
        callbacks.push_resource(Some(source), None, true);
        for vol in &volumes {
            callbacks.push_resource(None, Some(vol.clone()), false);
        }

        Self {
            archive: None,
            entry: None,
            b_dead: false,
            b_eof: false,
            offset: 0,
            b_seekable_source: false,
            b_seekable_archive: false,
            callbacks,
            last_arcbuf: None,
            base_url,
            volumes,
            logs: Vec::new(),
            factory,
        }
    }

    /// `archive_init()`: creates backend, probes seek capability, registers callbacks, and opens.
    pub fn archive_init(&mut self) -> VlcResult<()> {
        let mut archive = match self.factory.create() {
            Ok(arc) => arc,
            Err(err) => {
                self.log(
                    ArchiveLogLevel::Debug,
                    format!("unable to create libarchive handle: {err}"),
                );
                return Err(err);
            }
        };

        self.b_seekable_archive = false;

        let can_seek = self
            .callbacks
            .nodes
            .first()
            .and_then(|n| n.source.as_ref())
            .map(|s| s.can_seek())
            .transpose();

        match can_seek {
            Ok(Some(v)) => self.b_seekable_source = v,
            _ => {
                self.log(
                    ArchiveLogLevel::Warn,
                    "unable to query whether source stream can seek",
                );
                self.b_seekable_source = false;
            }
        }
        self.callbacks.b_seekable_source = self.b_seekable_source;

        if self.b_seekable_source && archive.set_seek_enabled(true).is_err() {
            self.log(
                ArchiveLogLevel::Error,
                "archive_read_set_callback failed, aborting.",
            );
            return Err(VlcError::Generic("set_seek_callback failed".into()));
        }

        archive.support_filter_all();
        archive.support_format_all();

        if archive.set_switch_enabled(true).is_err() {
            self.log(
                ArchiveLogLevel::Error,
                "archive_read_set_switch_callback failed, aborting.",
            );
            return Err(VlcError::Generic("set_switch_callback failed".into()));
        }

        for idx in 0..self.callbacks.nodes.len() {
            if archive.append_callback_data(idx).is_err() {
                return Err(VlcError::Generic("append_callback_data failed".into()));
            }
        }

        if archive.open(&mut self.callbacks).is_err() {
            let err_msg = archive.error_string().to_owned();
            self.log(ArchiveLogLevel::Debug, format!("libarchive: {err_msg}"));
            return Err(VlcError::Generic(err_msg));
        }

        self.archive = Some(archive);
        Ok(())
    }

    /// `archive_clean()`: releases the active entry and closes/drops the archive handle.
    pub fn archive_clean(&mut self) {
        self.entry = None;
        if let Some(mut arc) = self.archive.take() {
            arc.close(&mut self.callbacks);
        }
    }

    /// `archive_seek_subentry()`: scans archive headers for `subentry` and clones it.
    pub fn archive_seek_subentry(&mut self, subentry: &str) -> VlcResult<()> {
        let mut arc = self
            .archive
            .take()
            .ok_or_else(|| VlcError::Generic("archive not initialized".into()))?;

        let mut status;
        loop {
            let (st, maybe_entry) = arc.next_header(&mut self.callbacks);
            status = st;
            if status != ArchiveStatus::Ok {
                break;
            }
            if let Some(entry) = maybe_entry {
                if entry.pathname == subentry {
                    self.entry = Some(entry);
                    break;
                }
            }
            let _ = arc.data_skip(&mut self.callbacks);
        }

        match status {
            ArchiveStatus::Ok => {}
            ArchiveStatus::Warn => {
                let err = arc.error_string().to_owned();
                self.log(ArchiveLogLevel::Warn, format!("libarchive: {err}"));
                arc.set_error(
                    ArchiveStatus::Fatal,
                    format!("archive does not contain >>> {subentry} <<<"),
                );
                self.archive = Some(arc);
                return Err(VlcError::NotFound(subentry.to_string()));
            }
            ArchiveStatus::Eof | ArchiveStatus::Fatal | ArchiveStatus::Retry | ArchiveStatus::Failed => {
                arc.set_error(
                    ArchiveStatus::Fatal,
                    format!("archive does not contain >>> {subentry} <<<"),
                );
                self.archive = Some(arc);
                return Err(VlcError::NotFound(subentry.to_string()));
            }
        }

        if self.b_seekable_source && arc.seek_data(&mut self.callbacks, 0, SeekWhence::Current) >= 0
        {
            self.b_seekable_archive = true;
        }

        self.archive = Some(arc);
        Ok(())
    }

    /// `CommonClose()`: marks dead, cleans archive handle, and releases resources.
    pub fn close(&mut self) {
        self.b_dead = true;
        self.callbacks.b_dead = true;
        self.archive_clean();
        self.callbacks.nodes.clear();
    }

    /// `CommonOpen()`: probes mother stream, builds `ArchiveSys`, and initializes backend.
    pub fn open(
        mut source: Box<dyn ArchiveSourceStream>,
        volumes: Vec<String>,
        base_url: Option<String>,
        factory: Box<dyn ArchiveBackendFactory>,
    ) -> VlcResult<Self> {
        probe_stream(source.as_mut())?;
        let mut sys = Self::setup(source, volumes, base_url, factory);
        if let Err(err) = sys.archive_init() {
            sys.close();
            return Err(err);
        }
        Ok(sys)
    }
}

impl Drop for ArchiveSys {
    fn drop(&mut self) {
        self.close();
    }
}

/// Stream directory frontend (`stream_directory_t` / `DirectoryOpen`, `ReadDir`, `DirectoryClose`).
pub struct ArchiveDirectory {
    pub sys: ArchiveSys,
}

impl ArchiveDirectory {
    /// `DirectoryOpen`: opens and probes the archive for directory enumeration.
    pub fn open(
        source: Box<dyn ArchiveSourceStream>,
        volumes: Vec<String>,
        base_url: Option<String>,
        factory: Box<dyn ArchiveBackendFactory>,
    ) -> VlcResult<Self> {
        let sys = ArchiveSys::open(source, volumes, base_url, factory)?;
        Ok(Self { sys })
    }

    /// `ReadDir`: iterates entries in the archive, skipping directories and emitting file items.
    pub fn read_dir(&mut self) -> VlcResult<Vec<ArchiveDirItem>> {
        let mut arc = self
            .sys
            .archive
            .take()
            .ok_or_else(|| VlcError::Generic("archive not initialized".into()))?;

        let mut items = Vec::new();
        let mut status;

        loop {
            let (st, maybe_entry) = arc.next_header(&mut self.sys.callbacks);
            status = st;
            if status != ArchiveStatus::Ok {
                break;
            }

            let Some(entry) = maybe_entry else {
                break;
            };

            if entry.file_type == ArchiveFileType::Directory {
                continue;
            }

            if entry.pathname.is_empty() {
                break;
            }

            let mrl = create_extractor_mrl(
                self.sys.base_url.as_deref(),
                &entry.pathname,
                &self.sys.volumes,
            );

            items.push(ArchiveDirItem {
                mrl,
                name: entry.pathname,
                mtime: entry.mtime.and_then(|v| i64::try_from(v).ok()),
                size: entry.size.and_then(|v| i64::try_from(v).ok()),
            });

            if arc.data_skip(&mut self.sys.callbacks) != ArchiveStatus::Ok {
                break;
            }
        }

        self.sys.archive = Some(arc);

        let success = !items.is_empty() || status == ArchiveStatus::Eof;
        if success {
            Ok(items)
        } else {
            Err(VlcError::Generic("failed to enumerate archive directory".into()))
        }
    }

    /// `DirectoryClose`: closes the directory stream and underlying archive handle.
    pub fn close(mut self) {
        self.sys.close();
    }
}

/// Stream extractor frontend (`stream_extractor_t` / `ExtractorOpen`, `Read`, `Control`, `Seek`).
pub struct ArchiveExtractor {
    pub sys: ArchiveSys,
    pub identifier: String,
}

impl ArchiveExtractor {
    /// `ExtractorOpen`: opens archive and seeks to `identifier` subentry.
    pub fn open(
        source: Box<dyn ArchiveSourceStream>,
        identifier: impl Into<String>,
        volumes: Vec<String>,
        base_url: Option<String>,
        factory: Box<dyn ArchiveBackendFactory>,
    ) -> VlcResult<Self> {
        let identifier = identifier.into();
        let mut sys = ArchiveSys::open(source, volumes, base_url, factory)?;
        if let Err(err) = sys.archive_seek_subentry(&identifier) {
            sys.close();
            return Err(err);
        }
        Ok(Self { sys, identifier })
    }

    /// `archive_extractor_reset()`: rewinds mother stream, re-initializes archive, and re-locates subentry.
    pub fn reset(&mut self) -> VlcResult<()> {
        let seek_res = self
            .sys
            .callbacks
            .nodes
            .first_mut()
            .and_then(|n| n.source.as_mut())
            .ok_or_else(|| VlcError::Generic("missing mother stream".into()))
            .and_then(|s| s.seek(0));

        if seek_res.is_err() {
            self.sys.b_dead = true;
            self.sys.callbacks.b_dead = true;
            return Err(VlcError::Generic("unable to rewind mother stream".into()));
        }

        self.sys.archive_clean();
        if self.sys.archive_init().is_err()
            || self.sys.archive_seek_subentry(&self.identifier).is_err()
        {
            self.sys.b_dead = true;
            self.sys.callbacks.b_dead = true;
            return Err(VlcError::Generic("unable to reset libarchive handle".into()));
        }

        self.sys.offset = 0;
        self.sys.b_eof = false;
        self.sys.b_dead = false;
        self.sys.callbacks.b_dead = false;
        self.sys.last_arcbuf = None;
        Ok(())
    }

    /// `Read()`: reads up to `dst.len()` bytes (or skips `skip_len` when `dst` is `None`).
    pub fn read(&mut self, dst: Option<&mut [u8]>, skip_len: usize) -> usize {
        if self.sys.b_dead || self.sys.entry.is_none() || self.sys.b_eof {
            return 0;
        }

        let requested = match &dst {
            Some(buf) => buf.len(),
            None => skip_len,
        };

        let (block, start_pos) = if let Some((buf, pos)) = self.sys.last_arcbuf.take() {
            (buf, pos)
        } else {
            let Some(mut arc) = self.sys.archive.take() else {
                return 0;
            };
            let (st, maybe_block) = arc.read_data_block(&mut self.sys.callbacks);
            let err_msg = match st {
                ArchiveStatus::Retry
                | ArchiveStatus::Failed
                | ArchiveStatus::Warn
                | ArchiveStatus::Fatal => Some(arc.error_string().to_owned()),
                _ => None,
            };
            self.sys.archive = Some(arc);

            match st {
                ArchiveStatus::Ok => {
                    let blk = maybe_block.unwrap_or(ArchiveDataBlock {
                        data: Vec::new(),
                        offset: self.sys.offset as i64,
                    });
                    debug_assert_eq!(blk.offset, self.sys.offset as i64);
                    (blk.data, 0usize)
                }
                ArchiveStatus::Eof => match maybe_block {
                    Some(blk) if !blk.data.is_empty() => {
                        debug_assert_eq!(blk.offset, self.sys.offset as i64);
                        (blk.data, 0usize)
                    }
                    _ => {
                        self.sys.b_eof = true;
                        return 0;
                    }
                },
                ArchiveStatus::Retry | ArchiveStatus::Failed => {
                    self.sys.log(
                        ArchiveLogLevel::Debug,
                        format!("libarchive: {}", err_msg.unwrap_or_default()),
                    );
                    self.sys.b_eof = true;
                    return 0;
                }
                ArchiveStatus::Warn => {
                    self.sys.log(
                        ArchiveLogLevel::Warn,
                        format!("libarchive: {}", err_msg.unwrap_or_default()),
                    );
                    self.sys.b_eof = true;
                    return 0;
                }
                ArchiveStatus::Fatal => {
                    self.sys.log(
                        ArchiveLogLevel::Error,
                        format!("libarchive: {}", err_msg.unwrap_or_default()),
                    );
                    self.sys.b_dead = true;
                    self.sys.callbacks.b_dead = true;
                    self.sys.b_eof = true;
                    return 0;
                }
            }
        };

        let available = block.len().saturating_sub(start_pos);
        let copied = requested.min(available);

        if let Some(out) = dst {
            out[..copied].copy_from_slice(&block[start_pos..start_pos + copied]);
        }

        if copied < available {
            self.sys.last_arcbuf = Some((block, start_pos + copied));
        }

        self.sys.offset += copied as u64;
        copied
    }

    /// `archive_skip_decompressed()`: discards `*skip` decompressed bytes via `read(None, ...)`.
    pub fn skip_decompressed(&mut self, skip: &mut u64) -> VlcResult<()> {
        while *skip > 0 {
            let chunk = usize::try_from(*skip).unwrap_or(usize::MAX);
            let n = self.read(None, chunk);
            if n < 1 {
                return Err(VlcError::Generic("failed to skip decompressed bytes".into()));
            }
            *skip -= n as u64;
        }
        Ok(())
    }

    /// `Seek()`: seeks to `req` using intrinsic `archive_seek_data` or two-try dumb-seek fallback.
    pub fn seek(&mut self, mut req: u64) -> VlcResult<()> {
        let Some(entry) = self.sys.entry.as_ref() else {
            return Err(VlcError::Generic("no active archive entry".into()));
        };
        if !self.sys.b_seekable_source {
            return Err(VlcError::Generic("source stream is not seekable".into()));
        }

        if let Some(sz) = entry.size {
            if sz <= req {
                self.sys.b_eof = true;
                return Ok(());
            }
        }

        self.sys.b_eof = false;
        let mut ret = Ok(());

        let intrinsic_ok = if !self.sys.b_seekable_archive || self.sys.b_dead {
            false
        } else if let Some(mut arc) = self.sys.archive.take() {
            let res = if let Ok(off) = i64::try_from(req) {
                arc.seek_data(&mut self.sys.callbacks, off, SeekWhence::Set) >= 0
            } else {
                false
            };
            if !res {
                let err = arc.error_string().to_owned();
                self.sys.log(
                    ArchiveLogLevel::Debug,
                    format!("intrinsic seek failed: '{err}' (falling back to dumb seek)"),
                );
            }
            self.sys.archive = Some(arc);
            res
        } else {
            false
        };

        if intrinsic_ok {
            self.sys.last_arcbuf = None;
            self.sys.offset = req;
        } else {
            let mut skip = req.saturating_sub(self.sys.offset);
            let preskip_offset = self.sys.offset;
            let entry_size_for_log = self
                .sys
                .entry
                .as_ref()
                .and_then(|e| e.size)
                .map(|s| s as i64)
                .unwrap_or(-1);

            for _ in 0..2 {
                if req < self.sys.offset || self.sys.b_dead || self.sys.b_eof {
                    if self.reset().is_err() {
                        self.sys.log(
                            ArchiveLogLevel::Error,
                            "unable to reset libarchive handle",
                        );
                        return Err(VlcError::Generic("unable to reset libarchive handle".into()));
                    }
                    skip = req;
                }

                if self.skip_decompressed(&mut skip).is_ok() {
                    break;
                }

                self.sys.log(
                    ArchiveLogLevel::Warn,
                    format!("failed to skip to seek position {req}/{entry_size_for_log}"),
                );
                ret = Err(VlcError::Generic("dumb seek failed".into()));

                req = preskip_offset;
                if req == self.sys.offset {
                    break;
                }
            }
        }

        ret
    }

    /// `Control()`: handles stream control queries or forwards unknown queries to the mother stream.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
            StreamQuery::CanSeek => Ok(StreamControlValue::Bool(self.sys.b_seekable_source)),
            StreamQuery::GetSize => {
                let entry = self
                    .sys
                    .entry
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("no active archive entry".into()))?;
                let size = entry
                    .size
                    .ok_or_else(|| VlcError::Generic("archive entry size unset".into()))?;
                Ok(StreamControlValue::U64(size))
            }
            StreamQuery::GetMtime => {
                let entry = self
                    .sys
                    .entry
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("no active archive entry".into()))?;
                let mtime = entry
                    .mtime
                    .ok_or_else(|| VlcError::Generic("archive entry mtime unset".into()))?;
                Ok(StreamControlValue::U64(mtime))
            }
            other => {
                let source = self
                    .sys
                    .callbacks
                    .nodes
                    .first_mut()
                    .and_then(|n| n.source.as_mut())
                    .ok_or_else(|| VlcError::Generic("missing mother stream".into()))?;
                source.control(other)
            }
        }
    }

    /// `ExtractorClose`: closes the extractor and releases resources.
    pub fn close(mut self) {
        self.sys.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Clone)]
    struct TestArchiveSpec {
        entries: Vec<(ArchiveEntry, Vec<u8>)>,
        seekable_archive: bool,
        fail_read_block_after: Option<usize>,
        eof_status_at_end: ArchiveStatus,
    }

    struct TestArchiveBackend {
        spec: TestArchiveSpec,
        cursor_idx: Option<usize>,
        block_pos: usize,
        blocks_emitted: usize,
        chunk_size: usize,
        error: String,
    }

    struct TestBackendFactory {
        spec: TestArchiveSpec,
        chunk_size: usize,
        open_count: Arc<AtomicUsize>,
    }

    impl ArchiveBackendFactory for TestBackendFactory {
        fn create(&self) -> VlcResult<Box<dyn ArchiveBackend>> {
            Ok(Box::new(TestArchiveBackend {
                spec: self.spec.clone(),
                cursor_idx: None,
                block_pos: 0,
                blocks_emitted: 0,
                chunk_size: self.chunk_size,
                error: String::new(),
            }))
        }
    }

    impl ArchiveBackend for TestArchiveBackend {
        fn set_seek_enabled(&mut self, _enabled: bool) -> Result<(), ArchiveStatus> {
            Ok(())
        }

        fn support_filter_all(&mut self) {}

        fn support_format_all(&mut self) {}

        fn set_switch_enabled(&mut self, _enabled: bool) -> Result<(), ArchiveStatus> {
            Ok(())
        }

        fn append_callback_data(&mut self, _callback_index: usize) -> Result<(), ArchiveStatus> {
            Ok(())
        }

        fn open(&mut self, callbacks: &mut CallbackRegistry) -> Result<(), ArchiveStatus> {
            // Exercise read_cb on the mother stream so callback wiring is verified.
            let _ = callbacks.read_cb(0)?;
            Ok(())
        }

        fn next_header(
            &mut self,
            _callbacks: &mut CallbackRegistry,
        ) -> (ArchiveStatus, Option<ArchiveEntry>) {
            let next = match self.cursor_idx {
                None => 0,
                Some(i) => i + 1,
            };
            if next >= self.spec.entries.len() {
                self.cursor_idx = Some(self.spec.entries.len());
                return (self.spec.eof_status_at_end, None);
            }
            self.cursor_idx = Some(next);
            self.block_pos = 0;
            (ArchiveStatus::Ok, Some(self.spec.entries[next].0.clone()))
        }

        fn read_data_block(
            &mut self,
            _callbacks: &mut CallbackRegistry,
        ) -> (ArchiveStatus, Option<ArchiveDataBlock>) {
            let Some(idx) = self.cursor_idx else {
                return (ArchiveStatus::Fatal, None);
            };
            let Some((_, payload)) = self.spec.entries.get(idx) else {
                return (ArchiveStatus::Eof, None);
            };
            if let Some(limit) = self.spec.fail_read_block_after {
                if self.blocks_emitted >= limit {
                    self.error = "injected read failure".into();
                    return (ArchiveStatus::Fatal, None);
                }
            }
            if self.block_pos >= payload.len() {
                return (ArchiveStatus::Eof, None);
            }
            let end = (self.block_pos + self.chunk_size).min(payload.len());
            let blk = ArchiveDataBlock {
                data: payload[self.block_pos..end].to_vec(),
                offset: self.block_pos as i64,
            };
            self.block_pos = end;
            self.blocks_emitted += 1;
            (ArchiveStatus::Ok, Some(blk))
        }

        fn data_skip(&mut self, _callbacks: &mut CallbackRegistry) -> ArchiveStatus {
            if let Some(idx) = self.cursor_idx {
                if let Some((_, payload)) = self.spec.entries.get(idx) {
                    self.block_pos = payload.len();
                }
            }
            ArchiveStatus::Ok
        }

        fn seek_data(
            &mut self,
            _callbacks: &mut CallbackRegistry,
            offset: i64,
            whence: SeekWhence,
        ) -> i64 {
            if !self.spec.seekable_archive {
                self.error = "archive seek unsupported".into();
                return ArchiveStatus::Failed as i64;
            }
            let target = match whence {
                SeekWhence::Set => offset,
                SeekWhence::Current => self.block_pos as i64 + offset,
                SeekWhence::End => {
                    let len = self
                        .cursor_idx
                        .and_then(|i| self.spec.entries.get(i))
                        .map(|(_, p)| p.len() as i64)
                        .unwrap_or(0);
                    len + offset
                }
            };
            if target < 0 {
                return ArchiveStatus::Failed as i64;
            }
            self.block_pos = target as usize;
            target
        }

        fn error_string(&self) -> &str {
            &self.error
        }

        fn set_error(&mut self, _status: ArchiveStatus, message: String) {
            self.error = message;
        }

        fn close(&mut self, callbacks: &mut CallbackRegistry) {
            let _ = callbacks.exit_cb(0);
        }
    }

    struct CountingFactory(TestBackendFactory);

    impl ArchiveBackendFactory for CountingFactory {
        fn create(&self) -> VlcResult<Box<dyn ArchiveBackend>> {
            self.0.open_count.fetch_add(1, Ordering::SeqCst);
            self.0.create()
        }
    }

    fn make_tar_header_bytes() -> Vec<u8> {
        let mut buf = vec![0u8; 512];
        buf[257..262].copy_from_slice(b"ustar");
        buf
    }

    #[test]
    fn probe_recognizes_all_magic_signatures_and_rejects_short_inputs() {
        assert_eq!(MAX_PROBE_PEEK_LEN, 262);

        let tar = make_tar_header_bytes();
        assert_eq!(probe_bytes(&tar), Some(ArchiveFormatKind::Tar));
        assert_eq!(
            probe_bytes(b"Rar!\x1A\x07\x01\x00extra"),
            Some(ArchiveFormatKind::Rar5)
        );
        assert_eq!(
            probe_bytes(b"Rar!\x1A\x07\x00extra"),
            Some(ArchiveFormatKind::Rar4)
        );
        assert_eq!(
            probe_bytes(b"7z\xBC\xAF\x27\x1C"),
            Some(ArchiveFormatKind::SevenZip)
        );
        assert_eq!(probe_bytes(b"PK\x03\x04"), Some(ArchiveFormatKind::Zip));
        assert_eq!(probe_bytes(b"PK\x05\x06"), Some(ArchiveFormatKind::Zip));
        assert_eq!(probe_bytes(b"PK\x07\x08"), Some(ArchiveFormatKind::Zip));
        assert_eq!(probe_bytes(b"\x00\x00-lh5-"), Some(ArchiveFormatKind::Lha));
        assert_eq!(probe_bytes(b"\x1f\x8b\x08\x00"), Some(ArchiveFormatKind::Gzip));
        assert_eq!(probe_bytes(b"070701"), Some(ArchiveFormatKind::Cpio));
        assert_eq!(probe_bytes(b"MSCH"), Some(ArchiveFormatKind::Cab));
        assert_eq!(probe_bytes(b"PK\x03"), None);
        assert_eq!(probe_bytes(b"not-an-archive"), None);
    }

    #[test]
    fn callback_registry_seek_skip_exit_and_jump_behave_faithfully() {
        let mut reg = CallbackRegistry::new();
        reg.b_seekable_source = true;
        reg.push_resource(
            Some(Box::new(MemorySourceStream::new(b"0123456789".to_vec()))),
            None,
            true,
        );
        reg.push_resource(None, Some("part02.rar".into()), false);

        assert_eq!(reg.seek_cb(0, 4, SeekWhence::Set), Ok(4));
        assert_eq!(reg.seek_cb(0, 2, SeekWhence::Current), Ok(6));
        assert_eq!(reg.seek_cb(0, -3, SeekWhence::End), Ok(7));
        assert_eq!(reg.seek_cb(0, -11, SeekWhence::End), Err(ArchiveStatus::Fatal));
        assert_eq!(reg.skip_cb(0, 2), Ok(2));
        assert_eq!(reg.nodes[0].source.as_ref().unwrap().tell(), 9);
    }

    #[test]
    fn callback_registry_jump_and_exit_preserve_mother_and_close_volume() {
        let mut reg = CallbackRegistry::new();
        reg.b_seekable_source = true;
        reg.push_resource(
            Some(Box::new(MemorySourceStream::new(b"abcdefghij".to_vec()))),
            None,
            true,
        );
        reg.push_resource(None, Some("vol2.rar".into()), false);

        assert_eq!(reg.skip_cb(0, 3), Ok(3));
        assert_eq!(reg.read_cb(0).unwrap(), b"defghij");

        let opener = |url: &str| -> VlcResult<Box<dyn ArchiveSourceStream>> {
            assert_eq!(url, "vol2.rar");
            Ok(Box::new(MemorySourceStream::new(b"VOLUME2".to_vec())))
        };
        assert_eq!(reg.jump_cb(0, 1, &opener), ArchiveStatus::Ok);
        // Mother stream must remain present and rewound to 0.
        assert!(reg.nodes[0].source.is_some());
        assert_eq!(reg.nodes[0].source.as_ref().unwrap().tell(), 0);
        assert_eq!(reg.read_cb(1).unwrap(), b"VOLUME2");

        // Exiting the auxiliary volume closes (drops) it.
        assert_eq!(reg.exit_cb(1), ArchiveStatus::Ok);
        assert!(reg.nodes[1].source.is_none());
    }

    #[test]
    fn directory_read_dir_skips_folders_and_collects_stats() {
        let open_count = Arc::new(AtomicUsize::new(0));
        let spec = TestArchiveSpec {
            entries: vec![
                (
                    ArchiveEntry::new("folder/", ArchiveFileType::Directory),
                    Vec::new(),
                ),
                (
                    ArchiveEntry::new("folder/video clip.mkv", ArchiveFileType::Regular)
                        .with_size(1234)
                        .with_mtime(1_700_000_000),
                    b"payload".to_vec(),
                ),
            ],
            seekable_archive: false,
            fail_read_block_after: None,
            eof_status_at_end: ArchiveStatus::Eof,
        };
        let factory = Box::new(CountingFactory(TestBackendFactory {
            spec,
            chunk_size: 4,
            open_count,
        }));
        let src = Box::new(MemorySourceStream::new(make_tar_header_bytes()));

        let mut dir = ArchiveDirectory::open(
            src,
            vec!["part2.tar".into()],
            Some("file:///tmp/test.tar".into()),
            factory,
        )
        .expect("directory should open");

        let items = dir.read_dir().expect("read_dir should succeed");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "folder/video clip.mkv");
        assert_eq!(
            items[0].mrl,
            "file:///tmp/test.tar#!folder/video%20clip.mkv?volumes=part2.tar"
        );
        assert_eq!(items[0].size, Some(1234));
        assert_eq!(items[0].mtime, Some(1_700_000_000));
        dir.close();
    }

    #[test]
    fn extractor_buffered_read_control_and_backward_dumb_seek_with_rollback() {
        let open_count = Arc::new(AtomicUsize::new(0));
        let payload = b"0123456789ABCDEF".to_vec();
        let spec = TestArchiveSpec {
            entries: vec![(
                ArchiveEntry::new("track.bin", ArchiveFileType::Regular)
                    .with_size(payload.len() as u64)
                    .with_mtime(42),
                payload,
            )],
            seekable_archive: false,
            fail_read_block_after: None,
            eof_status_at_end: ArchiveStatus::Eof,
        };
        let factory = Box::new(CountingFactory(TestBackendFactory {
            spec,
            chunk_size: 6,
            open_count: Arc::clone(&open_count),
        }));
        let src = Box::new(MemorySourceStream::new(make_tar_header_bytes()));

        let mut ext = ArchiveExtractor::open(src, "track.bin", Vec::new(), None, factory)
            .expect("extractor should open");

        assert_eq!(
            ext.control(StreamQuery::CanFastSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            ext.control(StreamQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            ext.control(StreamQuery::GetSize).unwrap(),
            StreamControlValue::U64(16)
        );
        assert_eq!(
            ext.control(StreamQuery::GetMtime).unwrap(),
            StreamControlValue::U64(42)
        );

        // Partial block read across last_arcbuf (chunk_size=6, read 4 then 5 -> 4 + 2 + 3).
        let mut buf4 = [0u8; 4];
        assert_eq!(ext.read(Some(&mut buf4), 0), 4);
        assert_eq!(&buf4, b"0123");

        let mut buf5 = [0u8; 5];
        assert_eq!(ext.read(Some(&mut buf5), 0), 2);
        assert_eq!(&buf5[..2], b"45");
        assert_eq!(ext.read(Some(&mut buf5), 0), 5);
        assert_eq!(&buf5, b"6789A");
        assert_eq!(ext.sys.offset, 11);

        // Backward seek forces reset() and dumb skip from offset 0.
        // With chunk_size=6, skipping 3 leaves 3 bytes ("345") in last_arcbuf,
        // so the first read yields those 3 bytes and the next read fetches "6".
        ext.seek(3).expect("backward dumb seek should succeed");
        assert_eq!(open_count.load(Ordering::SeqCst), 2);
        let mut tail = [0u8; 4];
        assert_eq!(ext.read(Some(&mut tail), 0), 3);
        assert_eq!(&tail[..3], b"345");
        assert_eq!(ext.read(Some(&mut tail[3..]), 0), 1);
        assert_eq!(&tail, b"3456");

        // Seeking at or past entry size sets EOF cleanly.
        ext.seek(16).expect("seek to EOF should succeed");
        assert!(ext.sys.b_eof);
        assert_eq!(ext.read(Some(&mut tail), 0), 0);
        ext.close();
    }

    #[test]
    fn extractor_dumb_seek_failure_rolls_back_to_preskip_offset() {
        let open_count = Arc::new(AtomicUsize::new(0));
        let payload = b"0123456789ABCDEF".to_vec();
        let spec = TestArchiveSpec {
            entries: vec![(
                ArchiveEntry::new("track.bin", ArchiveFileType::Regular)
                    .with_size(payload.len() as u64),
                payload,
            )],
            seekable_archive: false,
            fail_read_block_after: Some(2),
            eof_status_at_end: ArchiveStatus::Eof,
        };
        let factory = Box::new(CountingFactory(TestBackendFactory {
            spec,
            chunk_size: 6,
            open_count: Arc::clone(&open_count),
        }));
        let src = Box::new(MemorySourceStream::new(make_tar_header_bytes()));

        let mut ext = ArchiveExtractor::open(src, "track.bin", Vec::new(), None, factory)
            .expect("extractor should open");

        let mut buf4 = [0u8; 4];
        assert_eq!(ext.read(Some(&mut buf4), 0), 4);
        assert_eq!(&buf4, b"0123");
        assert_eq!(ext.sys.offset, 4);

        // Seeking to 14 hits injected fatal failure on the 3rd block (bytes 12..16),
        // triggering a rollback reset back to preskip_offset=4.
        assert!(ext.seek(14).is_err());
        assert_eq!(open_count.load(Ordering::SeqCst), 2);
        assert_eq!(ext.sys.offset, 4);
        assert!(!ext.sys.b_dead);
        assert!(!ext.sys.b_eof);

        let mut rem = [0u8; 2];
        assert_eq!(ext.read(Some(&mut rem), 0), 2);
        assert_eq!(&rem, b"45");
        ext.close();
    }

    #[test]
    fn extractor_intrinsic_seek_uses_backend_without_reset() {
        let open_count = Arc::new(AtomicUsize::new(0));
        let payload = b"0123456789ABCDEF".to_vec();
        let spec = TestArchiveSpec {
            entries: vec![(
                ArchiveEntry::new("track.bin", ArchiveFileType::Regular)
                    .with_size(payload.len() as u64),
                payload,
            )],
            seekable_archive: true,
            fail_read_block_after: None,
            eof_status_at_end: ArchiveStatus::Eof,
        };
        let factory = Box::new(CountingFactory(TestBackendFactory {
            spec,
            chunk_size: 6,
            open_count: Arc::clone(&open_count),
        }));
        let src = Box::new(MemorySourceStream::new(make_tar_header_bytes()));

        let mut ext = ArchiveExtractor::open(src, "track.bin", Vec::new(), None, factory)
            .expect("extractor should open");
        assert!(ext.sys.b_seekable_archive);
        assert_eq!(open_count.load(Ordering::SeqCst), 1);

        let mut buf4 = [0u8; 4];
        assert_eq!(ext.read(Some(&mut buf4), 0), 4);
        assert_eq!(&buf4, b"0123");

        ext.seek(10).expect("forward intrinsic seek should succeed");
        assert_eq!(open_count.load(Ordering::SeqCst), 1);
        assert_eq!(ext.sys.offset, 10);
        let mut buf6 = [0u8; 6];
        assert_eq!(ext.read(Some(&mut buf6), 0), 6);
        assert_eq!(&buf6, b"ABCDEF");
        assert_eq!(ext.read(Some(&mut buf4), 0), 0);
        assert!(ext.sys.b_eof);

        ext.seek(2).expect("backward intrinsic seek should succeed");
        assert_eq!(open_count.load(Ordering::SeqCst), 1);
        assert!(!ext.sys.b_eof);
        assert_eq!(ext.read(Some(&mut buf6), 0), 6);
        assert_eq!(&buf6, b"234567");
        ext.close();
    }
}
