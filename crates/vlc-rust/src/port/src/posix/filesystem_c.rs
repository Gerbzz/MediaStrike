//! Pure-Rust port of `videolan/vlc` `src/posix/filesystem.c`.
//!
//! POSIX file system, directory, pipe, and socket helpers.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` (`src/posix/filesystem.c`)
//! - Copyright (C) 2005-2006 VLC authors and VideoLAN
//! - Copyright (C) 2005-2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::env;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, IoSlice, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Open flag: read-only access (`O_RDONLY`).
pub const VLC_O_RDONLY: i32 = 0x0000;
/// Open flag: write-only access (`O_WRONLY`).
pub const VLC_O_WRONLY: i32 = 0x0001;
/// Open flag: read-write access (`O_RDWR`).
pub const VLC_O_RDWR: i32 = 0x0002;
/// Access mode mask (`O_ACCMODE`).
pub const VLC_O_ACCMODE: i32 = 0x0003;
/// Open flag: create file if missing (`O_CREAT`).
pub const VLC_O_CREAT: i32 = 0x0040;
/// Open flag: fail if file already exists (`O_EXCL`).
pub const VLC_O_EXCL: i32 = 0x0080;
/// Open flag: truncate existing file (`O_TRUNC`).
pub const VLC_O_TRUNC: i32 = 0x0200;
/// Open flag: append writes to end (`O_APPEND`).
pub const VLC_O_APPEND: i32 = 0x0400;
/// Open flag: non-blocking mode (`O_NONBLOCK`).
pub const VLC_O_NONBLOCK: i32 = 0x0800;
/// Open flag: close-on-exec (`O_CLOEXEC`).
pub const VLC_O_CLOEXEC: i32 = 0x80000;

/// Send flag: suppress `SIGPIPE` (`MSG_NOSIGNAL`).
pub const VLC_MSG_NOSIGNAL: i32 = 0x4000;

static MKSTEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn io_err(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        io::ErrorKind::TimedOut => VlcError::Timeout,
        io::ErrorKind::UnexpectedEof => VlcError::Eof,
        _ => VlcError::Io(err.to_string()),
    }
}

fn system_time_to_vlc_tick(time: SystemTime) -> VlcTick {
    match time.duration_since(UNIX_EPOCH) {
        Ok(d) => {
            let secs = i64::try_from(d.as_secs()).unwrap_or(i64::MAX / CLOCK_FREQ);
            let micros = i64::from(d.subsec_micros());
            VLC_TICK_0
                .saturating_add(vlc_tick_from_sec(secs))
                .saturating_add(micros)
        }
        Err(_) => VLC_TICK_INVALID,
    }
}

/// File status metadata mirroring POSIX `struct stat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcStat {
    pub is_file: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub mode: u32,
    pub readonly: bool,
    pub modified_tick: VlcTick,
    pub accessed_tick: VlcTick,
    pub created_tick: VlcTick,
    pub nlink: u64,
    pub ino: u64,
    pub uid: u32,
    pub gid: u32,
}

impl VlcStat {
    fn from_metadata(meta: &Metadata) -> Self {
        let modified_tick = meta
            .modified()
            .map(system_time_to_vlc_tick)
            .unwrap_or(VLC_TICK_INVALID);
        let accessed_tick = meta
            .accessed()
            .map(system_time_to_vlc_tick)
            .unwrap_or(VLC_TICK_INVALID);
        let created_tick = meta
            .created()
            .map(system_time_to_vlc_tick)
            .unwrap_or(VLC_TICK_INVALID);

        #[cfg(unix)]
        let (mode, nlink, ino, uid, gid) = {
            use std::os::unix::fs::MetadataExt;
            (meta.mode(), meta.nlink(), meta.ino(), meta.uid(), meta.gid())
        };
        #[cfg(not(unix))]
        let (mode, nlink, ino, uid, gid) = {
            let mut m = if meta.is_dir() { 0o040755 } else { 0o100644 };
            if meta.permissions().readonly() {
                m &= !0o222;
            }
            (m, 1u64, 0u64, 0u32, 0u32)
        };

        Self {
            is_file: meta.is_file(),
            is_dir: meta.is_dir(),
            is_symlink: meta.file_type().is_symlink(),
            size: meta.len(),
            mode,
            readonly: meta.permissions().readonly(),
            modified_tick,
            accessed_tick,
            created_tick,
            nlink,
            ino,
            uid,
            gid,
        }
    }
}

