//! OS/2 filesystem, descriptor, pipe, and socket helpers.
//!
//! Pure-Rust port of `videolan/vlc` `src/os2/filesystem.c` (~387 LOC).
//!
//! Upstream provenance:
//! - Original C file: `src/os2/filesystem.c`
//! - Copyright (C) 2005-2006 VLC authors and VideoLAN
//! - Copyright © 2005-2008 Rémi Denis-Courmont
//! - Copyright (C) 2012 KO Myung-Hun
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{BTreeMap, VecDeque};
use std::env;
use std::fs::{self, File, OpenOptions, ReadDir};
use std::io::{self, IoSlice, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// POSIX / OS/2 file permission mode type (`mode_t`).
pub type VlcMode = u32;

// Open flags mirroring OS/2 `fcntl.h` / POSIX constants.
pub const O_RDONLY: u32 = 0x0000;
pub const O_WRONLY: u32 = 0x0001;
pub const O_RDWR: u32 = 0x0002;
pub const O_ACCMODE: u32 = 0x0003;
pub const O_APPEND: u32 = 0x0008;
pub const O_CREAT: u32 = 0x0100;
pub const O_TRUNC: u32 = 0x0200;
pub const O_EXCL: u32 = 0x0400;
pub const O_NONBLOCK: u32 = 0x0800;
pub const O_BINARY: u32 = 0x8000;
pub const O_CLOEXEC: u32 = 0x0001_0000;

/// Descriptor close-on-exec flag (`FD_CLOEXEC`).
pub const FD_CLOEXEC: u32 = 1;

// Address families and socket types.
pub const AF_LOCAL: i32 = 1;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;

// Shutdown directions.
pub const SHUT_RD: i32 = 0;
pub const SHUT_WR: i32 = 1;
pub const SHUT_RDWR: i32 = 2;

// Send flags.
pub const MSG_PEEK: i32 = 0x02;
pub const MSG_DONTWAIT: i32 = 0x40;

// Stat file-type mode bits (`S_IF*`).
pub const S_IFMT: u32 = 0o170000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFLNK: u32 = 0o120000;

/// Safe Rust representation of `struct stat` populated by [`vlc_stat`] and [`vlc_lstat`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcStat {
    pub size: u64,
    pub mode: VlcMode,
    pub is_file: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub readonly: bool,
    pub modified_sec: Option<i64>,
    pub accessed_sec: Option<i64>,
    pub created_sec: Option<i64>,
}

/// Safe Rust representation of `DIR *` used by [`vlc_opendir`], [`vlc_readdir`],
/// [`vlc_rewinddir`], and [`vlc_closedir`].
#[derive(Debug)]
pub struct VlcDir {
    path: PathBuf,
    iter: Option<ReadDir>,
}

impl VlcDir {
    /// Reads the next entry name in the directory stream, returning `Ok(None)` at end.
    pub fn read_next(&mut self) -> VlcResult<Option<String>> {
        let iter = self
            .iter
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("directory handle is closed".into()))?;
        match iter.next() {
            Some(Ok(entry)) => Ok(Some(entry.file_name().to_string_lossy().into_owned())),
            Some(Err(err)) => Err(map_io_err(err)),
            None => Ok(None),
        }
    }

    /// Rewinds the directory stream back to the first entry.
    pub fn rewind(&mut self) -> VlcResult<()> {
        if self.iter.is_none() {
            return Err(VlcError::InvalidArg("directory handle is closed".into()));
        }
        let fresh = fs::read_dir(&self.path).map_err(map_io_err)?;
        self.iter = Some(fresh);
        Ok(())
    }

    /// Closes the underlying directory iterator.
    pub fn close(&mut self) {
        self.iter = None;
    }
}

/// Scatter/gather slice mirroring `struct iovec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcIovec<'a> {
    pub base: &'a [u8],
}

impl<'a> VlcIovec<'a> {
    pub const fn new(base: &'a [u8]) -> Self {
        Self { base }
    }
}

/// Message header mirroring `struct msghdr` for [`vlc_sendmsg`].
#[derive(Debug, Clone)]
pub struct VlcMsgHdr<'a> {
    pub name: Option<SocketAddr>,
    pub iov: &'a [VlcIovec<'a>],
}

impl<'a> VlcMsgHdr<'a> {
    pub const fn new(name: Option<SocketAddr>, iov: &'a [VlcIovec<'a>]) -> Self {
        Self { name, iov }
    }
}

#[derive(Debug)]
struct HalfState {
    buf: VecDeque<u8>,
    writers: usize,
    readers: usize,
}

#[derive(Debug)]
struct HalfChannel {
    state: Mutex<HalfState>,
    cv: Condvar,
}

