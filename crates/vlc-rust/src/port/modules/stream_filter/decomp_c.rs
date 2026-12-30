//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/decomp.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_filter/decomp.c`
//! - Copyright © 2008-2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements compressed stream detection (Zstandard, XZ/LZMA, Bzip2, and gzip)
//! and pipe-based decompression through an external filter executable (`zstdcat`,
//! `xzcat`, `bzcat`, `zcat`), along with feeder-thread pause/resume synchronization
//! and stream control queries.

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Module capability string (`"stream_filter"`).
pub const CAPABILITY: &str = "stream_filter";

/// Module priority (`320`).
pub const PRIORITY: i32 = 320;

/// Subcategory matching `SUBCAT_INPUT_STREAM_FILTER`.
pub const SUBCATEGORY: &str = "input_stream_filter";

/// Feeder copy buffer size in bytes (`bufsize = 65536`).
pub const BUF_SIZE: usize = 65_536;

/// Minimum block size constant from `decomp.c` (`1 << 10`).
pub const MIN_BLOCK: usize = 1 << 10;

/// Maximum block size constant from `decomp.c` (`1 << 20`).
pub const MAX_BLOCK: usize = 1 << 20;

/// Sentinel value indicating unavailable modification time (`(uint64_t)-1`).
pub const MTIME_UNAVAILABLE: u64 = u64::MAX;

/// Gzip magic header bytes (`\x1f\x8b\x08`).
pub const GZIP_MAGIC: [u8; 3] = [0x1f, 0x8b, 0x08];

/// Bzip2 stream magic prefix (`"BZh"`).
pub const BZIP2_PREFIX: [u8; 3] = *b"BZh";

/// Bzip2 first-block magic bytes (`\x31\x41\x59\x26\x53\x59`).
pub const BZIP2_BLOCK_MAGIC: [u8; 6] = [0x31, 0x41, 0x59, 0x26, 0x53, 0x59];

/// XZ stream header magic bytes (`\xfd\x37\x7a\x58\x5a\x00`).
pub const XZ_MAGIC: [u8; 6] = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00];

/// Zstandard frame magic bytes (`\x28\xb5\x2f\xfd`).
pub const ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

/// Zstandard frame header descriptor reserved bit mask (`0x08`).
pub const ZSTD_RESERVED_BIT_MASK: u8 = 0x08;

/// Supported compressed stream formats in `decomp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecompFormat {
    Zstd,
    Xz,
    Bzip2,
    Gzip,
}

impl DecompFormat {
    /// Human-readable module description from `decomp.c`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Zstd => "Zstandard decompression",
            Self::Xz => "LZMA decompression",
            Self::Bzip2 => "Burrows-Wheeler decompression",
            Self::Gzip => "gzip decompression",
        }
    }

    /// External decompression executable name passed to `Open()`.
    pub const fn command(self) -> &'static str {
        match self {
            Self::Zstd => "zstdcat",
            Self::Xz => "xzcat",
            Self::Bzip2 => "bzcat",
            Self::Gzip => "zcat",
        }
    }

    /// Minimum peek byte count required by the corresponding `Open*` function.
    pub const fn min_peek_len(self) -> usize {
        match self {
            Self::Zstd => 6,
            Self::Xz => 8,
            Self::Bzip2 => 10,
            Self::Gzip => 3,
        }
    }
}

/// Static descriptor for a registered `decomp.c` module/submodule entry.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DecompSubmodule {
    pub format: DecompFormat,
    pub capability: &'static str,
    pub priority: i32,
    pub description: &'static str,
    pub command: &'static str,
}

