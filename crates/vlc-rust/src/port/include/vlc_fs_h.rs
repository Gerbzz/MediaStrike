//! Pure-Rust port of `videolan/vlc` `include/vlc_fs.h` — File system helpers.
//!
//! Upstream source: `include/vlc_fs.h`
//! Copyright © 2006-2010 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), matching the upstream VLC license provenance.
//!
//! # Semantics
//! - File paths use Rust UTF-8 `&str` / `Path` (converted to UTF-16 by `std` on
//!   Windows, matching VLC's UTF-8 path contract).
//! - File handles opened via `std::fs::File` / `OpenOptions` automatically set
//!   the close-on-exec (`FD_CLOEXEC` / non-inheritable handle) property on
//!   supported platforms.
//! - Writing functions never emit `SIGPIPE` on broken pipes; broken pipes are
//!   reported cleanly as `VlcError::Io`.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, IoSlice, Read, Seek, SeekFrom, Write};
use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

use crate::prelude::*;

static UNIQUE_COUNTER: AtomicU64 = AtomicU64::new(1);

fn io_err(err: io::Error) -> VlcError {
    match err.kind() {
        io::ErrorKind::NotFound => VlcError::NotFound(err.to_string()),
        io::ErrorKind::InvalidInput => VlcError::InvalidArg(err.to_string()),
        io::ErrorKind::TimedOut => VlcError::Timeout,
        io::ErrorKind::UnexpectedEof => VlcError::Eof,
        _ => VlcError::Io(err.to_string()),
    }
}