impl HalfChannel {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(HalfState {
                buf: VecDeque::new(),
                writers: 1,
                readers: 1,
            }),
            cv: Condvar::new(),
        })
    }

    fn write_bytes(&self, data: &[u8], nonblock: bool) -> VlcResult<usize> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Io("channel lock poisoned".into()))?;
        if state.readers == 0 {
            return Err(VlcError::Io("broken pipe (EPIPE)".into()));
        }
        if data.is_empty() {
            return Ok(0);
        }
        let _ = nonblock;
        state.buf.extend(data);
        self.cv.notify_all();
        Ok(data.len())
    }

    fn read_bytes(&self, out: &mut [u8], nonblock: bool) -> VlcResult<usize> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Io("channel lock poisoned".into()))?;
        loop {
            if !state.buf.is_empty() {
                let n = out.len().min(state.buf.len());
                for slot in out.iter_mut().take(n) {
                    if let Some(b) = state.buf.pop_front() {
                        *slot = b;
                    }
                }
                return Ok(n);
            }
            if state.writers == 0 {
                return Ok(0);
            }
            if nonblock {
                return Err(VlcError::Io("operation would block (EAGAIN)".into()));
            }
            state = self
                .cv
                .wait(state)
                .map_err(|_| VlcError::Io("channel lock poisoned".into()))?;
        }
    }
}

/// Safe in-process stream/pipe endpoint backing [`vlc_pipe`] and [`vlc_socketpair`].
#[derive(Debug)]
pub struct LocalEndpoint {
    tx: Arc<HalfChannel>,
    rx: Arc<HalfChannel>,
    can_write: bool,
    can_read: bool,
}

impl LocalEndpoint {
    fn new_pair() -> (Self, Self) {
        let a_to_b = HalfChannel::new();
        let b_to_a = HalfChannel::new();
        let a = Self {
            tx: Arc::clone(&a_to_b),
            rx: Arc::clone(&b_to_a),
            can_write: true,
            can_read: true,
        };
        let b = Self {
            tx: b_to_a,
            rx: a_to_b,
            can_write: true,
            can_read: true,
        };
        (a, b)
    }

    /// Closes the read, write, or both directions (`SHUT_RD`, `SHUT_WR`, `SHUT_RDWR`).
    pub fn shutdown(&mut self, how: i32) -> VlcResult<()> {
        match how {
            SHUT_RD => self.close_read(),
            SHUT_WR => self.close_write(),
            SHUT_RDWR => {
                self.close_read();
                self.close_write();
            }
            _ => return Err(VlcError::InvalidArg(format!("invalid shutdown mode: {how}"))),
        }
        Ok(())
    }

    fn close_write(&mut self) {
        if self.can_write {
            self.can_write = false;
            if let Ok(mut state) = self.tx.state.lock() {
                state.writers = state.writers.saturating_sub(1);
                self.tx.cv.notify_all();
            }
        }
    }

    fn close_read(&mut self) {
        if self.can_read {
            self.can_read = false;
            if let Ok(mut state) = self.rx.state.lock() {
                state.readers = state.readers.saturating_sub(1);
                self.rx.cv.notify_all();
            }
        }
    }

    pub fn try_clone(&self) -> VlcResult<Self> {
        if self.can_write {
            let mut state = self
                .tx
                .state
                .lock()
                .map_err(|_| VlcError::Io("channel lock poisoned".into()))?;
            state.writers += 1;
        }
        if self.can_read {
            let mut state = self
                .rx
                .state
                .lock()
                .map_err(|_| VlcError::Io("channel lock poisoned".into()))?;
            state.readers += 1;
        }
        Ok(Self {
            tx: Arc::clone(&self.tx),
            rx: Arc::clone(&self.rx),
            can_write: self.can_write,
            can_read: self.can_read,
        })
    }

    pub fn write(&self, data: &[u8], nonblock: bool) -> VlcResult<usize> {
        if !self.can_write {
            return Err(VlcError::Io("broken pipe (EPIPE): write side shut down".into()));
        }
        self.tx.write_bytes(data, nonblock)
    }

    pub fn write_vectored(&self, iov: &[VlcIovec<'_>], nonblock: bool) -> VlcResult<usize> {
        if !self.can_write {
            return Err(VlcError::Io("broken pipe (EPIPE): write side shut down".into()));
        }
        let mut total = 0usize;
        for slice in iov {
            total += self.tx.write_bytes(slice.base, nonblock)?;
        }
        Ok(total)
    }

    pub fn read(&self, out: &mut [u8], nonblock: bool) -> VlcResult<usize> {
        if !self.can_read {
            return Ok(0);
        }
        self.rx.read_bytes(out, nonblock)
    }
}

impl Drop for LocalEndpoint {
    fn drop(&mut self) {
        self.close_write();
        self.close_read();
    }
}

/// Underlying safe resource owned by a [`VlcDescriptor`].
#[derive(Debug)]
pub enum VlcHandle {
    File(File),
    LocalStream(LocalEndpoint),
    TcpStream(TcpStream),
    TcpListener(TcpListener),
    UdpSocket(UdpSocket),
}

/// Open descriptor wrapper tracking OS/2 descriptor flags (`FD_CLOEXEC`, `O_BINARY`, `O_NONBLOCK`).
#[derive(Debug)]
pub struct VlcDescriptor {
    pub handle: VlcHandle,
    pub cloexec: bool,
    pub binary: bool,
    pub nonblock: bool,
}

impl VlcDescriptor {
    fn new(handle: VlcHandle, cloexec: bool, binary: bool, nonblock: bool) -> Self {
        Self {
            handle,
            cloexec,
            binary,
            nonblock,
        }
    }