/// Ordered module and submodule declarations from `vlc_module_begin ()` .. `vlc_module_end ()`.
pub const MODULE_SUBMODULES: [DecompSubmodule; 4] = [
    DecompSubmodule {
        format: DecompFormat::Zstd,
        capability: CAPABILITY,
        priority: PRIORITY,
        description: DecompFormat::Zstd.description(),
        command: DecompFormat::Zstd.command(),
    },
    DecompSubmodule {
        format: DecompFormat::Xz,
        capability: CAPABILITY,
        priority: PRIORITY,
        description: DecompFormat::Xz.description(),
        command: DecompFormat::Xz.command(),
    },
    DecompSubmodule {
        format: DecompFormat::Bzip2,
        capability: CAPABILITY,
        priority: PRIORITY,
        description: DecompFormat::Bzip2.description(),
        command: DecompFormat::Bzip2.command(),
    },
    DecompSubmodule {
        format: DecompFormat::Gzip,
        capability: CAPABILITY,
        priority: PRIORITY,
        description: DecompFormat::Gzip.description(),
        command: DecompFormat::Gzip.command(),
    },
];

/// Upstream compressed stream interface corresponding to `stream->s` in VLC.
pub trait UpstreamStream: Send + 'static {
    /// Peeks up to `len` bytes from the current position without advancing the stream.
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Reads up to `buf.len()` bytes into `buf`, returning `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Reports whether the upstream stream supports pausing (`vlc_stream_CanPause`).
    fn can_pause(&self) -> bool {
        false
    }

    /// Reports whether the upstream stream supports pace control (`vlc_stream_CanPace`).
    fn can_pace(&self) -> bool {
        false
    }

    /// Returns upstream PTS delay (`vlc_stream_GetPtsDelay`).
    fn pts_delay(&self) -> VlcTick {
        0
    }

    /// Returns upstream modification time (`vlc_stream_GetMTime`).
    fn mtime(&self) -> VlcResult<u64> {
        Err(VlcError::Generic("mtime unavailable".to_string()))
    }

    /// Sets upstream pause state (`vlc_stream_SetPauseState`).
    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Ok(())
    }
}

/// Stream control queries handled by `Control()` in `decomp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetMTime,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Stream control query response values.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    U64(u64),
    Tick(VlcTick),
    Ack,
}

/// Validates a gzip header slice (`OpenGzip`).
pub fn probe_gzip(peek: &[u8]) -> VlcResult<()> {
    if peek.len() < DecompFormat::Gzip.min_peek_len() || peek[..3] != GZIP_MAGIC {
        return Err(VlcError::Generic("not a gzip stream".to_string()));
    }
    Ok(())
}

/// Validates a bzip2 header slice (`OpenBzip2`).
pub fn probe_bzip2(peek: &[u8]) -> VlcResult<()> {
    if peek.len() < DecompFormat::Bzip2.min_peek_len() {
        return Err(VlcError::Generic("not a bzip2 stream".to_string()));
    }
    if peek[..3] != BZIP2_PREFIX
        || !(b'1'..=b'9').contains(&peek[3])
        || peek[4..10] != BZIP2_BLOCK_MAGIC
    {
        return Err(VlcError::Generic("not a bzip2 stream".to_string()));
    }
    Ok(())
}

/// Validates an xz header slice (`OpenXZ`).
pub fn probe_xz(peek: &[u8]) -> VlcResult<()> {
    if peek.len() < DecompFormat::Xz.min_peek_len() || peek[..6] != XZ_MAGIC {
        return Err(VlcError::Generic("not an xz stream".to_string()));
    }
    Ok(())
}

/// Validates a zstd frame header slice (`OpenZstd`).
pub fn probe_zstd(peek: &[u8]) -> VlcResult<()> {
    if peek.len() < DecompFormat::Zstd.min_peek_len() {
        return Err(VlcError::Unsupported("not a zstd stream".to_string()));
    }
    if peek[..4] != ZSTD_MAGIC {
        return Err(VlcError::Unsupported("not a zstd stream".to_string()));
    }
    if (peek[4] & ZSTD_RESERVED_BIT_MASK) != 0 {
        return Err(VlcError::Unsupported(
            "invalid zstd frame header reserved bit".to_string(),
        ));
    }
    Ok(())
}

