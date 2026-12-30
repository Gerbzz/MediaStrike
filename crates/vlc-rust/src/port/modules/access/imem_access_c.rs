//! Pure-Rust port of `videolan/vlc` `modules/access/imem-access.c`
//! (In-memory bit stream input for VLC).
//!
//! Upstream provenance:
//! - Source: `modules/access/imem-access.c`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;
use std::io::{self, SeekFrom};

use crate::prelude::*;

/// Compile-time invariant matching `static_assert(sizeof(ptrdiff_t) == sizeof(ssize_t))`
/// and `static_assert(PTRDIFF_MAX == SSIZE_MAX)` in `modules/access/imem-access.c`.
const _: () = assert!(std::mem::size_of::<isize>() == std::mem::size_of::<usize>());

/// Sentinel byte length meaning unknown stream size (`UINT64_MAX` in `modules/access/imem-access.c`).
pub const IMEM_UNKNOWN_SIZE: u64 = u64::MAX;

/// Default PTS delay returned by `STREAM_GET_PTS_DELAY` (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Inherited VLC variable name for the opaque callback data (`"imem-data"`).
pub const IMEM_VAR_DATA: &str = "imem-data";

/// Inherited VLC variable name for the callback table (`"imem-cbs"`).
pub const IMEM_VAR_CBS: &str = "imem-cbs";

/// Upstream module metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "Memory stream";
pub const MODULE_DESCRIPTION: &str = "In-memory stream input";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "imem";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;

/// Callback prototype to open a custom bitstream input media (`open` in `struct libvlc_media_open_cbs`).
///
/// Receives `cbs_opaque`, an output slot `datap` (initially `None`), and `sizep`
/// (initially [`IMEM_UNKNOWN_SIZE`]). Returns `0` on success or non-zero on error.
pub type ImemOpenCb<O, S> = fn(cbs_opaque: &mut O, datap: &mut Option<S>, sizep: &mut u64) -> i32;

/// Callback prototype to read data from a custom bitstream input media (`read` in `struct libvlc_media_open_cbs`).
///
/// Returns strictly positive byte count read (at most `buf.len()`), `0` on end-of-stream,
/// or a negative value (e.g. `-1`) on non-recoverable error.
pub type ImemReadCb<S> = fn(data: &mut Option<S>, buf: &mut [u8]) -> isize;

/// Callback prototype to seek a custom bitstream input media (`seek` in `struct libvlc_media_open_cbs`).
///
/// Returns `0` on success or non-zero (e.g. `-1`) on error.
pub type ImemSeekCb<S> = fn(data: &mut Option<S>, offset: u64) -> i32;

/// Callback prototype to close a custom bitstream input media (`close` in `struct libvlc_media_open_cbs`).
pub type ImemCloseCb<S> = fn(data: &mut Option<S>);

/// Pure-Rust mirror of `struct libvlc_media_open_cbs` from `include/vlc/libvlc_media.h`.
pub struct LibvlcMediaOpenCbs<O, S = O> {
    /// Version of `struct libvlc_media_open_cbs`.
    pub version: u32,
    /// Optional open callback. If `None`, `cbs_opaque` is passed directly to `read`/`seek`/`close`
    /// and stream size remains [`IMEM_UNKNOWN_SIZE`].
    pub open: Option<ImemOpenCb<O, S>>,
    /// Mandatory read callback (`Open` returns `VlcError::Generic` if `None`).
    pub read: Option<ImemReadCb<S>>,
    /// Optional seek callback (`None` disables seeking, pause, and pace control).
    pub seek: Option<ImemSeekCb<S>>,
    /// Optional close callback invoked on `Close`.
    pub close: Option<ImemCloseCb<S>>,
}

impl<O, S> Clone for LibvlcMediaOpenCbs<O, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<O, S> Copy for LibvlcMediaOpenCbs<O, S> {}

impl<O, S> fmt::Debug for LibvlcMediaOpenCbs<O, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcMediaOpenCbs")
            .field("version", &self.version)
            .field("has_open", &self.open.is_some())
            .field("has_read", &self.read.is_some())
            .field("has_seek", &self.seek.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

impl<O, S> Default for LibvlcMediaOpenCbs<O, S> {
    fn default() -> Self {
        Self {
            version: 0,
            open: None,
            read: None,
            seek: None,
            close: None,
        }
    }
}

/// Stream control queries handled by `Control` in `modules/access/imem-access.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Typed reply returned by [`ImemAccess::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    Tick(VlcTick),
    Ack,
}