fn path_str_lossy(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Portable open flags mirroring POSIX `open()` flags used with `vlc_open` / `vlc_openat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcOpenFlags(u32);

impl VlcOpenFlags {
    pub const RDONLY: Self = Self(0x0000);
    pub const WRONLY: Self = Self(0x0001);
    pub const RDWR: Self = Self(0x0002);
    pub const ACCMODE: Self = Self(0x0003);
    pub const CREAT: Self = Self(0x0040);
    pub const EXCL: Self = Self(0x0080);
    pub const TRUNC: Self = Self(0x0200);
    pub const APPEND: Self = Self(0x0400);
    pub const CLOEXEC: Self = Self(0x0008_0000);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    fn to_open_options(self, mode: Option<u32>) -> VlcResult<OpenOptions> {
        let mut opts = OpenOptions::new();
        match self.0 & Self::ACCMODE.0 {
            0 => {
                opts.read(true);
            }
            1 => {
                opts.write(true);
            }
            2 => {
                opts.read(true);
                opts.write(true);
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "invalid open access mode bits".to_string(),
                ));
            }
        }

        if self.contains(Self::APPEND) {
            opts.append(true);
        }
        if self.contains(Self::TRUNC) {
            opts.truncate(true);
        }
        if self.contains(Self::CREAT) {
            if self.contains(Self::EXCL) {
                opts.create_new(true);
            } else {
                opts.create(true);
            }
        }

        #[cfg(unix)]
        if let Some(m) = mode {
            opts.mode(m);
        }
        #[cfg(not(unix))]
        let _ = mode;

        Ok(opts)
    }
}

impl BitOr for VlcOpenFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcOpenFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcOpenFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Opens a system file handle (`vlc_open`).
///
/// The returned `std::fs::File` has close-on-exec semantics preset on POSIX
/// and supports UTF-8 paths on Windows.
pub fn vlc_open(
    filename: impl AsRef<Path>,
    flags: VlcOpenFlags,
    mode: Option<u32>,
) -> VlcResult<File> {
    let opts = flags.to_open_options(mode)?;
    opts.open(filename.as_ref()).map_err(io_err)
}

/// Opens a system file handle relative to an existing directory path (`vlc_openat`).
///
/// Matches POSIX `openat()` path resolution: if `filename` is relative it is
/// resolved against `dir`; if `filename` is absolute `dir` is ignored.
pub fn vlc_openat(
    dir: impl AsRef<Path>,
    filename: impl AsRef<Path>,
    flags: VlcOpenFlags,
    mode: Option<u32>,
) -> VlcResult<File> {
    let target = dir.as_ref().join(filename.as_ref());
    vlc_open(target, flags, mode)
}

/// Creates a unique temporary file from a template ending in `"XXXXXX"` (`vlc_mkstemp`).
///
/// On success, the trailing `"XXXXXX"` in `template` is replaced with the
/// generated unique suffix and the newly created read/write `File` is returned.
pub fn vlc_mkstemp(template: &mut String) -> VlcResult<File> {
    const SUFFIX: &str = "XXXXXX";
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

    if !template.ends_with(SUFFIX) {
        return Err(VlcError::InvalidArg(
            "vlc_mkstemp template must end with 'XXXXXX'".to_string(),
        ));
    }

    let prefix_len = template.len() - SUFFIX.len();
    let prefix = template[..prefix_len].to_string();
    let pid = u64::from(std::process::id());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);

    for attempt in 0..128u64 {
        let seq = UNIQUE_COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        let mut seed = nanos ^ pid.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ attempt;
        let mut suffix = String::with_capacity(6);
        for _ in 0..6 {
            let idx = (seed % (ALPHABET.len() as u64)) as usize;
            suffix.push(ALPHABET[idx] as char);
            seed /= ALPHABET.len() as u64;
            seed ^= seed.rotate_right(7).wrapping_add(0x517c_c1b7_2722_0a95);
        }

        let candidate = format!("{prefix}{suffix}");
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                template.truncate(prefix_len);
                template.push_str(&suffix);
                return Ok(file);
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(io_err(err)),
        }
    }

    Err(VlcError::Io(
        "vlc_mkstemp exhausted unique candidate attempts".to_string(),
    ))
}

/// Duplicates a file handle (`vlc_dup`).
///
/// The duplicated handle shares the underlying open file description and
/// preserves close-on-exec semantics.
pub fn vlc_dup(oldfd: &File) -> VlcResult<File> {
    oldfd.try_clone().map_err(io_err)
}

/// Replaces `newfd` with a duplicate of `oldfd` (`vlc_dup2`).
pub fn vlc_dup2(oldfd: &File, newfd: &mut File) -> VlcResult<()> {
    *newfd = oldfd.try_clone().map_err(io_err)?;
    Ok(())
}

#[derive(Debug)]
struct PipeInner {
    buf: VecDeque<u8>,
    readers: usize,
    writers: usize,
}

#[derive(Debug)]
struct PipeShared {
    inner: Mutex<PipeInner>,
    readable: Condvar,
}

/// Read end of an in-process safe pipe created by [`vlc_pipe`].
#[derive(Debug)]
pub struct VlcPipeReader {
    shared: Arc<PipeShared>,
}

/// Write end of an in-process safe pipe created by [`vlc_pipe`].
#[derive(Debug)]
pub struct VlcPipeWriter {
    shared: Arc<PipeShared>,
}

impl VlcPipeReader {
    /// Duplicates the read end of the pipe.
    pub fn try_clone(&self) -> VlcResult<Self> {
        let mut guard = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("pipe mutex poisoned".to_string()))?;
        guard.readers = guard.readers.saturating_add(1);
        Ok(Self {
            shared: Arc::clone(&self.shared),
        })
    }
}

impl VlcPipeWriter {
    /// Duplicates the write end of the pipe.
    pub fn try_clone(&self) -> VlcResult<Self> {
        let mut guard = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("pipe mutex poisoned".to_string()))?;
        guard.writers = guard.writers.saturating_add(1);
        Ok(Self {
            shared: Arc::clone(&self.shared),
        })
    }
}

impl Read for VlcPipeReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut guard = self
            .shared
            .inner
            .lock()
            .map_err(|_| io::Error::other("pipe mutex poisoned"))?;
        loop {
            if !guard.buf.is_empty() {
                let mut n = 0;
                while n < out.len() {
                    if let Some(byte) = guard.buf.pop_front() {
                        out[n] = byte;
                        n += 1;
                    } else {
                        break;
                    }
                }
                return Ok(n);
            }
            if guard.writers == 0 {
                return Ok(0);
            }
            guard = self
                .shared
                .readable
                .wait(guard)
                .map_err(|_| io::Error::other("pipe mutex poisoned"))?;
        }
    }
}

impl Write for VlcPipeWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .shared
            .inner
            .lock()
            .map_err(|_| io::Error::other("pipe mutex poisoned"))?;
        if guard.readers == 0 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "pipe has no active readers",
            ));
        }
        guard.buf.extend(data);
        self.shared.readable.notify_all();
        Ok(data.len())
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        let mut guard = self
            .shared
            .inner
            .lock()
            .map_err(|_| io::Error::other("pipe mutex poisoned"))?;
        if guard.readers == 0 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "pipe has no active readers",
            ));
        }
        let mut total = 0usize;
        for slice in bufs {
            guard.buf.extend(slice.as_ref());
            total += slice.len();
        }
        if total > 0 {
            self.shared.readable.notify_all();
        }
        Ok(total)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for VlcPipeReader {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.shared.inner.lock() {
            guard.readers = guard.readers.saturating_sub(1);
        }
    }
}

impl Drop for VlcPipeWriter {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.shared.inner.lock() {
            guard.writers = guard.writers.saturating_sub(1);
            self.shared.readable.notify_all();
        }
    }
}

/// Creates a unidirectional pipe (`vlc_pipe`).
///
/// The returned reader and writer never emit `SIGPIPE` on broken pipe.
pub fn vlc_pipe() -> VlcResult<(VlcPipeReader, VlcPipeWriter)> {
    let shared = Arc::new(PipeShared {
        inner: Mutex::new(PipeInner {
            buf: VecDeque::new(),
            readers: 1,
            writers: 1,
        }),
        readable: Condvar::new(),
    });
    Ok((
        VlcPipeReader {
            shared: Arc::clone(&shared),
        },
        VlcPipeWriter { shared },
    ))
}

#[derive(Debug)]
struct AutoUnlinkPath(PathBuf);

impl Drop for AutoUnlinkPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Anonymous temporary file handle (`vlc_memfd`).
///
/// Storage is reclaimed automatically once all cloned handles referencing the
/// underlying temporary file are dropped.
#[derive(Debug)]
pub struct VlcMemFd {
    file: File,
    backing: Arc<AutoUnlinkPath>,
}

impl VlcMemFd {
    /// Duplicates this anonymous file handle while sharing reclamation lifetime.
    pub fn try_clone(&self) -> VlcResult<Self> {
        let file = self.file.try_clone().map_err(io_err)?;
        Ok(Self {
            file,
            backing: Arc::clone(&self.backing),
        })
    }

    /// Returns a shared reference to the underlying `std::fs::File`.
    pub fn as_file(&self) -> &File {
        &self.file
    }

    /// Returns a mutable reference to the underlying `std::fs::File`.
    pub fn as_file_mut(&mut self) -> &mut File {
        &mut self.file
    }

    /// Queries metadata via `fstat`-equivalent semantics.
    pub fn stat(&self) -> VlcResult<VlcStat> {
        vlc_fstat(&self.file)
    }
}

impl Read for VlcMemFd {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

impl Write for VlcMemFd {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.file.write_vectored(bufs)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Seek for VlcMemFd {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.file.seek(pos)
    }
}

/// Creates an anonymous temporary regular file (`vlc_memfd`).
///
/// The file is initially empty and is removed when all handles referencing it
/// are dropped.
pub fn vlc_memfd() -> VlcResult<VlcMemFd> {
    let mut template = std::env::temp_dir()
        .join("vlc_memfd_XXXXXX")
        .to_string_lossy()
        .into_owned();
    let file = vlc_mkstemp(&mut template)?;
    Ok(VlcMemFd {
        file,
        backing: Arc::new(AutoUnlinkPath(PathBuf::from(template))),
    })
}

/// Writes data to a writer without emitting `SIGPIPE` (`vlc_write`).
///
/// Retries transparently on `ErrorKind::Interrupted` (`EINTR`).
pub fn vlc_write(writer: &mut impl Write, buf: &[u8]) -> VlcResult<usize> {
    loop {
        match writer.write(buf) {
            Ok(n) => return Ok(n),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(io_err(err)),
        }
    }
}

/// Writes data from scatter/gather byte slices without emitting `SIGPIPE` (`vlc_writev`).
///
/// Retries transparently on `ErrorKind::Interrupted` (`EINTR`) and advances across
/// remaining slices on platforms/writers whose `write_vectored` writes a single buffer
/// per call (such as `std::fs::File` on Windows).
pub fn vlc_writev(writer: &mut impl Write, iovs: &[&[u8]]) -> VlcResult<usize> {
    let mut rem: Vec<&[u8]> = iovs.iter().copied().filter(|s| !s.is_empty()).collect();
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

/// Closes a file handle (`vlc_close`).
///
/// Consumes the `File` so the underlying OS handle is always closed when the
/// function returns.
pub fn vlc_close(file: File) -> VlcResult<()> {
    drop(file);
    Ok(())
}

/// File node category returned by [`vlc_stat`], [`vlc_lstat`], and [`vlc_fstat`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcFileType {
    Regular,
    Directory,
    Symlink,
    Other,
}

/// Cross-platform file metadata snapshot (`struct stat` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcStat {
    pub file_type: VlcFileType,
    pub size: u64,
    pub readonly: bool,
    pub modified: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub unix_mode: Option<u32>,
}

impl VlcStat {
    pub fn from_metadata(meta: &Metadata) -> Self {
        let ft = meta.file_type();
        let file_type = if ft.is_symlink() {
            VlcFileType::Symlink
        } else if ft.is_dir() {
            VlcFileType::Directory
        } else if ft.is_file() {
            VlcFileType::Regular
        } else {
            VlcFileType::Other
        };

        #[cfg(unix)]
        let unix_mode = Some(meta.permissions().mode());
        #[cfg(not(unix))]
        let unix_mode = None;

        Self {
            file_type,
            size: meta.len(),
            readonly: meta.permissions().readonly(),
            modified: meta.modified().ok(),
            accessed: meta.accessed().ok(),
            created: meta.created().ok(),
            unix_mode,
        }
    }

    pub const fn is_file(&self) -> bool {
        matches!(self.file_type, VlcFileType::Regular)
    }

    pub const fn is_dir(&self) -> bool {
        matches!(self.file_type, VlcFileType::Directory)
    }

    pub const fn is_symlink(&self) -> bool {
        matches!(self.file_type, VlcFileType::Symlink)
    }
}

/// Queries file/inode metadata following symlinks (`vlc_stat`).
pub fn vlc_stat(filename: impl AsRef<Path>) -> VlcResult<VlcStat> {
    let meta = fs::metadata(filename.as_ref()).map_err(io_err)?;
    Ok(VlcStat::from_metadata(&meta))
}

/// Queries file/inode metadata without following symlinks (`vlc_lstat`).
pub fn vlc_lstat(filename: impl AsRef<Path>) -> VlcResult<VlcStat> {
    let meta = fs::symlink_metadata(filename.as_ref()).map_err(io_err)?;
    Ok(VlcStat::from_metadata(&meta))
}

/// Queries file/inode metadata from an already-open file handle (`fstat`).
pub fn vlc_fstat(file: &File) -> VlcResult<VlcStat> {
    let meta = file.metadata().map_err(io_err)?;
    Ok(VlcStat::from_metadata(&meta))
}

/// Removes a file (`vlc_unlink`).
pub fn vlc_unlink(filename: impl AsRef<Path>) -> VlcResult<()> {
    fs::remove_file(filename.as_ref()).map_err(io_err)
}

/// Moves/renames a file atomically within a filesystem (`vlc_rename`).
pub fn vlc_rename(oldpath: impl AsRef<Path>, newpath: impl AsRef<Path>) -> VlcResult<()> {
    fs::rename(oldpath.as_ref(), newpath.as_ref()).map_err(io_err)
}

/// Opens a file using a C `fopen()` mode string (`vlc_fopen`).
///
/// Supports `"r"`, `"w"`, `"a"`, `"r+"`, `"w+"`, `"a+"`, optional `'b'`, `'t'`,
/// `'e'` (close-on-exec, always enabled), and C11 `'x'` (exclusive create with
/// `'w'` / `'w+'`).
pub fn vlc_fopen(filename: impl AsRef<Path>, mode: &str) -> VlcResult<File> {
    let mut chars = mode.chars();
    let Some(base) = chars.next() else {
        return Err(VlcError::InvalidArg("empty fopen mode".to_string()));
    };

    if !matches!(base, 'r' | 'w' | 'a') {
        return Err(VlcError::InvalidArg(format!(
            "invalid fopen base mode '{base}'"
        )));
    }

    let mut plus = false;
    let mut excl = false;
    for ch in chars {
        match ch {
            '+' if !plus => plus = true,
            'x' if !excl && base == 'w' => excl = true,
            'b' | 't' | 'e' => {}
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid fopen mode string '{mode}'"
                )));
            }
        }
    }

    let mut opts = OpenOptions::new();
    match (base, plus, excl) {
        ('r', false, false) => {
            opts.read(true);
        }
        ('r', true, false) => {
            opts.read(true).write(true);
        }
        ('w', false, false) => {
            opts.write(true).create(true).truncate(true);
        }
        ('w', true, false) => {
            opts.read(true).write(true).create(true).truncate(true);
        }
        ('w', false, true) => {
            opts.write(true).create_new(true);
        }
        ('w', true, true) => {
            opts.read(true).write(true).create_new(true);
        }
        ('a', false, false) => {
            opts.write(true).create(true).append(true);
        }
        ('a', true, false) => {
            opts.read(true).write(true).create(true).append(true);
        }
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "unsupported fopen mode '{mode}'"
            )));
        }
    }

    opts.open(filename.as_ref()).map_err(io_err)
}

/// Directory handle (`vlc_DIR`) iterating UTF-8 directory entry names.
#[derive(Debug)]
pub struct VlcDir {
    path: PathBuf,
    entries: Vec<String>,
    cursor: usize,
}

impl VlcDir {
    fn read_entries(path: &Path) -> VlcResult<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(path).map_err(io_err)? {
            let entry = entry.map_err(io_err)?;
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        Ok(names)
    }

    /// Returns the directory path associated with this handle.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Opens a directory handle (`vlc_opendir`).
pub fn vlc_opendir(dirname: impl AsRef<Path>) -> VlcResult<VlcDir> {
    let path = dirname.as_ref().to_path_buf();
    let entries = VlcDir::read_entries(&path)?;
    Ok(VlcDir {
        path,
        entries,
        cursor: 0,
    })
}

/// Reads the next UTF-8 entry name from an open directory handle (`vlc_readdir`).
///
/// Returns `None` once all entries have been consumed.
pub fn vlc_readdir(dir: &mut VlcDir) -> Option<&str> {
    let item = dir.entries.get(dir.cursor)?;
    dir.cursor += 1;
    Some(item.as_str())
}

/// Loads, filters, and optionally sorts remaining/all directory entries (`vlc_loaddir`).
pub fn vlc_loaddir(
    dir: &mut VlcDir,
    select: Option<&dyn Fn(&str) -> bool>,
    compar: Option<&dyn Fn(&str, &str) -> Ordering>,
) -> VlcResult<Vec<String>> {
    let mut out = Vec::new();
    while let Some(name) = vlc_readdir(dir) {
        if let Some(pred) = select {
            if !pred(name) {
                continue;
            }
        }
        out.push(name.to_string());
    }
    if let Some(cmp) = compar {
        out.sort_by(|a, b| cmp(a.as_str(), b.as_str()));
    }
    Ok(out)
}

/// Opens `dirname`, filters/sorts its entries, and closes the handle (`vlc_scandir`).
pub fn vlc_scandir(
    dirname: impl AsRef<Path>,
    select: Option<&dyn Fn(&str) -> bool>,
    compar: Option<&dyn Fn(&str, &str) -> Ordering>,
) -> VlcResult<Vec<String>> {
    let mut dir = vlc_opendir(dirname)?;
    let result = vlc_loaddir(&mut dir, select, compar);
    vlc_closedir(dir);
    result
}

/// Closes a directory handle (`vlc_closedir`).
pub fn vlc_closedir(dir: VlcDir) {
    drop(dir);
}

/// Rewinds an open directory handle back to the beginning (`vlc_rewinddir`).
pub fn vlc_rewinddir(dir: &mut VlcDir) {
    if let Ok(entries) = VlcDir::read_entries(&dir.path) {
        dir.entries = entries;
    }
    dir.cursor = 0;
}

/// Standard lexicographical entry comparator analogous to `alphasort` for [`vlc_scandir`].
pub fn vlc_alphasort(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}

/// Creates a single directory (`vlc_mkdir`).
pub fn vlc_mkdir(dirname: impl AsRef<Path>, mode: u32) -> VlcResult<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(mode);
    #[cfg(not(unix))]
    let _ = mode;
    builder.create(dirname.as_ref()).map_err(io_err)
}

/// Creates a directory and any missing parent directories (`vlc_mkdir_parent`).
pub fn vlc_mkdir_parent(dirname: impl AsRef<Path>, mode: u32) -> VlcResult<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(mode);
    #[cfg(not(unix))]
    let _ = mode;
    builder.create(dirname.as_ref()).map_err(io_err)
}

/// Returns the current working directory (`vlc_getcwd`).
pub fn vlc_getcwd() -> VlcResult<PathBuf> {
    std::env::current_dir().map_err(io_err)
}

/// Returns the current working directory as a UTF-8 `String`.
pub fn vlc_getcwd_utf8() -> VlcResult<String> {
    vlc_getcwd().map(|p| path_str_lossy(&p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(label: &str) -> PathBuf {
        let seq = UNIQUE_COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vlc_fs_h_test_{}_{}_{}",
            label,
            std::process::id(),
            seq
        ));
        vlc_mkdir_parent(&dir, 0o755).expect("create test temp dir");
        dir
    }

    #[test]
    fn open_writev_stat_rename_unlink_roundtrip() {
        let dir = test_temp_dir("roundtrip");
        let file_path = dir.join("sample.bin");
        let renamed_path = dir.join("renamed.bin");

        let mut f = vlc_openat(
            &dir,
            "sample.bin",
            VlcOpenFlags::RDWR | VlcOpenFlags::CREAT | VlcOpenFlags::TRUNC,
            Some(0o644),
        )
        .expect("vlc_openat");

        let written = vlc_writev(&mut f, &[b"hello ", b"vlc_fs"]).expect("vlc_writev");
        assert_eq!(written, 12);
        f.seek(SeekFrom::Start(0)).expect("seek");
        let mut content = Vec::new();
        f.read_to_end(&mut content).expect("read_to_end");
        assert_eq!(content, b"hello vlc_fs");
        let st = vlc_fstat(&f).expect("vlc_fstat");
        assert!(st.is_file());
        assert_eq!(st.size, 12);
        vlc_close(f).expect("vlc_close");

        let st_path = vlc_stat(&file_path).expect("vlc_stat");
        let lst_path = vlc_lstat(&file_path).expect("vlc_lstat");
        assert_eq!(st_path.size, 12);
        assert_eq!(lst_path.file_type, VlcFileType::Regular);

        vlc_rename(&file_path, &renamed_path).expect("vlc_rename");
        assert!(vlc_stat(&file_path).is_err());
        assert_eq!(vlc_stat(&renamed_path).expect("renamed stat").size, 12);

        vlc_unlink(&renamed_path).expect("vlc_unlink");
        assert!(vlc_stat(&renamed_path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fopen_modes_and_validation() {
        let dir = test_temp_dir("fopen");
        let path = dir.join("mode_test.txt");

        let mut wf = vlc_fopen(&path, "wbx").expect("wbx create");
        assert_eq!(vlc_write(&mut wf, b"abc").expect("write"), 3);
        drop(wf);

        // Exclusive create must fail now that the file exists.
        assert!(vlc_fopen(&path, "wx").is_err());

        let mut af = vlc_fopen(&path, "ae").expect("ae append");
        assert_eq!(vlc_write(&mut af, b"def").expect("append"), 3);
        drop(af);

        let mut rf = vlc_fopen(&path, "rb").expect("rb read");
        let mut buf = String::new();
        rf.read_to_string(&mut buf).expect("read_to_string");
        assert_eq!(buf, "abcdef");

        assert!(vlc_fopen(&path, "").is_err());
        assert!(vlc_fopen(&path, "rx").is_err());
        assert!(vlc_fopen(&path, "z").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mkstemp_and_memfd_lifecycle() {
        let dir = test_temp_dir("temp");
        let mut tmpl = dir.join("clip_XXXXXX").to_string_lossy().into_owned();
        let mut f = vlc_mkstemp(&mut tmpl).expect("vlc_mkstemp");
        assert!(!tmpl.ends_with("XXXXXX"));
        assert_eq!(vlc_write(&mut f, b"data").expect("write"), 4);
        drop(f);
        assert!(vlc_stat(&tmpl).is_ok());

        let mut mem = vlc_memfd().expect("vlc_memfd");
        let backing_path = mem.backing.0.clone();
        assert_eq!(vlc_write(&mut mem, b"memfd").expect("write memfd"), 5);
        mem.seek(SeekFrom::Start(0)).expect("seek");
        let mut dup = mem.try_clone().expect("clone memfd");
        let mut out = Vec::new();
        dup.read_to_end(&mut out).expect("read memfd");
        assert_eq!(out, b"memfd");

        drop(mem);
        assert!(vlc_stat(&backing_path).is_ok());
        drop(dup);
        assert!(vlc_stat(&backing_path).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pipe_transfer_eof_and_broken_pipe() {
        let (mut r, mut w) = vlc_pipe().expect("vlc_pipe");
        assert_eq!(vlc_write(&mut w, b"stream").expect("pipe write"), 6);
        drop(w);

        let mut buf = [0u8; 16];
        let n1 = r.read(&mut buf).expect("pipe read");
        assert_eq!(&buf[..n1], b"stream");
        let n2 = r.read(&mut buf).expect("pipe eof");
        assert_eq!(n2, 0);

        let (r2, mut w2) = vlc_pipe().expect("vlc_pipe 2");
        drop(r2);
        let err = vlc_write(&mut w2, b"fail").expect_err("broken pipe");
        assert!(matches!(err, VlcError::Io(_)));
    }

    #[test]
    fn scandir_rewinddir_and_getcwd() {
        let dir = test_temp_dir("dir");
        vlc_mkdir(dir.join("sub_b"), 0o755).expect("mkdir sub_b");
        drop(vlc_fopen(dir.join("a.txt"), "w").expect("create a.txt"));
        drop(vlc_fopen(dir.join("c.log"), "w").expect("create c.log"));

        let mut handle = vlc_opendir(&dir).expect("vlc_opendir");
        let mut count = 0usize;
        while vlc_readdir(&mut handle).is_some() {
            count += 1;
        }
        assert_eq!(count, 3);
        assert!(vlc_readdir(&mut handle).is_none());

        vlc_rewinddir(&mut handle);
        let filtered = vlc_loaddir(
            &mut handle,
            Some(&|name| name.ends_with(".txt") || name.starts_with("sub")),
            Some(&vlc_alphasort),
        )
        .expect("vlc_loaddir");
        assert_eq!(filtered, vec!["a.txt", "sub_b"]);
        vlc_closedir(handle);

        let all_sorted = vlc_scandir(&dir, None, Some(&vlc_alphasort)).expect("vlc_scandir");
        assert_eq!(all_sorted, vec!["a.txt", "c.log", "sub_b"]);

        let cwd = vlc_getcwd().expect("vlc_getcwd");
        assert!(cwd.is_absolute());
        assert!(!vlc_getcwd_utf8().expect("vlc_getcwd_utf8").is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