    /// Configures `FD_CLOEXEC` and `O_NONBLOCK` matching `vlc_socket_setup`.
    pub fn socket_setup(&mut self, nonblock: bool) -> VlcResult<()> {
        self.cloexec = true;
        self.nonblock = nonblock;
        match &self.handle {
            VlcHandle::TcpStream(s) => s.set_nonblocking(nonblock).map_err(map_io_err),
            VlcHandle::TcpListener(l) => l.set_nonblocking(nonblock).map_err(map_io_err),
            VlcHandle::UdpSocket(u) => u.set_nonblocking(nonblock).map_err(map_io_err),
            VlcHandle::LocalStream(_) | VlcHandle::File(_) => Ok(()),
        }
    }

    /// Sets binary translation mode (`O_BINARY` via `setmode`).
    pub fn set_binary_mode(&mut self, binary: bool) {
        self.binary = binary;
    }

    /// Reads bytes from the descriptor (files, pipes, local streams, TCP/UDP sockets).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        match &mut self.handle {
            VlcHandle::File(f) => f.read(buf).map_err(map_io_err),
            VlcHandle::LocalStream(ep) => ep.read(buf, self.nonblock),
            VlcHandle::TcpStream(s) => s.read(buf).map_err(map_io_err),
            VlcHandle::UdpSocket(u) => u.recv(buf).map_err(map_io_err),
            VlcHandle::TcpListener(_) => {
                Err(VlcError::InvalidArg("cannot read from listening socket".into()))
            }
        }
    }
}

/// Pure-Rust descriptor table modeling integer `fd` operations such as [`VlcFsTable::vlc_dup2`].
#[derive(Debug, Default)]
pub struct VlcFsTable {
    entries: BTreeMap<i32, VlcDescriptor>,
    next_fd: i32,
}