/// Opens a file with close-on-exec semantics (`vlc_open`).
pub fn vlc_open(filename: impl AsRef<Path>, flags: i32, mode: u32) -> VlcResult<File> {
    let mut opts = OpenOptions::new();
    match flags & VLC_O_ACCMODE {
        VLC_O_RDONLY => {
            opts.read(true);
        }
        VLC_O_WRONLY => {
            opts.write(true);
        }
        VLC_O_RDWR => {
            opts.read(true).write(true);
        }
        other => {
            return Err(VlcError::InvalidArg(format!(
                "invalid access mode in flags: {other}"
            )));
        }
    }

    if flags & VLC_O_CREAT != 0 {
        if flags & VLC_O_EXCL != 0 {
            opts.create_new(true);
        } else {
            opts.create(true);
        }
    } else if flags & VLC_O_EXCL != 0 {
        opts.create_new(true);
    }

    if flags & VLC_O_TRUNC != 0 {
        opts.truncate(true);
    }
    if flags & VLC_O_APPEND != 0 {
        opts.append(true);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        if flags & VLC_O_CREAT != 0 {
            opts.mode(mode);
        }
    }
    #[cfg(not(unix))]
    let _ = mode;

    opts.open(filename.as_ref()).map_err(io_err)
}

/// Opens a file relative to a directory path with close-on-exec semantics (`vlc_openat`).
pub fn vlc_openat(
    dir: impl AsRef<Path>,
    filename: impl AsRef<Path>,
    flags: i32,
    mode: u32,
) -> VlcResult<File> {
    let resolved = dir.as_ref().join(filename.as_ref());
    vlc_open(resolved, flags, mode)
}

fn encode_base36(mut value: u64) -> [u8; 6] {
    const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = [b'0'; 6];
    for slot in out.iter_mut().rev() {
        *slot = ALPHABET[(value % 36) as usize];
        value /= 36;
    }
    out
}

/// Creates a unique temporary file from a template ending in `"XXXXXX"` (`vlc_mkstemp`).
///
/// Replaces the trailing `"XXXXXX"` in `template` with the generated suffix on success.
pub fn vlc_mkstemp(template: &mut String) -> VlcResult<File> {
    if !template.ends_with("XXXXXX") {
        return Err(VlcError::InvalidArg(
            "vlc_mkstemp template must end with \"XXXXXX\"".to_string(),
        ));
    }

    let prefix_len = template.len() - 6;
    let prefix = template[..prefix_len].to_string();
    let pid = u64::from(std::process::id());
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);

    for attempt in 0..1024u64 {
        let seq = MKSTEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let seed = now_nanos
            .wrapping_mul(6364136223846793005)
            .wrapping_add(pid.wrapping_shl(16))
            .wrapping_add(seq)
            .wrapping_add(attempt);
        let suffix_bytes = encode_base36(seed);
        let suffix = std::str::from_utf8(&suffix_bytes).unwrap_or("000000");
        let candidate = format!("{prefix}{suffix}");

        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        match opts.open(&candidate) {
            Ok(file) => {
                *template = candidate;
                return Ok(file);
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(io_err(err)),
        }
    }

    Err(VlcError::Io(
        "vlc_mkstemp exhausted unique filename attempts".to_string(),
    ))
}

/// Anonymous temporary file handle returned by `vlc_memfd`.
#[derive(Debug)]
pub struct VlcMemFd {
    file: Option<File>,
    cleanup_path: Option<PathBuf>,
}

impl VlcMemFd {
    /// Returns an immutable reference to the underlying `File`.
    pub fn as_file(&self) -> VlcResult<&File> {
        self.file
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("memfd already closed".to_string()))
    }

    /// Returns a mutable reference to the underlying `File`.
    pub fn as_file_mut(&mut self) -> VlcResult<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("memfd already closed".to_string()))
    }
}

impl Read for VlcMemFd {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.file.as_mut() {
            Some(f) => f.read(buf),
            None => Err(io::Error::new(io::ErrorKind::BrokenPipe, "memfd closed")),
        }
    }
}