/// In-memory callback access stream state (`access_sys_t` in `modules/access/imem-access.c`).
pub struct ImemAccess<O, S = O> {
    opaque: Option<S>,
    cbs: LibvlcMediaOpenCbs<O, S>,
    size: u64,
    position: u64,
    had_read_error: bool,
    closed: bool,
}

impl<O, S> fmt::Debug for ImemAccess<O, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImemAccess")
            .field("has_opaque", &self.opaque.is_some())
            .field("cbs", &self.cbs)
            .field("size", &self.size)
            .field("position", &self.position)
            .field("had_read_error", &self.had_read_error)
            .field("closed", &self.closed)
            .finish()
    }
}

impl<O, S> ImemAccess<O, S>
where
    O: Into<S>,
{
    /// Opens an in-memory access stream (`Open` in `modules/access/imem-access.c`).
    ///
    /// When `cbs.open` is `None`, `cbs_opaque` is converted directly into the stream state
    /// (`sys->opaque = opaque`) and stream size is [`IMEM_UNKNOWN_SIZE`].
    pub fn open(mut cbs_opaque: O, cbs: LibvlcMediaOpenCbs<O, S>) -> VlcResult<Self> {
        if cbs.read.is_none() {
            return Err(VlcError::Generic("imem-cbs missing read callback".into()));
        }

        let mut opaque: Option<S> = None;
        let mut size: u64 = IMEM_UNKNOWN_SIZE;

        match cbs.open {
            None => {
                opaque = Some(cbs_opaque.into());
            }
            Some(open_cb) => {
                if open_cb(&mut cbs_opaque, &mut opaque, &mut size) != 0 {
                    return Err(VlcError::Generic("open error".into()));
                }
            }
        }

        Ok(Self {
            opaque,
            cbs,
            size,
            position: 0,
            had_read_error: false,
            closed: false,
        })
    }
}

impl<O, S> ImemAccess<O, S> {
    /// Opens an in-memory access stream when `O` and `S` are distinct types and `cbs.open` is provided.
    pub fn open_with_callback(mut cbs_opaque: O, cbs: LibvlcMediaOpenCbs<O, S>) -> VlcResult<Self> {
        if cbs.read.is_none() {
            return Err(VlcError::Generic("imem-cbs missing read callback".into()));
        }

        let open_cb = cbs.open.ok_or_else(|| {
            VlcError::Generic("imem-cbs missing open callback for distinct state type".into())
        })?;

        let mut opaque: Option<S> = None;
        let mut size: u64 = IMEM_UNKNOWN_SIZE;

        if open_cb(&mut cbs_opaque, &mut opaque, &mut size) != 0 {
            return Err(VlcError::Generic("open error".into()));
        }

        Ok(Self {
            opaque,
            cbs,
            size,
            position: 0,
            had_read_error: false,
            closed: false,
        })
    }

    /// Reads bytes into `buf` (`Read` in `modules/access/imem-access.c`).
    ///
    /// Mirrors upstream behavior: if the underlying `read` callback returns a negative value,
    /// records a read error (`had_read_error() == true`) and returns `0` (end of stream,
    /// including fatal error).
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        if self.closed {
            return 0;
        }
        let Some(read_cb) = self.cbs.read else {
            self.had_read_error = true;
            return 0;
        };

        let val = read_cb(&mut self.opaque, buf);
        if val < 0 {
            self.had_read_error = true;
            return 0;
        }