impl VlcFsTable {
    /// Creates an empty descriptor table starting allocation at `fd = 3` (after stdio).
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            next_fd: 3,
        }
    }

    fn alloc_fd(&mut self) -> i32 {
        while self.entries.contains_key(&self.next_fd) {
            self.next_fd = self.next_fd.saturating_add(1);
        }
        let fd = self.next_fd;
        self.next_fd = self.next_fd.saturating_add(1);
        fd
    }

    /// Inserts an already-constructed descriptor and returns its assigned `fd`.
    pub fn insert(&mut self, desc: VlcDescriptor) -> i32 {
        let fd = self.alloc_fd();
        self.entries.insert(fd, desc);
        fd
    }

    /// Returns a shared reference to the descriptor for `fd`.
    pub fn get(&self, fd: i32) -> VlcResult<&VlcDescriptor> {
        self.entries
            .get(&fd)
            .ok_or_else(|| VlcError::InvalidArg(format!("bad file descriptor: {fd}")))
    }

    /// Returns a mutable reference to the descriptor for `fd`.
    pub fn get_mut(&mut self, fd: i32) -> VlcResult<&mut VlcDescriptor> {
        self.entries
            .get_mut(&fd)
            .ok_or_else(|| VlcError::InvalidArg(format!("bad file descriptor: {fd}")))
    }

    /// Table-backed `vlc_open`.
    pub fn vlc_open(&mut self, filename: &str, flags: u32, mode: VlcMode) -> VlcResult<i32> {
        let desc = vlc_open(filename, flags, mode)?;
        Ok(self.insert(desc))
    }

    /// Table-backed `vlc_close`.
    pub fn vlc_close(&mut self, fd: i32) -> VlcResult<()> {
        let desc = self
            .entries
            .remove(&fd)
            .ok_or_else(|| VlcError::InvalidArg(format!("bad file descriptor: {fd}")))?;
        vlc_close(desc);
        Ok(())
    }

    /// Table-backed `vlc_dup`.
    pub fn vlc_dup(&mut self, oldfd: i32) -> VlcResult<i32> {
        let cloned = {
            let orig = self.get(oldfd)?;
            vlc_dup(orig)?
        };
        Ok(self.insert(cloned))
    }

    /// Table-backed `vlc_dup2` (sets `O_BINARY` on the duplicated descriptor).
    pub fn vlc_dup2(&mut self, oldfd: i32, newfd: i32) -> VlcResult<i32> {
        if newfd < 0 {
            return Err(VlcError::InvalidArg(format!("invalid target fd: {newfd}")));
        }
        if oldfd == newfd {
            let desc = self.get_mut(oldfd)?;
            desc.set_binary_mode(true);
            return Ok(newfd);
        }
        let mut cloned = {
            let orig = self.get(oldfd)?;
            vlc_dup(orig)?
        };
        cloned.set_binary_mode(true);
        self.entries.insert(newfd, cloned);
        Ok(newfd)
    }

    /// Table-backed `vlc_pipe`.
    pub fn vlc_pipe(&mut self) -> VlcResult<[i32; 2]> {
        let [r, w] = vlc_pipe()?;
        let rfd = self.insert(r);
        let wfd = self.insert(w);
        Ok([rfd, wfd])
    }

    /// Table-backed `vlc_socketpair`.
    pub fn vlc_socketpair(
        &mut self,
        pf: i32,
        sock_type: i32,
        proto: i32,
        nonblock: bool,
    ) -> VlcResult<[i32; 2]> {
        let [a, b] = vlc_socketpair(pf, sock_type, proto, nonblock)?;
        let fda = self.insert(a);
        let fdb = self.insert(b);
        Ok([fda, fdb])
    }

    /// Table-backed `vlc_write`.
    pub fn vlc_write(&mut self, fd: i32, buf: &[u8]) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        vlc_write(desc, buf)
    }

    /// Table-backed `vlc_writev`.
    pub fn vlc_writev(&mut self, fd: i32, iov: &[VlcIovec<'_>]) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        vlc_writev(desc, iov)
    }

    /// Table-backed `vlc_read`.
    pub fn vlc_read(&mut self, fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        desc.read(buf)
    }

    /// Table-backed `vlc_send`.
    pub fn vlc_send(&mut self, fd: i32, buf: &[u8], flags: i32) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        vlc_send(desc, buf, flags)
    }

    /// Table-backed `vlc_sendto`.
    pub fn vlc_sendto(
        &mut self,
        fd: i32,
        buf: &[u8],
        flags: i32,
        dst: SocketAddr,
    ) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        vlc_sendto(desc, buf, flags, dst)
    }

    /// Table-backed `vlc_sendmsg`.
    pub fn vlc_sendmsg(
        &mut self,
        fd: i32,
        msg: &VlcMsgHdr<'_>,
        flags: i32,
    ) -> VlcResult<usize> {
        let desc = self.get_mut(fd)?;
        vlc_sendmsg(desc, msg, flags)
    }
}

fn validate_path(path: &str) -> VlcResult<&Path> {
    if path.is_empty() {
        return Err(VlcError::NotFound("empty path".into()));
    }
    if path.contains('\0') {
        return Err(VlcError::InvalidArg(
            "path contains interior NUL byte".into(),
        ));
    }
    Ok(Path::new(path))
}

fn map_io_err(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        io::ErrorKind::TimedOut => VlcError::Timeout,
        io::ErrorKind::Unsupported => VlcError::Unsupported(err.to_string()),
        io::ErrorKind::UnexpectedEof => VlcError::Eof,
        io::ErrorKind::BrokenPipe => VlcError::Io("broken pipe (EPIPE)".into()),
        _ => VlcError::Io(err.to_string()),
    }
}

fn system_time_to_unix_sec(t: io::Result<std::time::SystemTime>) -> Option<i64> {
    let st = t.ok()?;
    match st.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(e) => i64::try_from(e.duration().as_secs()).ok().map(|s| -s),
    }
}

/// Opens a file with `O_*` flags and optional permission `mode`, marking `FD_CLOEXEC`.
pub fn vlc_open(filename: &str, flags: u32, _mode: VlcMode) -> VlcResult<VlcDescriptor> {
    let path = validate_path(filename)?;
    let acc = flags & O_ACCMODE;
    let read = acc == O_RDONLY || acc == O_RDWR;
    let write = acc == O_WRONLY || acc == O_RDWR;
    let create = (flags & O_CREAT) != 0;
    let create_new = create && (flags & O_EXCL) != 0;
    let truncate = (flags & O_TRUNC) != 0;
    let append = (flags & O_APPEND) != 0;

    let mut opts = OpenOptions::new();
    opts.read(read).write(write).append(append);
    if create_new {
        opts.create_new(true);
    } else if create {
        opts.create(true);
    }
    if truncate && !create_new {
        opts.truncate(true);
    }

    let file = opts.open(path).map_err(map_io_err)?;
    Ok(VlcDescriptor::new(
        VlcHandle::File(file),
        true,
        (flags & O_BINARY) != 0,
        (flags & O_NONBLOCK) != 0,
    ))
}