impl Write for VlcMemFd {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.file.as_mut() {
            Some(f) => f.write(buf),
            None => Err(io::Error::new(io::ErrorKind::BrokenPipe, "memfd closed")),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.file.as_mut() {
            Some(f) => f.flush(),
            None => Err(io::Error::new(io::ErrorKind::BrokenPipe, "memfd closed")),
        }
    }
}

impl Seek for VlcMemFd {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match self.file.as_mut() {
            Some(f) => f.seek(pos),
            None => Err(io::Error::new(io::ErrorKind::BrokenPipe, "memfd closed")),
        }
    }
}

impl Drop for VlcMemFd {
    fn drop(&mut self) {
        drop(self.file.take());
        if let Some(path) = self.cleanup_path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Allocates an anonymous unlinked temporary file (`vlc_memfd`).
pub fn vlc_memfd() -> VlcResult<VlcMemFd> {
    let mut tmpl = env::temp_dir()
        .join("vlcXXXXXX")
        .to_string_lossy()
        .into_owned();
    let file = vlc_mkstemp(&mut tmpl)?;
    let path = PathBuf::from(&tmpl);

    #[cfg(unix)]
    {
        let _ = vlc_unlink(&path);
        Ok(VlcMemFd {
            file: Some(file),
            cleanup_path: None,
        })
    }
    #[cfg(not(unix))]
    {
        Ok(VlcMemFd {
            file: Some(file),
            cleanup_path: Some(path),
        })
    }
}

/// Closes a file/handle (`vlc_close`).
pub fn vlc_close<T>(handle: T) -> VlcResult<()> {
    drop(handle);
    Ok(())
}

/// Creates a directory with the specified permissions (`vlc_mkdir`).
pub fn vlc_mkdir(dirname: impl AsRef<Path>, mode: u32) -> VlcResult<()> {
    fs::create_dir(dirname.as_ref()).map_err(io_err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(mode);
        fs::set_permissions(dirname.as_ref(), perms).map_err(io_err)?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    Ok(())
}

/// Safe directory stream handle mirroring POSIX `DIR *`.
#[derive(Debug, Clone)]
pub struct VlcDir {
    entries: Vec<String>,
    pos: usize,
}

/// Opens a directory for iteration (`vlc_opendir`).
pub fn vlc_opendir(dirname: impl AsRef<Path>) -> VlcResult<VlcDir> {
    let read_dir = fs::read_dir(dirname.as_ref()).map_err(io_err)?;
    let mut entries = Vec::new();
    for item in read_dir {
        let entry = item.map_err(io_err)?;
        entries.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(VlcDir { entries, pos: 0 })
}

/// Closes a directory handle (`vlc_closedir`).
pub fn vlc_closedir(dir: VlcDir) {
    drop(dir);
}

/// Reads the next entry name from a directory stream (`vlc_readdir`).
pub fn vlc_readdir(dir: &mut VlcDir) -> Option<&str> {
    if dir.pos < dir.entries.len() {
        let idx = dir.pos;
        dir.pos += 1;
        Some(dir.entries[idx].as_str())
    } else {
        None
    }
}

/// Rewinds a directory stream to its first entry (`vlc_rewinddir`).
pub fn vlc_rewinddir(dir: &mut VlcDir) {
    dir.pos = 0;
}

/// Queries file metadata following symbolic links (`vlc_stat`).
pub fn vlc_stat(filename: impl AsRef<Path>) -> VlcResult<VlcStat> {
    let meta = fs::metadata(filename.as_ref()).map_err(io_err)?;
    Ok(VlcStat::from_metadata(&meta))
}

/// Queries file metadata without following symbolic links (`vlc_lstat`).
pub fn vlc_lstat(filename: impl AsRef<Path>) -> VlcResult<VlcStat> {
    let meta = fs::symlink_metadata(filename.as_ref()).map_err(io_err)?;
    Ok(VlcStat::from_metadata(&meta))
}

/// Removes a file (`vlc_unlink`).
pub fn vlc_unlink(filename: impl AsRef<Path>) -> VlcResult<()> {
    fs::remove_file(filename.as_ref()).map_err(io_err)
}

/// Renames or moves a file or directory (`vlc_rename`).
pub fn vlc_rename(oldpath: impl AsRef<Path>, newpath: impl AsRef<Path>) -> VlcResult<()> {
    fs::rename(oldpath.as_ref(), newpath.as_ref()).map_err(io_err)
}

/// Returns the current working directory (`vlc_getcwd`).
pub fn vlc_getcwd() -> VlcResult<PathBuf> {
    env::current_dir().map_err(io_err)
}

/// Duplicates an open file handle (`vlc_dup`).
pub fn vlc_dup(oldfd: &File) -> VlcResult<File> {
    oldfd.try_clone().map_err(io_err)
}

/// Duplicates `oldfd` into `newfd` (`vlc_dup2`).
pub fn vlc_dup2(oldfd: &File, newfd: &mut File) -> VlcResult<()> {
    *newfd = oldfd.try_clone().map_err(io_err)?;
    Ok(())
}

#[derive(Debug)]
struct PipeState {
    buf: VecDeque<u8>,
    writer_closed: bool,
    reader_closed: bool,
}

#[derive(Debug)]
struct PipeInner {
    state: Mutex<PipeState>,
    cv: Condvar,
}

/// Read end of an in-process pipe created by `vlc_pipe`.
#[derive(Debug)]
pub struct VlcPipeReader {
    inner: Arc<PipeInner>,
}

/// Write end of an in-process pipe created by `vlc_pipe`.
#[derive(Debug)]
pub struct VlcPipeWriter {
    inner: Arc<PipeInner>,
}

impl Read for VlcPipeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut guard = self
            .inner
            .state
            .lock()
            .map_err(|_| io::Error::other("pipe lock poisoned"))?;
        loop {
            if !guard.buf.is_empty() {
                let mut count = 0;
                while count < buf.len() {
                    if let Some(byte) = guard.buf.pop_front() {
                        buf[count] = byte;
                        count += 1;
                    } else {
                        break;
                    }
                }
                return Ok(count);
            }
            if guard.writer_closed {
                return Ok(0);
            }
            guard = self
                .inner
                .cv
                .wait(guard)
                .map_err(|_| io::Error::other("pipe lock poisoned"))?;
        }
    }
}

impl Drop for VlcPipeReader {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.reader_closed = true;
            self.inner.cv.notify_all();
        }
    }
}