/// Detects the compressed stream format from leading peek bytes in module registration order.
pub fn detect_format(peek: &[u8]) -> Option<DecompFormat> {
    if probe_zstd(peek).is_ok() {
        Some(DecompFormat::Zstd)
    } else if probe_xz(peek).is_ok() {
        Some(DecompFormat::Xz)
    } else if probe_bzip2(peek).is_ok() {
        Some(DecompFormat::Bzip2)
    } else if probe_gzip(peek).is_ok() {
        Some(DecompFormat::Gzip)
    } else {
        None
    }
}

struct SharedInner<S> {
    paused: bool,
    cancelled: bool,
    upstream: S,
}

struct SharedState<S> {
    lock: Mutex<SharedInner<S>>,
    wait: Condvar,
    write_closed: AtomicBool,
}

/// Active decompression stream state mirroring `stream_sys_t` and `stream_t` callbacks.
pub struct DecompStream<S: UpstreamStream, R: Read = ChildStdout> {
    shared: Arc<SharedState<S>>,
    thread: Option<JoinHandle<()>>,
    child: Option<Child>,
    reader: Option<R>,
    can_pace: bool,
    can_pause: bool,
    pts_delay: VlcTick,
    mtime: Option<u64>,
    exit_status: Option<i32>,
}

impl<S: UpstreamStream, R: Read> DecompStream<S, R> {
    /// Opens a decompression pipeline around custom writer/reader endpoints.
    ///
    /// This executes the same feeder-thread state machine as `Open()`/`Thread()` in
    /// `decomp.c` without requiring an external OS process.
    pub fn open_with_io<W: Write + Send + 'static>(
        upstream: S,
        writer: W,
        reader: R,
    ) -> VlcResult<Self> {
        Self::open_with_io_internal(upstream, writer, reader, None, false)
    }

    fn open_with_io_internal<W: Write + Send + 'static>(
        upstream: S,
        writer: W,
        reader: R,
        mut child: Option<Child>,
        start_paused: bool,
    ) -> VlcResult<Self> {
        let can_pause = upstream.can_pause();
        let can_pace = upstream.can_pace();
        let pts_delay = upstream.pts_delay();
        let mtime = upstream.mtime().ok().filter(|&m| m != MTIME_UNAVAILABLE);

        let shared = Arc::new(SharedState {
            lock: Mutex::new(SharedInner {
                paused: start_paused,
                cancelled: false,
                upstream,
            }),
            wait: Condvar::new(),
            write_closed: AtomicBool::new(false),
        });

        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("vlc-decomp".to_string())
            .spawn(move || run_feeder_loop(thread_shared, writer, BUF_SIZE))
            .map_err(|err| {
                if let Some(ref mut proc_handle) = child {
                    let _ = proc_handle.wait();
                }
                VlcError::Generic(format!("cannot start vlc-decomp thread: {err}"))
            })?;

        Ok(Self {
            shared,
            thread: Some(handle),
            child,
            reader: Some(reader),
            can_pace,
            can_pause,
            pts_delay,
            mtime,
            exit_status: None,
        })
    }

    /// Reads decompressed bytes, returning `0` on EOF or error (matching `Read()` in `decomp.c`).
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        self.read_result(buf).unwrap_or(0)
    }

    /// Reads decompressed bytes and surfaces underlying I/O errors if any occur.
    pub fn read_result(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(reader) = self.reader.as_mut() else {
            return Ok(0);
        };
        loop {
            match reader.read(buf) {
                Ok(n) => return Ok(n),
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(VlcError::Io(err.to_string())),
            }
        }
    }

    /// Seeking is unsupported on filtered decompression streams (`stream->pf_seek = NULL`).
    pub fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "seeking is not supported on decompressed streams".to_string(),
        ))
    }

    /// Handles stream control queries matching `Control()` in `decomp.c`.
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek | StreamControlQuery::CanFastSeek => {
                Ok(StreamControlResponse::Bool(false))
            }
            StreamControlQuery::CanPause => Ok(StreamControlResponse::Bool(self.can_pause)),
            StreamControlQuery::CanControlPace => Ok(StreamControlResponse::Bool(self.can_pace)),
            StreamControlQuery::GetMTime => match self.mtime {
                Some(m) => Ok(StreamControlResponse::U64(m)),
                None => Err(VlcError::Generic("mtime unavailable".to_string())),
            },
            StreamControlQuery::GetSize => Ok(StreamControlResponse::U64(0)),
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::Tick(self.pts_delay)),
            StreamControlQuery::SetPauseState(paused) => {
                let mut guard = match self.shared.lock.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                let status = guard.upstream.set_pause_state(paused);
                guard.paused = paused;
                self.shared.wait.notify_all();
                status?;
                Ok(StreamControlResponse::Ack)
            }
        }
    }

    /// Returns whether the feeder thread has finished and closed its write pipe.
    pub fn is_write_closed(&self) -> bool {
        self.shared.write_closed.load(Ordering::Acquire)
    }

    /// Closes the stream, joins the feeder thread, and waits for any spawned child process.
    pub fn close(&mut self) -> Option<i32> {
        {
            let mut guard = match self.shared.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.cancelled = true;
            self.shared.wait.notify_all();
        }
        self.reader.take();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Some(mut child) = self.child.take() {
            self.exit_status = child.wait().ok().and_then(|s| s.code());
        }
        self.exit_status
    }
}