        let n = (val as usize).min(buf.len());
        self.position = self.position.saturating_add(n as u64);
        n
    }

    /// Seeks to an absolute byte `offset` (`Seek` in `modules/access/imem-access.c`).
    ///
    /// Returns `Err(VlcError::Unsupported(_))` if no `seek` callback was configured,
    /// or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if the `seek` callback returns non-zero.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("stream is closed".into()));
        }
        let seek_cb = self
            .cbs
            .seek
            .ok_or_else(|| VlcError::Unsupported("seek callback not provided".into()))?;

        if seek_cb(&mut self.opaque, offset) != 0 {
            return Err(VlcError::Generic("seek error".into()));
        }

        self.position = offset;
        Ok(())
    }

    /// Dispatches a stream control query (`Control` in `modules/access/imem-access.c`).
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        let seekable = self.cbs.seek.is_some();
        match query {
            StreamQuery::CanSeek => Ok(StreamControlValue::Bool(seekable)),
            StreamQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
            StreamQuery::CanPause | StreamQuery::CanControlPace => {
                Ok(StreamControlValue::Bool(seekable))
            }
            StreamQuery::GetSize => {
                if self.size == IMEM_UNKNOWN_SIZE {
                    Err(VlcError::Generic("stream size unknown".into()))
                } else {
                    Ok(StreamControlValue::Size(self.size))
                }
            }
            StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY)),
            StreamQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
            StreamQuery::Unsupported(_) => {
                Err(VlcError::Generic("unsupported stream control query".into()))
            }
        }
    }

    /// Returns whether seeking, pausing, and pace control are supported (`sys->cbs->seek != NULL`).
    pub fn can_seek(&self) -> bool {
        self.cbs.seek.is_some()
    }

    /// Returns the known stream size in bytes, or `None` when [`IMEM_UNKNOWN_SIZE`].
    pub fn size(&self) -> Option<u64> {
        if self.size == IMEM_UNKNOWN_SIZE {
            None
        } else {
            Some(self.size)
        }
    }

    /// Returns the current tracked byte offset.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Returns `true` if a `read` callback returned a negative error value.
    pub fn had_read_error(&self) -> bool {
        self.had_read_error
    }

    /// Returns a shared reference to the inner state, if present.
    pub fn opaque(&self) -> Option<&S> {
        self.opaque.as_ref()
    }

    /// Returns a mutable reference to the inner state, if present.
    pub fn opaque_mut(&mut self) -> Option<&mut S> {
        self.opaque.as_mut()
    }

    /// Explicitly closes the access stream (`Close` in `modules/access/imem-access.c`).
    pub fn close(mut self) {
        self.close_internal();
    }

    fn close_internal(&mut self) {
        if !self.closed {
            self.closed = true;
            if let Some(close_cb) = self.cbs.close {
                close_cb(&mut self.opaque);
            }
        }
    }
}

impl<O, S> Drop for ImemAccess<O, S> {
    fn drop(&mut self) {
        self.close_internal();
    }
}

impl<O, S> io::Read for ImemAccess<O, S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = ImemAccess::read(self, buf);
        if n == 0 && self.had_read_error {
            Err(io::Error::other("imem read error"))
        } else {
            Ok(n)
        }
    }
}