impl Write for VlcPipeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .inner
            .state
            .lock()
            .map_err(|_| io::Error::other("pipe lock poisoned"))?;
        if guard.reader_closed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "pipe reader closed",
            ));
        }
        guard.buf.extend(buf.iter().copied());
        self.inner.cv.notify_all();
        Ok(buf.len())
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        let mut guard = self
            .inner
            .state
            .lock()
            .map_err(|_| io::Error::other("pipe lock poisoned"))?;
        if guard.reader_closed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "pipe reader closed",
            ));
        }
        let mut total = 0usize;
        for slice in bufs {
            guard.buf.extend(slice.iter().copied());
            total += slice.len();
        }
        self.inner.cv.notify_all();
        Ok(total)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for VlcPipeWriter {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.writer_closed = true;
            self.inner.cv.notify_all();
        }
    }
}

/// Creates an anonymous pipe pair `(reader, writer)` (`vlc_pipe`).
pub fn vlc_pipe() -> VlcResult<(VlcPipeReader, VlcPipeWriter)> {
    let inner = Arc::new(PipeInner {
        state: Mutex::new(PipeState {
            buf: VecDeque::new(),
            writer_closed: false,
            reader_closed: false,
        }),
        cv: Condvar::new(),
    });
    Ok((
        VlcPipeReader {
            inner: Arc::clone(&inner),
        },
        VlcPipeWriter { inner },
    ))
}

/// Writes a byte buffer to a writable stream without `SIGPIPE` (`vlc_write`).
pub fn vlc_write<W: Write>(writer: &mut W, buf: &[u8]) -> VlcResult<usize> {
    let iov = [IoSlice::new(buf)];
    vlc_writev(writer, &iov)
}