impl<S: UpstreamStream, R: Read> Drop for DecompStream<S, R> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

fn run_feeder_loop<S: UpstreamStream, W: Write>(
    shared: Arc<SharedState<S>>,
    mut writer: W,
    buf_size: usize,
) {
    let mut buf = vec![0u8; buf_size];

    loop {
        let read_len = {
            let mut guard = match shared.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            while guard.paused && !guard.cancelled {
                guard = match shared.wait.wait(guard) {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
            if guard.cancelled {
                break;
            }
            guard.upstream.read(&mut buf).unwrap_or(0)
        };

        if read_len == 0 {
            break;
        }

        let mut offset = 0;
        let mut write_error = false;
        while offset < read_len {
            match writer.write(&buf[offset..read_len]) {
                Ok(0) => {
                    write_error = true;
                    break;
                }
                Ok(written) => offset += written,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    write_error = true;
                    break;
                }
            }
        }

        if write_error {
            break;
        }
    }

    let _ = writer.flush();
    shared.write_closed.store(true, Ordering::Release);
    drop(writer);
}

/// Spawns an external decompression executable and wires stdin/stdout pipes (`Open()`).
pub fn open<S: UpstreamStream>(
    upstream: S,
    program: &str,
) -> VlcResult<DecompStream<S, ChildStdout>> {
    let mut child = Command::new(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|err| VlcError::Generic(format!("cannot execute {program}: {err}")))?;

    let Some(stdin) = child.stdin.take() else {
        let _ = child.wait();
        return Err(VlcError::Generic(format!(
            "missing stdin pipe for {program}"
        )));
    };
    let Some(stdout) = child.stdout.take() else {
        drop(stdin);
        let _ = child.wait();
        return Err(VlcError::Generic(format!(
            "missing stdout pipe for {program}"
        )));
    };

    DecompStream::open_with_io_internal(upstream, stdin, stdout, Some(child), false)
}

/// Detects gzip format and opens `"zcat"` (`OpenGzip()`).
pub fn open_gzip<S: UpstreamStream>(
    mut upstream: S,
) -> VlcResult<DecompStream<S, ChildStdout>> {
    let peek = upstream.peek(DecompFormat::Gzip.min_peek_len())?;
    probe_gzip(&peek)?;
    open(upstream, DecompFormat::Gzip.command())
}

/// Detects bzip2 format and opens `"bzcat"` (`OpenBzip2()`).
pub fn open_bzip2<S: UpstreamStream>(
    mut upstream: S,
) -> VlcResult<DecompStream<S, ChildStdout>> {
    let peek = upstream.peek(DecompFormat::Bzip2.min_peek_len())?;
    probe_bzip2(&peek)?;
    open(upstream, DecompFormat::Bzip2.command())
}

/// Detects xz format and opens `"xzcat"` (`OpenXZ()`).
pub fn open_xz<S: UpstreamStream>(
    mut upstream: S,
) -> VlcResult<DecompStream<S, ChildStdout>> {
    let peek = upstream.peek(DecompFormat::Xz.min_peek_len())?;
    probe_xz(&peek)?;
    open(upstream, DecompFormat::Xz.command())
}

/// Detects zstd format and opens `"zstdcat"` (`OpenZstd()`).
pub fn open_zstd<S: UpstreamStream>(
    mut upstream: S,
) -> VlcResult<DecompStream<S, ChildStdout>> {
    let peek = upstream.peek(DecompFormat::Zstd.min_peek_len())?;
    probe_zstd(&peek)?;
    open(upstream, DecompFormat::Zstd.command())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::mpsc;

    struct MemoryUpstream {
        data: Vec<u8>,
        pos: usize,
        can_pause: bool,
        can_pace: bool,
        pts_delay: VlcTick,
        mtime: Option<u64>,
        pause_events: Arc<Mutex<Vec<bool>>>,
    }

    impl MemoryUpstream {
        fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                pos: 0,
                can_pause: true,
                can_pace: false,
                pts_delay: vlc_tick_from_ms(300),
                mtime: Some(1_700_000_000),
                pause_events: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    impl UpstreamStream for MemoryUpstream {
        fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
            let end = self.pos.saturating_add(len).min(self.data.len());
            Ok(self.data[self.pos..end].to_vec())
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let avail = self.data.len().saturating_sub(self.pos);
            let n = avail.min(buf.len());
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn can_pause(&self) -> bool {
            self.can_pause
        }

        fn can_pace(&self) -> bool {
            self.can_pace
        }

        fn pts_delay(&self) -> VlcTick {
            self.pts_delay
        }

        fn mtime(&self) -> VlcResult<u64> {
            self.mtime
                .ok_or_else(|| VlcError::Generic("no mtime".to_string()))
        }

        fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
            self.pause_events.lock().unwrap().push(paused);
            Ok(())
        }
    }

    struct ChannelWriter {
        tx: mpsc::Sender<Vec<u8>>,
    }

    impl Write for ChannelWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            self.tx
                .send(buf.to_vec())
                .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "receiver closed"))?;
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct ChannelReader {
        rx: mpsc::Receiver<Vec<u8>>,
        pending: VecDeque<u8>,
    }

    impl Read for ChannelReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pending.is_empty() {
                match self.rx.recv() {
                    Ok(chunk) => self.pending.extend(chunk),
                    Err(_) => return Ok(0),
                }
            }
            let mut count = 0;
            while count < buf.len() {
                if let Some(byte) = self.pending.pop_front() {
                    buf[count] = byte;
                    count += 1;
                } else {
                    break;
                }
            }
            Ok(count)
        }
    }

    #[test]
    fn module_constants_and_descriptors_match_upstream() {
        assert_eq!(CAPABILITY, "stream_filter");
        assert_eq!(PRIORITY, 320);
        assert_eq!(BUF_SIZE, 65_536);
        assert_eq!(MIN_BLOCK, 1024);
        assert_eq!(MAX_BLOCK, 1_048_576);
        assert_eq!(MODULE_SUBMODULES.len(), 4);
        assert_eq!(MODULE_SUBMODULES[0].command, "zstdcat");
        assert_eq!(MODULE_SUBMODULES[1].command, "xzcat");
        assert_eq!(MODULE_SUBMODULES[2].command, "bzcat");
        assert_eq!(MODULE_SUBMODULES[3].command, "zcat");
    }

    #[test]
    fn format_probes_accept_valid_and_reject_invalid_headers() {
        assert_eq!(detect_format(&[0x1f, 0x8b, 0x08]), Some(DecompFormat::Gzip));
        assert!(probe_gzip(&[0x1f, 0x8b]).is_err());

        let bz_valid = [b'B', b'Z', b'h', b'9', 0x31, 0x41, 0x59, 0x26, 0x53, 0x59];
        assert_eq!(detect_format(&bz_valid), Some(DecompFormat::Bzip2));
        let mut bz_bad_level = bz_valid;
        bz_bad_level[3] = b'0';
        assert!(probe_bzip2(&bz_bad_level).is_err());

        let xz_valid = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00, 0x00, 0x04];
        assert_eq!(detect_format(&xz_valid), Some(DecompFormat::Xz));
        assert!(probe_xz(&xz_valid[..7]).is_err());

        let zstd_valid = [0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x58];
        assert_eq!(detect_format(&zstd_valid), Some(DecompFormat::Zstd));
        let zstd_reserved = [0x28, 0xb5, 0x2f, 0xfd, 0x08, 0x58];
        assert!(matches!(
            probe_zstd(&zstd_reserved),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn stream_control_queries_and_mtime_handling() {
        let (tx, rx) = mpsc::channel();
        let mut upstream = MemoryUpstream::new(vec![1, 2, 3, 4]);
        upstream.mtime = None;
        upstream.can_pause = false;
        upstream.can_pace = true;

        let mut stream = DecompStream::open_with_io(
            upstream,
            ChannelWriter { tx },
            ChannelReader {
                rx,
                pending: VecDeque::new(),
            },
        )
        .expect("open_with_io should succeed");

        assert_eq!(
            stream.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            stream.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            stream.control(StreamControlQuery::CanPause).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            stream.control(StreamControlQuery::CanControlPace).unwrap(),
            StreamControlResponse::Bool(true)
        );
        assert_eq!(
            stream.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlResponse::U64(0)
        );
        assert_eq!(
            stream.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::Tick(vlc_tick_from_ms(300))
        );
        assert!(stream.control(StreamControlQuery::GetMTime).is_err());
        assert!(stream.seek(0).is_err());
        stream.close();
    }

    #[test]
    fn feeder_pipeline_transfers_multi_chunk_data_and_resumes_from_pause() {
        let payload: Vec<u8> = (0..(BUF_SIZE + 512)).map(|i| (i % 251) as u8).collect();
        let upstream = MemoryUpstream::new(payload.clone());
        let pause_events = Arc::clone(&upstream.pause_events);
        let (tx, rx) = mpsc::channel();

        let mut stream = DecompStream::open_with_io_internal(
            upstream,
            ChannelWriter { tx },
            ChannelReader {
                rx,
                pending: VecDeque::new(),
            },
            None,
            true,
        )
        .expect("paused open_with_io_internal should succeed");

        assert!(!stream.is_write_closed());
        assert_eq!(
            stream.control(StreamControlQuery::GetMTime).unwrap(),
            StreamControlResponse::U64(1_700_000_000)
        );
        assert_eq!(
            stream
                .control(StreamControlQuery::SetPauseState(false))
                .unwrap(),
            StreamControlResponse::Ack
        );

        let mut received = Vec::with_capacity(payload.len());
        let mut scratch = [0u8; 4096];
        loop {
            let n = stream.read(&mut scratch);
            if n == 0 {
                break;
            }
            received.extend_from_slice(&scratch[..n]);
        }

        assert_eq!(received, payload);
        assert_eq!(pause_events.lock().unwrap().as_slice(), &[false]);
        assert!(stream.is_write_closed());
        stream.close();
    }
}