/// Unsupported on OS/2 (`ENOSYS`).
pub fn vlc_openat(
    _dir: i32,
    _filename: &str,
    _flags: u32,
    _mode: VlcMode,
) -> VlcResult<VlcDescriptor> {
    Err(VlcError::Unsupported("vlc_openat is not supported on OS/2 (ENOSYS)".into()))
}

/// Unsupported on OS/2 (`ENOSYS`).
pub fn vlc_memfd() -> VlcResult<VlcDescriptor> {
    Err(VlcError::Unsupported("vlc_memfd is not supported on OS/2 (ENOSYS)".into()))
}

/// Closes a [`VlcDescriptor`].
pub fn vlc_close(desc: VlcDescriptor) {
    drop(desc);
}

/// Creates a directory at `dirname`.
pub fn vlc_mkdir(dirname: &str, _mode: VlcMode) -> VlcResult<()> {
    let path = validate_path(dirname)?;
    fs::create_dir(path).map_err(map_io_err)
}

/// Opens a directory stream for iteration.
pub fn vlc_opendir(dirname: &str) -> VlcResult<VlcDir> {
    let path = validate_path(dirname)?.to_path_buf();
    let iter = fs::read_dir(&path).map_err(map_io_err)?;
    Ok(VlcDir {
        path,
        iter: Some(iter),
    })
}

/// Closes a directory stream opened by [`vlc_opendir`].
pub fn vlc_closedir(mut dir: VlcDir) {
    dir.close();
}

/// Reads the next entry name from a [`VlcDir`].
pub fn vlc_readdir(dir: &mut VlcDir) -> VlcResult<Option<String>> {
    dir.read_next()
}

/// Rewinds a [`VlcDir`] back to the start of the directory.
pub fn vlc_rewinddir(dir: &mut VlcDir) -> VlcResult<()> {
    dir.rewind()
}

fn vlc_stat_ex(filename: &str, deref: bool) -> VlcResult<VlcStat> {
    let path = validate_path(filename)?;
    let meta = if deref {
        fs::metadata(path)
    } else {
        fs::symlink_metadata(path)
    }
    .map_err(map_io_err)?;

    let ft = meta.file_type();
    let is_dir = ft.is_dir();
    let is_symlink = ft.is_symlink();
    let is_file = ft.is_file();
    let readonly = meta.permissions().readonly();

    let type_bits = if is_dir {
        S_IFDIR
    } else if is_symlink {
        S_IFLNK
    } else {
        S_IFREG
    };
    let perm_bits = match (is_dir, readonly) {
        (true, true) => 0o555,
        (true, false) => 0o755,
        (false, true) => 0o444,
        (false, false) => 0o644,
    };

    Ok(VlcStat {
        size: meta.len(),
        mode: type_bits | perm_bits,
        is_file,
        is_dir,
        is_symlink,
        readonly,
        modified_sec: system_time_to_unix_sec(meta.modified()),
        accessed_sec: system_time_to_unix_sec(meta.accessed()),
        created_sec: system_time_to_unix_sec(meta.created()),
    })
}

/// Queries file metadata, following symbolic links.
pub fn vlc_stat(filename: &str) -> VlcResult<VlcStat> {
    vlc_stat_ex(filename, true)
}

/// Queries file metadata without following symbolic links.
pub fn vlc_lstat(filename: &str) -> VlcResult<VlcStat> {
    vlc_stat_ex(filename, false)
}

/// Removes a file at `filename`.
pub fn vlc_unlink(filename: &str) -> VlcResult<()> {
    let path = validate_path(filename)?;
    fs::remove_file(path).map_err(map_io_err)
}

/// Renames `oldpath` to `newpath`.
pub fn vlc_rename(oldpath: &str, newpath: &str) -> VlcResult<()> {
    let old = validate_path(oldpath)?;
    let new = validate_path(newpath)?;
    fs::rename(old, new).map_err(map_io_err)
}

/// Returns the current working directory, preferring `$PWD` when it resolves to `.`.
pub fn vlc_getcwd() -> VlcResult<String> {
    if let Some(pwd) = env::var_os("PWD") {
        if !pwd.is_empty() {
            if let (Ok(c_pwd), Ok(c_dot)) = (fs::canonicalize(&pwd), fs::canonicalize(".")) {
                if c_pwd == c_dot {
                    return Ok(pwd.to_string_lossy().into_owned());
                }
            }
        }
    }
    let cwd = env::current_dir().map_err(map_io_err)?;
    Ok(cwd.to_string_lossy().into_owned())
}

/// Duplicates a descriptor with `FD_CLOEXEC` enabled.
pub fn vlc_dup(old: &VlcDescriptor) -> VlcResult<VlcDescriptor> {
    let handle = match &old.handle {
        VlcHandle::File(f) => VlcHandle::File(f.try_clone().map_err(map_io_err)?),
        VlcHandle::LocalStream(ep) => VlcHandle::LocalStream(ep.try_clone()?),
        VlcHandle::TcpStream(s) => VlcHandle::TcpStream(s.try_clone().map_err(map_io_err)?),
        VlcHandle::TcpListener(l) => VlcHandle::TcpListener(l.try_clone().map_err(map_io_err)?),
        VlcHandle::UdpSocket(u) => VlcHandle::UdpSocket(u.try_clone().map_err(map_io_err)?),
    };
    Ok(VlcDescriptor::new(handle, true, old.binary, old.nonblock))
}