/// Writes vectored buffers to a writable stream without `SIGPIPE` (`vlc_writev`).
///
/// Retries on `ErrorKind::Interrupted` and advances across remaining slices on
/// platforms/writers whose `write_vectored` writes a single buffer per call
/// (such as `std::fs::File` on Windows).
pub fn vlc_writev<W: Write>(writer: &mut W, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
    let mut rem: Vec<&[u8]> = iov
        .iter()
        .map(|s| s.as_ref())
        .filter(|s| !s.is_empty())
        .collect();
    if rem.is_empty() {
        return Ok(0);
    }

    let mut slices: Vec<IoSlice<'_>> = rem.iter().map(|&s| IoSlice::new(s)).collect();
    let mut idx = 0usize;
    let mut total = 0usize;

    while idx < slices.len() {
        match writer.write_vectored(&slices[idx..]) {
            Ok(0) => break,
            Ok(mut n) => {
                total += n;
                while idx < slices.len() && n > 0 {
                    let len = rem[idx].len();
                    if n >= len {
                        n -= len;
                        idx += 1;
                    } else {
                        rem[idx] = &rem[idx][n..];
                        slices[idx] = IoSlice::new(rem[idx]);
                        n = 0;
                    }
                }
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => {
                if total > 0 {
                    return Ok(total);
                }
                return Err(io_err(err));
            }
        }
    }

    Ok(total)
}

/// Socket protocol family (`pf`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcProtocolFamily {
    Unspec,
    Inet,
    Inet6,
    Unix,
}

/// Socket type (`type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcSocketType {
    Stream,
    Dgram,
}

/// Safe cross-platform socket wrapper mirroring POSIX socket descriptors.
#[derive(Debug)]
pub enum VlcSocket {
    Unbound {
        family: VlcProtocolFamily,
        sock_type: VlcSocketType,
        proto: i32,
        nonblock: bool,
    },
    TcpListener(TcpListener),
    TcpStream(TcpStream),
    Udp(UdpSocket),
}

impl VlcSocket {
    /// Applies non-blocking mode to the socket (`vlc_socket_setup`).
    pub fn set_nonblocking(&mut self, nonblock: bool) -> VlcResult<()> {
        match self {
            Self::Unbound { nonblock: nb, .. } => {
                *nb = nonblock;
                Ok(())
            }
            Self::TcpListener(l) => l.set_nonblocking(nonblock).map_err(io_err),
            Self::TcpStream(s) => s.set_nonblocking(nonblock).map_err(io_err),
            Self::Udp(u) => u.set_nonblocking(nonblock).map_err(io_err),
        }
    }

    /// Returns the local bound address when the socket is bound or connected.
    pub fn local_addr(&self) -> VlcResult<SocketAddr> {
        match self {
            Self::Unbound { .. } => Err(VlcError::InvalidArg("socket is unbound".to_string())),
            Self::TcpListener(l) => l.local_addr().map_err(io_err),
            Self::TcpStream(s) => s.local_addr().map_err(io_err),
            Self::Udp(u) => u.local_addr().map_err(io_err),
        }
    }
}

/// Scatter-gather message header for `vlc_sendmsg` (`struct msghdr`).
pub struct VlcMsgHdr<'a> {
    pub msg_name: Option<SocketAddr>,
    pub msg_iov: &'a [IoSlice<'a>],
}

/// Allocates a socket descriptor configuration (`vlc_socket`).
pub fn vlc_socket(
    pf: VlcProtocolFamily,
    sock_type: VlcSocketType,
    proto: i32,
    nonblock: bool,
) -> VlcResult<VlcSocket> {
    if pf == VlcProtocolFamily::Unspec {
        return Err(VlcError::Unsupported(
            "AF_UNSPEC cannot instantiate a socket".to_string(),
        ));
    }
    Ok(VlcSocket::Unbound {
        family: pf,
        sock_type,
        proto,
        nonblock,
    })
}