impl<O, S> io::Seek for ImemAccess<O, S> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(offset) => offset,
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "seek before start of stream")
            })?,
            SeekFrom::End(delta) => {
                let size = self.size().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::Unsupported,
                        "cannot seek from end when stream size is unknown",
                    )
                })?;
                size.checked_add_signed(delta).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "seek before start of stream")
                })?
            }
        };

        ImemAccess::seek(self, target).map_err(|err| match err {
            VlcError::Unsupported(msg) => io::Error::new(io::ErrorKind::Unsupported, msg),
            other => io::Error::other(other.to_string()),
        })?;
        Ok(self.position)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct MemSource {
        data: Vec<u8>,
        pos: usize,
        fail_next_read: bool,
        fail_seek: bool,
    }

    impl MemSource {
        fn new(data: &[u8]) -> Self {
            Self {
                data: data.to_vec(),
                pos: 0,
                fail_next_read: false,
                fail_seek: false,
            }
        }
    }

    fn cb_open(opaque: &mut Vec<u8>, datap: &mut Option<MemSource>, sizep: &mut u64) -> i32 {
        *sizep = opaque.len() as u64;
        *datap = Some(MemSource::new(opaque));
        0
    }

    fn cb_open_fail(_opaque: &mut Vec<u8>, _datap: &mut Option<MemSource>, _sizep: &mut u64) -> i32 {
        -1
    }

    fn cb_read(data: &mut Option<MemSource>, buf: &mut [u8]) -> isize {
        let Some(src) = data.as_mut() else {
            return -1;
        };
        if src.fail_next_read {
            src.fail_next_read = false;
            return -1;
        }
        let avail = src.data.len().saturating_sub(src.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&src.data[src.pos..src.pos + n]);
        src.pos += n;
        n as isize
    }

    fn cb_seek(data: &mut Option<MemSource>, offset: u64) -> i32 {
        let Some(src) = data.as_mut() else {
            return -1;
        };
        if src.fail_seek {
            return -1;
        }
        let Ok(off) = usize::try_from(offset) else {
            return -1;
        };
        if off > src.data.len() {
            return -1;
        }
        src.pos = off;
        0
    }

    #[test]
    fn open_validates_callbacks_and_handles_failures() {
        let missing_read: LibvlcMediaOpenCbs<MemSource> = LibvlcMediaOpenCbs::default();
        assert!(matches!(
            ImemAccess::open(MemSource::new(b"abc"), missing_read),
            Err(VlcError::Generic(_))
        ));

        let failing_open = LibvlcMediaOpenCbs {
            version: 0,
            open: Some(cb_open_fail),
            read: Some(cb_read),
            seek: None,
            close: None,
        };
        assert!(matches!(
            ImemAccess::open_with_callback(b"abc".to_vec(), failing_open),
            Err(VlcError::Generic(_))
        ));

        let no_open = LibvlcMediaOpenCbs {
            version: 0,
            open: None,
            read: Some(cb_read),
            seek: None,
            close: None,
        };
        let stream = ImemAccess::open(MemSource::new(b"hello"), no_open).expect("open succeeds");
        assert_eq!(stream.size(), None);
        assert!(!stream.can_seek());
        assert_eq!(
            stream.control(StreamQuery::GetSize),
            Err(VlcError::Generic("stream size unknown".into()))
        );
    }

    #[test]
    fn read_advances_position_and_maps_negative_to_eof() {
        let cbs = LibvlcMediaOpenCbs {
            version: 0,
            open: Some(cb_open),
            read: Some(cb_read),
            seek: Some(cb_seek),
            close: None,
        };
        let mut stream =
            ImemAccess::open_with_callback(b"abcdef".to_vec(), cbs).expect("open succeeds");

        let mut buf = [0u8; 4];
        assert_eq!(stream.read(&mut buf), 4);
        assert_eq!(&buf, b"abcd");
        assert_eq!(stream.position(), 4);
        assert!(!stream.had_read_error());

        stream.opaque_mut().expect("state").fail_next_read = true;
        assert_eq!(stream.read(&mut buf), 0);
        assert!(stream.had_read_error());
    }

    #[test]
    fn control_queries_and_seek_match_upstream() {
        let cbs = LibvlcMediaOpenCbs {
            version: 0,
            open: Some(cb_open),
            read: Some(cb_read),
            seek: Some(cb_seek),
            close: None,
        };
        let mut stream =
            ImemAccess::open_with_callback(b"0123456789".to_vec(), cbs).expect("open succeeds");

        assert_eq!(
            stream.control(StreamQuery::CanSeek),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            stream.control(StreamQuery::CanFastSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            stream.control(StreamQuery::CanPause),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            stream.control(StreamQuery::CanControlPace),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            stream.control(StreamQuery::GetSize),
            Ok(StreamControlValue::Size(10))
        );
        assert_eq!(
            stream.control(StreamQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY))
        );
        assert_eq!(
            stream.control(StreamQuery::SetPauseState(true)),
            Ok(StreamControlValue::Ack)
        );
        assert!(matches!(
            stream.control(StreamQuery::Unsupported(999)),
            Err(VlcError::Generic(_))
        ));

        stream.seek(6).expect("seek to 6");
        let mut tail = [0u8; 4];
        assert_eq!(stream.read(&mut tail), 4);
        assert_eq!(&tail, b"6789");

        stream.opaque_mut().expect("state").fail_seek = true;
        assert!(matches!(stream.seek(0), Err(VlcError::Generic(_))));
    }

    #[test]
    fn close_callback_runs_exactly_once() {
        static CLOSE_CALLS: AtomicUsize = AtomicUsize::new(0);

        fn cb_close_counter(data: &mut Option<MemSource>) {
            CLOSE_CALLS.fetch_add(1, Ordering::SeqCst);
            *data = None;
        }

        let cbs = LibvlcMediaOpenCbs {
            version: 0,
            open: Some(cb_open),
            read: Some(cb_read),
            seek: None,
            close: Some(cb_close_counter),
        };
        let stream = ImemAccess::open_with_callback(b"xyz".to_vec(), cbs).expect("open succeeds");
        stream.close();
        assert_eq!(CLOSE_CALLS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn std_io_read_and_seek_work() {
        let cbs = LibvlcMediaOpenCbs {
            version: 0,
            open: Some(cb_open),
            read: Some(cb_read),
            seek: Some(cb_seek),
            close: None,
        };
        let mut stream =
            ImemAccess::open_with_callback(b"hello world".to_vec(), cbs).expect("open succeeds");

        assert_eq!(Seek::seek(&mut stream, SeekFrom::End(-5)).unwrap(), 6);
        let mut out = String::new();
        Read::read_to_string(&mut stream, &mut out).unwrap();
        assert_eq!(out, "world");

        assert_eq!(Seek::seek(&mut stream, SeekFrom::Start(0)).unwrap(), 0);
        assert_eq!(Seek::seek(&mut stream, SeekFrom::Current(5)).unwrap(), 5);
        let mut ch = [0u8; 1];
        Read::read_exact(&mut stream, &mut ch).unwrap();
        assert_eq!(&ch, b" ");
    }
}