/// Duplicates `old` and sets `O_BINARY` on the resulting descriptor (mirroring `vlc_dup2`).
pub fn vlc_dup2(old: &VlcDescriptor) -> VlcResult<VlcDescriptor> {
    let mut cloned = vlc_dup(old)?;
    cloned.set_binary_mode(true);
    Ok(cloned)
}

/// Creates a unidirectional binary pipe (`[read_end, write_end]`) via `vlc_socketpair`.
pub fn vlc_pipe() -> VlcResult<[VlcDescriptor; 2]> {
    let [mut r, mut w] = vlc_socketpair(AF_LOCAL, SOCK_STREAM, 0, false)?;
    if let VlcHandle::LocalStream(ep) = &mut r.handle {
        ep.shutdown(SHUT_WR)?;
    }
    if let VlcHandle::LocalStream(ep) = &mut w.handle {
        ep.shutdown(SHUT_RD)?;
    }
    r.set_binary_mode(true);
    w.set_binary_mode(true);
    Ok([r, w])
}

/// Writes `buf` to `desc`, delegating to [`vlc_writev`].
pub fn vlc_write(desc: &mut VlcDescriptor, buf: &[u8]) -> VlcResult<usize> {
    let iov = [VlcIovec::new(buf)];
    vlc_writev(desc, &iov)
}