/// Creates a connected pair of sockets (`vlc_socketpair`).
pub fn vlc_socketpair(
    pf: VlcProtocolFamily,
    sock_type: VlcSocketType,
    _proto: i32,
    nonblock: bool,
) -> VlcResult<(VlcSocket, VlcSocket)> {
    let loopback = match pf {
        VlcProtocolFamily::Inet | VlcProtocolFamily::Unix => IpAddr::V4(Ipv4Addr::LOCALHOST),
        VlcProtocolFamily::Inet6 => IpAddr::V6(Ipv6Addr::LOCALHOST),
        VlcProtocolFamily::Unspec => {
            return Err(VlcError::InvalidArg(
                "vlc_socketpair requires a concrete protocol family".to_string(),
            ));
        }
    };

    match sock_type {
        VlcSocketType::Stream => {
            let listener = TcpListener::bind(SocketAddr::new(loopback, 0)).map_err(io_err)?;
            let addr = listener.local_addr().map_err(io_err)?;
            let s0 = TcpStream::connect(addr).map_err(io_err)?;
            let (s1, _) = listener.accept().map_err(io_err)?;
            s0.set_nonblocking(nonblock).map_err(io_err)?;
            s1.set_nonblocking(nonblock).map_err(io_err)?;
            Ok((VlcSocket::TcpStream(s0), VlcSocket::TcpStream(s1)))
        }
        VlcSocketType::Dgram => {
            let u0 = UdpSocket::bind(SocketAddr::new(loopback, 0)).map_err(io_err)?;
            let u1 = UdpSocket::bind(SocketAddr::new(loopback, 0)).map_err(io_err)?;
            let a0 = u0.local_addr().map_err(io_err)?;
            let a1 = u1.local_addr().map_err(io_err)?;
            u0.connect(a1).map_err(io_err)?;
            u1.connect(a0).map_err(io_err)?;
            u0.set_nonblocking(nonblock).map_err(io_err)?;
            u1.set_nonblocking(nonblock).map_err(io_err)?;
            Ok((VlcSocket::Udp(u0), VlcSocket::Udp(u1)))
        }
    }
}

/// Accepts an incoming connection on a listening socket (`vlc_accept`).
pub fn vlc_accept(listener: &VlcSocket, nonblock: bool) -> VlcResult<(VlcSocket, SocketAddr)> {
    match listener {
        VlcSocket::TcpListener(l) => {
            let (stream, addr) = l.accept().map_err(io_err)?;
            stream.set_nonblocking(nonblock).map_err(io_err)?;
            Ok((VlcSocket::TcpStream(stream), addr))
        }
        _ => Err(VlcError::InvalidArg(
            "vlc_accept requires a TcpListener socket".to_string(),
        )),
    }
}

/// Sends bytes on a connected socket without `SIGPIPE` (`vlc_send`).
pub fn vlc_send(sock: &mut VlcSocket, buf: &[u8], flags: i32) -> VlcResult<usize> {
    vlc_sendto(sock, buf, flags, None)
}

/// Sends bytes on a socket to an optional destination without `SIGPIPE` (`vlc_sendto`).
pub fn vlc_sendto(
    sock: &mut VlcSocket,
    buf: &[u8],
    flags: i32,
    dst: Option<SocketAddr>,
) -> VlcResult<usize> {
    let iov = [IoSlice::new(buf)];
    let msg = VlcMsgHdr {
        msg_name: dst,
        msg_iov: &iov,
    };
    vlc_sendmsg(sock, &msg, flags)
}