/// Vectored write to `desc` (handles `EPIPE` cleanly without raising `SIGPIPE`).
pub fn vlc_writev(desc: &mut VlcDescriptor, iov: &[VlcIovec<'_>]) -> VlcResult<usize> {
    match &mut desc.handle {
        VlcHandle::File(f) => {
            let slices: Vec<IoSlice<'_>> = iov.iter().map(|v| IoSlice::new(v.base)).collect();
            f.write_vectored(&slices).map_err(map_io_err)
        }
        VlcHandle::LocalStream(ep) => ep.write_vectored(iov, desc.nonblock),
        VlcHandle::TcpStream(s) => {
            let slices: Vec<IoSlice<'_>> = iov.iter().map(|v| IoSlice::new(v.base)).collect();
            s.write_vectored(&slices).map_err(map_io_err)
        }
        VlcHandle::UdpSocket(u) => {
            let mut total = 0usize;
            for slice in iov {
                total += u.send(slice.base).map_err(map_io_err)?;
            }
            Ok(total)
        }
        VlcHandle::TcpListener(_) => Err(VlcError::InvalidArg(
            "cannot write to listening socket".into(),
        )),
    }
}

/// Creates a socket configured with `FD_CLOEXEC` and optional non-blocking mode.
pub fn vlc_socket(
    pf: i32,
    sock_type: i32,
    _proto: i32,
    nonblock: bool,
) -> VlcResult<VlcDescriptor> {
    match (pf, sock_type) {
        (AF_LOCAL, SOCK_STREAM | SOCK_DGRAM) => {
            let (ep, _peer) = LocalEndpoint::new_pair();
            let mut desc = VlcDescriptor::new(VlcHandle::LocalStream(ep), true, true, nonblock);
            desc.socket_setup(nonblock)?;
            Ok(desc)
        }
        (AF_INET, SOCK_DGRAM) => {
            let sock = UdpSocket::bind("127.0.0.1:0").map_err(map_io_err)?;
            let mut desc = VlcDescriptor::new(VlcHandle::UdpSocket(sock), true, true, nonblock);
            desc.socket_setup(nonblock)?;
            Ok(desc)
        }
        (AF_INET6, SOCK_DGRAM) => {
            let sock = UdpSocket::bind("[::1]:0").map_err(map_io_err)?;
            let mut desc = VlcDescriptor::new(VlcHandle::UdpSocket(sock), true, true, nonblock);
            desc.socket_setup(nonblock)?;
            Ok(desc)
        }
        (AF_INET, SOCK_STREAM) => {
            let listener = TcpListener::bind("127.0.0.1:0").map_err(map_io_err)?;
            let mut desc =
                VlcDescriptor::new(VlcHandle::TcpListener(listener), true, true, nonblock);
            desc.socket_setup(nonblock)?;
            Ok(desc)
        }
        (AF_INET6, SOCK_STREAM) => {
            let listener = TcpListener::bind("[::1]:0").map_err(map_io_err)?;
            let mut desc =
                VlcDescriptor::new(VlcHandle::TcpListener(listener), true, true, nonblock);
            desc.socket_setup(nonblock)?;
            Ok(desc)
        }
        _ => Err(VlcError::Unsupported(format!(
            "unsupported socket family/type ({pf}, {sock_type})"
        ))),
    }
}

/// Creates a connected pair of local sockets with `FD_CLOEXEC` and optional non-blocking mode.
pub fn vlc_socketpair(
    pf: i32,
    sock_type: i32,
    _proto: i32,
    nonblock: bool,
) -> VlcResult<[VlcDescriptor; 2]> {
    if pf != AF_LOCAL || (sock_type != SOCK_STREAM && sock_type != SOCK_DGRAM) {
        return Err(VlcError::Unsupported(format!(
            "vlc_socketpair unsupported for ({pf}, {sock_type})"
        )));
    }
    let (a, b) = LocalEndpoint::new_pair();
    let mut da = VlcDescriptor::new(VlcHandle::LocalStream(a), true, true, nonblock);
    let mut db = VlcDescriptor::new(VlcHandle::LocalStream(b), true, true, nonblock);
    da.socket_setup(nonblock)?;
    db.socket_setup(nonblock)?;
    Ok([da, db])
}

/// Accepts an incoming connection on `listener`, retrying on `EINTR` and setting `FD_CLOEXEC`.
pub fn vlc_accept(
    listener: &VlcDescriptor,
    nonblock: bool,
) -> VlcResult<(VlcDescriptor, SocketAddr)> {
    let l = match &listener.handle {
        VlcHandle::TcpListener(l) => l,
        _ => {
            return Err(VlcError::InvalidArg(
                "vlc_accept requires a listening TCP descriptor".into(),
            ));
        }
    };

    loop {
        match l.accept() {
            Ok((stream, addr)) => {
                let mut desc =
                    VlcDescriptor::new(VlcHandle::TcpStream(stream), true, true, nonblock);
                desc.socket_setup(nonblock)?;
                return Ok((desc, addr));
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(map_io_err(err)),
        }
    }
}

/// Sends bytes on a connected socket descriptor.
pub fn vlc_send(desc: &mut VlcDescriptor, buf: &[u8], flags: i32) -> VlcResult<usize> {
    let nonblock = desc.nonblock || (flags & MSG_DONTWAIT) != 0;
    match &mut desc.handle {
        VlcHandle::LocalStream(ep) => ep.write(buf, nonblock),
        VlcHandle::TcpStream(s) => s.write(buf).map_err(map_io_err),
        VlcHandle::UdpSocket(u) => u.send(buf).map_err(map_io_err),
        VlcHandle::File(_) | VlcHandle::TcpListener(_) => {
            Err(VlcError::InvalidArg("descriptor is not a connected socket".into()))
        }
    }
}

/// Sends bytes to a specific destination address on a datagram/socket descriptor.
pub fn vlc_sendto(
    desc: &mut VlcDescriptor,
    buf: &[u8],
    flags: i32,
    dst: SocketAddr,
) -> VlcResult<usize> {
    match &mut desc.handle {
        VlcHandle::UdpSocket(u) => u.send_to(buf, dst).map_err(map_io_err),
        VlcHandle::TcpStream(_) | VlcHandle::LocalStream(_) => vlc_send(desc, buf, flags),
        VlcHandle::File(_) | VlcHandle::TcpListener(_) => {
            Err(VlcError::InvalidArg("descriptor is not a socket".into()))
        }
    }
}

/// Sends a vectored message on a socket descriptor (`vlc_sendmsg`).
pub fn vlc_sendmsg(
    desc: &mut VlcDescriptor,
    msg: &VlcMsgHdr<'_>,
    flags: i32,
) -> VlcResult<usize> {
    if let Some(dst) = msg.name {
        let mut combined = Vec::new();
        for vec_part in msg.iov {
            combined.extend_from_slice(vec_part.base);
        }
        return vlc_sendto(desc, &combined, flags, dst);
    }

    let nonblock = desc.nonblock || (flags & MSG_DONTWAIT) != 0;
    match &mut desc.handle {
        VlcHandle::LocalStream(ep) => ep.write_vectored(msg.iov, nonblock),
        VlcHandle::TcpStream(s) => {
            let slices: Vec<IoSlice<'_>> = msg.iov.iter().map(|v| IoSlice::new(v.base)).collect();
            s.write_vectored(&slices).map_err(map_io_err)
        }
        VlcHandle::UdpSocket(u) => {
            let mut combined = Vec::new();
            for vec_part in msg.iov {
                combined.extend_from_slice(vec_part.base);
            }
            u.send(&combined).map_err(map_io_err)
        }
        VlcHandle::File(_) | VlcHandle::TcpListener(_) => {
            Err(VlcError::InvalidArg("descriptor is not a socket".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "vlc_os2_fs_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn test_open_write_stat_rename_unlink_dir_lifecycle() {
        let base = temp_test_dir("lifecycle");
        let base_str = base.to_string_lossy().into_owned();
        vlc_mkdir(&base_str, 0o755).expect("mkdir");

        let file_a = base.join("alpha.bin");
        let file_b = base.join("beta.bin");
        let file_a_str = file_a.to_string_lossy().into_owned();
        let file_b_str = file_b.to_string_lossy().into_owned();

        let mut fd = vlc_open(&file_a_str, O_RDWR | O_CREAT | O_TRUNC | O_BINARY, 0o644)
            .expect("open create");
        assert!(fd.cloexec);
        assert!(fd.binary);
        let written = vlc_write(&mut fd, b"OS2-VLC").expect("write");
        assert_eq!(written, 7);
        vlc_close(fd);

        let st = vlc_stat(&file_a_str).expect("stat");
        assert!(st.is_file);
        assert!(!st.is_dir);
        assert_eq!(st.size, 7);
        assert_eq!(st.mode & S_IFMT, S_IFREG);

        vlc_rename(&file_a_str, &file_b_str).expect("rename");
        assert!(vlc_lstat(&file_a_str).is_err());
        assert_eq!(vlc_lstat(&file_b_str).expect("lstat").size, 7);

        let mut dir = vlc_opendir(&base_str).expect("opendir");
        let first = vlc_readdir(&mut dir).expect("readdir").expect("entry");
        assert_eq!(first, "beta.bin");
        assert!(vlc_readdir(&mut dir).expect("readdir end").is_none());
        vlc_rewinddir(&mut dir).expect("rewinddir");
        let rewound = vlc_readdir(&mut dir).expect("readdir after rewind").expect("entry");
        assert_eq!(rewound, "beta.bin");
        vlc_closedir(dir);

        vlc_unlink(&file_b_str).expect("unlink");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_pipe_dup2_and_epipe_semantics() {
        let mut table = VlcFsTable::new();
        let [rfd, wfd] = table.vlc_pipe().expect("pipe");
        assert!(table.get(rfd).expect("rfd").cloexec);
        assert!(table.get(rfd).expect("rfd").binary);
        assert!(table.get(wfd).expect("wfd").binary);

        // Pipe read end must reject writes (SHUT_WR) and write end must return EOF on read (SHUT_RD).
        assert!(table.vlc_write(rfd, b"fail").is_err());
        let mut tmp = [0u8; 4];
        assert_eq!(table.vlc_read(wfd, &mut tmp).expect("read shut_rd"), 0);

        let dup_wfd = table.vlc_dup2(wfd, 42).expect("dup2");
        assert_eq!(dup_wfd, 42);
        let iov = [VlcIovec::new(b"hello "), VlcIovec::new(b"world")];
        assert_eq!(table.vlc_writev(dup_wfd, &iov).expect("writev"), 11);

        let mut out = [0u8; 16];
        let n = table.vlc_read(rfd, &mut out).expect("read");
        assert_eq!(&out[..n], b"hello world");

        // Close both writers -> reader observes EOF (0 bytes).
        table.vlc_close(wfd).expect("close wfd");
        table.vlc_close(dup_wfd).expect("close dup_wfd");
        assert_eq!(table.vlc_read(rfd, &mut out).expect("eof"), 0);

        // Close reader on a fresh pipe -> writer observes broken pipe (EPIPE).
        let [r2, w2] = table.vlc_pipe().expect("pipe2");
        table.vlc_close(r2).expect("close r2");
        assert!(table.vlc_write(w2, b"x").is_err());
        table.vlc_close(w2).expect("close w2");
    }

    #[test]
    fn test_socketpair_send_sendmsg_and_unsupported_syscalls() {
        let [mut a, mut b] = vlc_socketpair(AF_LOCAL, SOCK_STREAM, 0, true).expect("socketpair");
        assert!(a.cloexec);
        assert!(a.nonblock);

        // Non-blocking read on empty socketpair fails cleanly instead of blocking.
        let mut buf = [0u8; 32];
        assert!(b.read(&mut buf).is_err());

        let iov = [VlcIovec::new(b"ping-"), VlcIovec::new(b"pong")];
        let hdr = VlcMsgHdr::new(None, &iov);
        assert_eq!(vlc_sendmsg(&mut a, &hdr, 0).expect("sendmsg"), 9);
        assert_eq!(b.read(&mut buf).expect("recv"), 9);
        assert_eq!(&buf[..9], b"ping-pong");

        assert_eq!(vlc_send(&mut b, b"ack", 0).expect("send"), 3);
        assert_eq!(a.read(&mut buf).expect("recv ack"), 3);
        assert_eq!(&buf[..3], b"ack");

        assert!(matches!(
            vlc_openat(0, "foo", O_RDONLY, 0),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(vlc_memfd(), Err(VlcError::Unsupported(_))));
        assert!(!vlc_getcwd().expect("getcwd").is_empty());
    }
}