/// Sends a scatter-gather message on a socket with `MSG_NOSIGNAL` (`vlc_sendmsg`).
pub fn vlc_sendmsg(sock: &mut VlcSocket, msg: &VlcMsgHdr<'_>, flags: i32) -> VlcResult<usize> {
    let _effective_flags = flags | VLC_MSG_NOSIGNAL;

    match sock {
        VlcSocket::TcpStream(stream) => {
            if msg.msg_name.is_some() {
                return Err(VlcError::InvalidArg(
                    "destination address is invalid for connected stream socket".to_string(),
                ));
            }
            stream.write_vectored(msg.msg_iov).map_err(io_err)
        }
        VlcSocket::Udp(udp) => {
            let combined: Vec<u8>;
            let payload: &[u8] = match msg.msg_iov {
                [] => &[],
                [only] => only,
                many => {
                    let total_len: usize = many.iter().map(|s| s.len()).sum();
                    let mut buf = Vec::with_capacity(total_len);
                    for s in many {
                        buf.extend_from_slice(s);
                    }
                    combined = buf;
                    &combined
                }
            };
            match msg.msg_name {
                Some(addr) => udp.send_to(payload, addr).map_err(io_err),
                None => udp.send(payload).map_err(io_err),
            }
        }
        VlcSocket::Unbound { .. } | VlcSocket::TcpListener(_) => Err(VlcError::InvalidArg(
            "socket is not connected or datagram-bound for sending".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_test_dir(tag: &str) -> PathBuf {
        let seq = MKSTEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "vlc_fs_test_{tag}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn open_stat_rename_unlink_roundtrip() {
        let dir = unique_test_dir("roundtrip");
        vlc_mkdir(&dir, 0o755).expect("mkdir");

        let mut file = vlc_openat(&dir, "sample.bin", VLC_O_RDWR | VLC_O_CREAT | VLC_O_EXCL, 0o644)
            .expect("openat create");
        let iov = [IoSlice::new(b"hello "), IoSlice::new(b"vlc")];
        let written = vlc_writev(&mut file, &iov).expect("writev");
        assert_eq!(written, 9);
        vlc_close(file).expect("close");

        let src = dir.join("sample.bin");
        let dst = dir.join("renamed.bin");
        let st = vlc_stat(&src).expect("stat");
        assert!(st.is_file);
        assert!(!st.is_dir);
        assert_eq!(st.size, 9);

        vlc_rename(&src, &dst).expect("rename");
        assert!(vlc_stat(&src).is_err());
        assert_eq!(vlc_lstat(&dst).expect("lstat").size, 9);

        vlc_unlink(&dst).expect("unlink");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn opendir_readdir_rewinddir_cycle() {
        let dir = unique_test_dir("readdir");
        vlc_mkdir(&dir, 0o755).expect("mkdir");
        let f1 = vlc_openat(&dir, "a.txt", VLC_O_WRONLY | VLC_O_CREAT, 0o644).expect("a");
        let f2 = vlc_openat(&dir, "b.txt", VLC_O_WRONLY | VLC_O_CREAT, 0o644).expect("b");
        vlc_close(f1).expect("close a");
        vlc_close(f2).expect("close b");

        let mut d = vlc_opendir(&dir).expect("opendir");
        let mut first_pass = Vec::new();
        while let Some(name) = vlc_readdir(&mut d) {
            first_pass.push(name.to_string());
        }
        assert_eq!(first_pass.len(), 2);

        vlc_rewinddir(&mut d);
        let mut second_pass = Vec::new();
        while let Some(name) = vlc_readdir(&mut d) {
            second_pass.push(name.to_string());
        }
        assert_eq!(first_pass, second_pass);
        vlc_closedir(d);

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn mkstemp_and_memfd_behavior() {
        assert!(vlc_mkstemp(&mut String::from("bad_template")).is_err());

        let mut mem = vlc_memfd().expect("memfd");
        let n = vlc_write(&mut mem, b"memfd-payload").expect("write memfd");
        assert_eq!(n, 13);
        mem.seek(SeekFrom::Start(0)).expect("seek");
        let mut out = String::new();
        mem.read_to_string(&mut out).expect("read memfd");
        assert_eq!(out, "memfd-payload");
        vlc_close(mem).expect("close memfd");
    }

    #[test]
    fn pipe_writev_and_eof() {
        let (mut r, mut w) = vlc_pipe().expect("pipe");
        let iov = [IoSlice::new(b"abc"), IoSlice::new(b"12345")];
        assert_eq!(vlc_writev(&mut w, &iov).expect("writev"), 8);
        drop(w);

        let mut buf = Vec::new();
        r.read_to_end(&mut buf).expect("read_to_end");
        assert_eq!(buf, b"abc12345");
    }

    #[test]
    fn socket_validation_and_getcwd() {
        let cwd = vlc_getcwd().expect("getcwd");
        assert!(cwd.is_absolute());

        assert!(vlc_socket(VlcProtocolFamily::Unspec, VlcSocketType::Stream, 0, true).is_err());
        let mut sock =
            vlc_socket(VlcProtocolFamily::Inet, VlcSocketType::Stream, 0, true).expect("socket");
        assert!(vlc_send(&mut sock, b"x", 0).is_err());
    }
}
