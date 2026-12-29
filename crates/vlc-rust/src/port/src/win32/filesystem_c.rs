//! Pure-Rust port of `videolan/vlc` `src/win32/filesystem.c` (Windows file system & socket helpers).
//!
//! Upstream provenance:
//! - File: `src/win32/filesystem.c` in `videolan/vlc`
//! - Copyright (C) 2005-2006 VLC authors and VideoLAN
//! - Copyright (C) 2005-2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{IoSlice, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Windows 10 RS3 NTDDI version constant (`NTDDI_WIN10_RS3`).
pub const NTDDI_WIN10_RS3: u32 = 0x0A00_0004;

/// Number of 100-nanosecond FILETIME ticks between 1601-01-01 and 1970-01-01.
pub const FILETIME_UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

/// Number of 100-nanosecond FILETIME ticks per second.
pub const FILETIME_TICKS_PER_SECOND: i64 = 10_000_000;

// POSIX / MSVCRT open flags mirrored from `vlc_open`.
pub const O_RDONLY: i32 = 0x0000;
pub const O_WRONLY: i32 = 0x0001;
pub const O_RDWR: i32 = 0x0002;
pub const O_APPEND: i32 = 0x0008;
pub const O_CREAT: i32 = 0x0100;
pub const O_TRUNC: i32 = 0x0200;
pub const O_EXCL: i32 = 0x0400;
pub const O_TEXT: i32 = 0x4000;
pub const O_BINARY: i32 = 0x8000;
pub const O_NOINHERIT: i32 = 0x0080;
pub const O_NONBLOCK: i32 = 0x0004_0000;

// Win32 CreateFile access/disposition/security constants mirrored from `vlc_open`.
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
pub const CREATE_NEW: u32 = 1;
pub const CREATE_ALWAYS: u32 = 2;
pub const OPEN_EXISTING: u32 = 3;
pub const TRUNCATE_EXISTING: u32 = 5;
pub const FILE_SHARE_READ: u32 = 0x0000_0001;
pub const FILE_SHARE_WRITE: u32 = 0x0000_0002;
pub const FILE_SHARE_DELETE: u32 = 0x0000_0004;
pub const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
pub const SECURITY_SQOS_PRESENT: u32 = 0x0010_0000;

// Win32 error codes mapped in `vlc_stat`.
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_PATH_NOT_FOUND: u32 = 3;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_SHARING_VIOLATION: u32 = 32;
pub const ERROR_INVALID_NAME: u32 = 123;

// Socket domain/type/protocol constants for `vlc_socket` / `vlc_socketpair`.
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 23;
pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;
pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;

/// Win32 `CreateFileW` parameter set computed from POSIX `open` flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WinOpenParams {
    pub normalized_flags: i32,
    pub dw_desired_access: u32,
    pub dw_share_mode: u32,
    pub dw_creation_disposition: u32,
    pub dw_flags_and_attributes: u32,
}

/// Win32 `FILETIME` 64-bit value split into low/high 32-bit words.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinFileTime {
    pub low_date_time: u32,
    pub high_date_time: u32,
}

impl WinFileTime {
    pub const fn from_u64(ticks: u64) -> Self {
        Self {
            low_date_time: (ticks & 0xFFFF_FFFF) as u32,
            high_date_time: (ticks >> 32) as u32,
        }
    }

    pub const fn as_u64(self) -> u64 {
        ((self.high_date_time as u64) << 32) | (self.low_date_time as u64)
    }
}

/// Cross-platform representation of `struct stat` fields populated by `vlc_stat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcStat {
    pub size: u64,
    pub is_dir: bool,
    pub is_file: bool,
    pub is_symlink: bool,
    pub readonly: bool,
    pub ctime: i64,
    pub atime: i64,
    pub mtime: i64,
}

/// Directory traversal state mirroring `struct vlc_DIR`.
#[derive(Debug, Clone)]
pub struct VlcDir {
    wildcard: Option<String>,
    entries: Vec<String>,
    cursor: usize,
    eol: bool,
    drive_mode: bool,
    drives: u32,
    initial_drives: u32,
    insert_dot_dot: bool,
    initial_insert_dot_dot: bool,
    current_entry: Option<String>,
}

/// In-memory async byte pipe backing `vlc_pipe` (mirrors `FILE_FLAG_OVERLAPPED` named pipes).
#[derive(Debug)]
struct PipeBuffer {
    buf: VecDeque<u8>,
    read_refs: usize,
    write_refs: usize,
    pipe_name: String,
}

#[derive(Debug)]
enum FdEntry {
    File {
        file: File,
        flags: i32,
    },
    PipeRead(Arc<Mutex<PipeBuffer>>),
    PipeWrite(Arc<Mutex<PipeBuffer>>),
    TcpStream {
        stream: TcpStream,
        nonblock: bool,
    },
    TcpListener {
        listener: TcpListener,
        nonblock: bool,
    },
    UdpSocket {
        socket: UdpSocket,
        nonblock: bool,
    },
}

struct FdTable {
    next_fd: i32,
    entries: HashMap<i32, Arc<Mutex<FdEntry>>>,
}

impl FdTable {
    fn new() -> Self {
        Self {
            next_fd: 3,
            entries: HashMap::new(),
        }
    }

    fn alloc(&mut self, entry: FdEntry) -> i32 {
        while self.entries.contains_key(&self.next_fd) || self.next_fd < 3 {
            self.next_fd = self.next_fd.saturating_add(1);
            if self.next_fd == i32::MAX {
                self.next_fd = 3;
            }
        }
        let fd = self.next_fd;
        self.next_fd = self.next_fd.saturating_add(1);
        self.entries.insert(fd, Arc::new(Mutex::new(entry)));
        fd
    }

    fn get(&self, fd: i32) -> VlcResult<Arc<Mutex<FdEntry>>> {
        self.entries
            .get(&fd)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg(format!("EBADF: invalid file descriptor {fd}")))
    }
}

static FD_TABLE: OnceLock<Mutex<FdTable>> = OnceLock::new();
static PIPE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn fd_table() -> &'static Mutex<FdTable> {
    FD_TABLE.get_or_init(|| Mutex::new(FdTable::new()))
}

/// Convert a UTF-8 path string to a NUL-terminated UTF-16 buffer (`widen_path` / `ToWide`).
///
/// Mirrors `widen_path()` in `src/win32/filesystem.c`: rejects paths containing
/// interior NUL bytes or empty strings with `ENOENT`/`InvalidArg`.
pub fn widen_path(path: &str) -> VlcResult<Vec<u16>> {
    if path.is_empty() {
        return Err(VlcError::NotFound("ENOENT: empty path".to_string()));
    }
    if path.contains('\0') {
        return Err(VlcError::InvalidArg(
            "EINVAL: path contains interior NUL byte".to_string(),
        ));
    }
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    Ok(wide)
}

/// Decode a UTF-16 buffer (stopping at the first NUL terminator) into a UTF-8 `String` (`FromWide`).
pub fn from_wide(wide: &[u16]) -> VlcResult<String> {
    let end = wide.iter().position(|&u| u == 0).unwrap_or(wide.len());
    String::from_utf16(&wide[..end])
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-16 sequence: {e}")))
}

/// Compute Win32 `CreateFileW` access/disposition/attribute parameters from POSIX `open` flags.
///
/// Mirrors lines 71–108 of `src/win32/filesystem.c`.
pub fn compute_open_params(mut flags: i32) -> WinOpenParams {
    flags |= O_NOINHERIT;
    if (flags & O_TEXT) == 0 {
        flags |= O_BINARY;
    }

    let dw_desired_access = if (flags & O_WRONLY) != 0 {
        GENERIC_WRITE
    } else if (flags & O_RDWR) != 0 {
        GENERIC_READ | GENERIC_WRITE
    } else {
        GENERIC_READ
    };

    let dw_creation_disposition = if (flags & O_CREAT) != 0 {
        if (flags & O_EXCL) != 0 {
            CREATE_NEW
        } else {
            CREATE_ALWAYS
        }
    } else if (flags & O_TRUNC) != 0 {
        TRUNCATE_EXISTING
    } else {
        OPEN_EXISTING
    };

    let dw_flags_and_attributes = SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;

    WinOpenParams {
        normalized_flags: flags,
        dw_desired_access,
        dw_share_mode: FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        dw_creation_disposition,
        dw_flags_and_attributes,
    }
}

/// Map a Win32 `GetLastError()` code to the corresponding `VlcError` (`vlc_stat`).
pub fn map_win32_error(err: u32) -> VlcError {
    match err {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_INVALID_NAME => {
            VlcError::NotFound(format!("ENOENT: Win32 error {err}"))
        }
        ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION => {
            VlcError::Io(format!("EACCES: Win32 error {err}"))
        }
        _ => VlcError::Io(format!("EIO: Win32 error {err}")),
    }
}

/// Convert a Win32 `FILETIME` to Unix epoch seconds (`filetime_to_time_t`).
///
/// Faithfully reproduces the checked subtraction and negative floor-division
/// semantics of `filetime_to_time_t()` in `src/win32/filesystem.c`.
pub fn filetime_to_time_t(ft: WinFileTime) -> VlcResult<i64> {
    let ticks = ft.as_u64();

    let delta: i64 = if ticks >= FILETIME_UNIX_EPOCH_TICKS {
        let diff = ticks - FILETIME_UNIX_EPOCH_TICKS;
        i64::try_from(diff)
            .map_err(|_| VlcError::InvalidArg("EOVERFLOW: FILETIME exceeds i64".to_string()))?
    } else {
        let diff = FILETIME_UNIX_EPOCH_TICKS - ticks;
        let signed = i64::try_from(diff)
            .map_err(|_| VlcError::InvalidArg("EOVERFLOW: FILETIME underflows i64".to_string()))?;
        -signed
    };

    let mut seconds = delta / FILETIME_TICKS_PER_SECOND;
    if delta < 0 && delta % FILETIME_TICKS_PER_SECOND != 0 {
        seconds = seconds
            .checked_sub(1)
            .ok_or_else(|| VlcError::InvalidArg("EOVERFLOW: seconds underflow".to_string()))?;
    }

    Ok(seconds)
}

fn system_time_to_unix_secs(st: SystemTime) -> VlcResult<i64> {
    match st.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs())
            .map_err(|_| VlcError::InvalidArg("EOVERFLOW: timestamp exceeds i64".to_string())),
        Err(e) => {
            let d = e.duration();
            let secs = i64::try_from(d.as_secs())
                .map_err(|_| VlcError::InvalidArg("EOVERFLOW: timestamp underflow".to_string()))?;
            let mut neg = -secs;
            if d.subsec_nanos() != 0 {
                neg = neg
                    .checked_sub(1)
                    .ok_or_else(|| VlcError::InvalidArg("EOVERFLOW: timestamp underflow".to_string()))?;
            }
            Ok(neg)
        }
    }
}

/// Build the `FindFirstFileExW` wildcard pattern and `insert_dot_dot` flag for `vlc_opendir`.
///
/// Mirrors lines 248–297 of `src/win32/filesystem.c`:
/// - Does not prepend `\\?\` for drive roots (`"C:\"`) or relative paths.
/// - Prepends `\\?\`, normalizes `/` to `\`, and appends `\*` (or `*`) for absolute drive paths.
pub fn build_win32_dir_wildcard(dirname: &str) -> VlcResult<(String, bool)> {
    if dirname.is_empty() {
        return Err(VlcError::InvalidArg("empty directory name".to_string()));
    }

    let bytes = dirname.as_bytes();
    let rest = &bytes[1..];
    let insert_dot_dot = rest == b":\\";

    if insert_dot_dot || !rest.starts_with(b":\\") {
        let mut wildcard = String::with_capacity(dirname.len() + 2);
        wildcard.push_str(dirname);
        wildcard.push('\\');
        wildcard.push('*');
        Ok((wildcard, insert_dot_dot))
    } else {
        let mut wildcard = String::with_capacity(4 + dirname.len() + 2);
        wildcard.push_str(r"\\?\");
        for ch in dirname.chars() {
            if ch == '/' {
                wildcard.push('\\');
            } else {
                wildcard.push(ch);
            }
        }
        if !wildcard.ends_with('\\') {
            wildcard.push('\\');
        }
        wildcard.push('*');
        Ok((wildcard, false))
    }
}

/// Open a file with POSIX/Win32 flags and return a managed integer descriptor (`vlc_open`).
pub fn vlc_open(filename: &str, flags: i32) -> VlcResult<i32> {
    let _wide = widen_path(filename)?;
    let params = compute_open_params(flags);

    let mut opts = OpenOptions::new();
    if (params.normalized_flags & O_WRONLY) != 0 {
        opts.write(true);
    } else if (params.normalized_flags & O_RDWR) != 0 {
        opts.read(true).write(true);
    } else {
        opts.read(true);
    }

    if (params.normalized_flags & O_APPEND) != 0 {
        opts.append(true);
    }

    if (params.normalized_flags & O_CREAT) != 0 {
        if (params.normalized_flags & O_EXCL) != 0 {
            opts.create_new(true);
        } else {
            opts.create(true);
            if (params.normalized_flags & O_APPEND) == 0 {
                opts.truncate(true);
            }
        }
    } else if (params.normalized_flags & O_TRUNC) != 0 {
        opts.truncate(true);
    }

    let file = opts
        .open(Path::new(filename))
        .map_err(|e| VlcError::Io(format!("open failed for {filename}: {e}")))?;

    let mut table = fd_table()
        .lock()
        .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
    Ok(table.alloc(FdEntry::File {
        file,
        flags: params.normalized_flags,
    }))
}

/// Relative `openat` is unsupported on Windows (`vlc_openat` sets `ENOSYS`).
pub fn vlc_openat(_dir: i32, _filename: &str, _flags: i32) -> VlcResult<i32> {
    Err(VlcError::Unsupported(
        "ENOSYS: openat is not supported on Windows".to_string(),
    ))
}

/// Anonymous `memfd` is unsupported on Windows (`vlc_memfd` sets `ENOSYS`).
pub fn vlc_memfd() -> VlcResult<i32> {
    Err(VlcError::Unsupported(
        "ENOSYS: memfd is not supported on Windows".to_string(),
    ))
}

fn release_fd_entry(entry: &Arc<Mutex<FdEntry>>) {
    if let Ok(guard) = entry.lock() {
        match &*guard {
            FdEntry::PipeRead(pipe) => {
                if let Ok(mut p) = pipe.lock() {
                    p.read_refs = p.read_refs.saturating_sub(1);
                }
            }
            FdEntry::PipeWrite(pipe) => {
                if let Ok(mut p) = pipe.lock() {
                    p.write_refs = p.write_refs.saturating_sub(1);
                }
            }
            _ => {}
        }
    }
}

/// Close a descriptor allocated by `vlc_open`, `vlc_pipe`, `vlc_dup*`, or `vlc_socket` (`vlc_close`).
pub fn vlc_close(fd: i32) -> VlcResult<()> {
    let entry = {
        let mut table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table
            .entries
            .remove(&fd)
            .ok_or_else(|| VlcError::InvalidArg(format!("EBADF: invalid file descriptor {fd}")))?
    };

    release_fd_entry(&entry);
    Ok(())
}

/// Create a directory (`vlc_mkdir`), validating wide-path conversion first.
pub fn vlc_mkdir(dirname: &str, _mode: u32) -> VlcResult<()> {
    let _wide = widen_path(dirname)?;
    fs::create_dir(Path::new(dirname))
        .map_err(|e| VlcError::Io(format!("mkdir failed for {dirname}: {e}")))
}

/// Return the current working directory as UTF-8 (`vlc_getcwd`).
pub fn vlc_getcwd() -> VlcResult<String> {
    let dir: PathBuf = std::env::current_dir()
        .map_err(|e| VlcError::Io(format!("getcwd failed: {e}")))?;
    dir.into_os_string()
        .into_string()
        .map_err(|_| VlcError::InvalidArg("current directory is not valid UTF-8".to_string()))
}

fn detect_logical_drives_mask() -> u32 {
    let mut mask = 0u32;
    for idx in 0..26u8 {
        let letter = (b'A' + idx) as char;
        let root = format!("{letter}:\\");
        if Path::new(&root).exists() {
            mask |= 1u32 << idx;
        }
    }
    mask
}

impl VlcDir {
    /// Construct a `VlcDir` directly in drive-letter enumeration mode from a `GetLogicalDrives` bitmask.
    pub fn from_drive_mask(drives: u32) -> VlcResult<Self> {
        if drives == 0 {
            return Err(VlcError::Io("no logical drives available".to_string()));
        }
        Ok(Self {
            wildcard: None,
            entries: Vec::new(),
            cursor: 0,
            eol: false,
            drive_mode: true,
            drives,
            initial_drives: drives,
            insert_dot_dot: false,
            initial_insert_dot_dot: false,
            current_entry: None,
        })
    }

    /// Return the computed `FindFirstFileExW` wildcard string, if in directory mode.
    pub fn wildcard(&self) -> Option<&str> {
        self.wildcard.as_deref()
    }
}

/// Open a directory or logical-drive root list (`vlc_opendir`).
///
/// Mirrors Windows VLC behavior: `""` or `"\\"` enumerates available drive letters (`"A:\\"` .. `"Z:\\"`).
pub fn vlc_opendir(dirname: &str) -> VlcResult<VlcDir> {
    if dirname.is_empty() || dirname == "\\" {
        let drives = detect_logical_drives_mask();
        return VlcDir::from_drive_mask(drives);
    }

    let (wildcard, insert_dot_dot) = build_win32_dir_wildcard(dirname)?;
    let _wide_wc = widen_path(&wildcard)?;

    let read_dir = fs::read_dir(Path::new(dirname))
        .map_err(|e| VlcError::Io(format!("opendir failed for {dirname}: {e}")))?;

    let mut entries = Vec::new();
    for item in read_dir {
        let entry = item.map_err(|e| VlcError::Io(format!("readdir failed for {dirname}: {e}")))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| VlcError::InvalidArg("directory entry name is not valid UTF-8".to_string()))?;
        entries.push(name);
    }
    entries.sort();

    let eol = entries.is_empty();
    Ok(VlcDir {
        wildcard: Some(wildcard),
        entries,
        cursor: 0,
        eol,
        drive_mode: false,
        drives: 0,
        initial_drives: 0,
        insert_dot_dot,
        initial_insert_dot_dot: insert_dot_dot,
        current_entry: None,
    })
}

/// Read the next directory entry or drive root (`vlc_readdir`).
pub fn vlc_readdir(dir: &mut VlcDir) -> Option<&str> {
    if dir.drive_mode {
        if dir.drives == 0 {
            dir.current_entry = None;
            return None;
        }
        let bit = dir.drives.trailing_zeros();
        dir.drives &= !(1u32 << bit);
        if bit >= 26 {
            dir.current_entry = None;
            return None;
        }
        let letter = (b'A' + bit as u8) as char;
        dir.current_entry = Some(format!("{letter}:\\"));
        return dir.current_entry.as_deref();
    }

    if dir.insert_dot_dot {
        dir.insert_dot_dot = false;
        dir.current_entry = Some("..".to_string());
        return dir.current_entry.as_deref();
    }

    if dir.eol || dir.cursor >= dir.entries.len() {
        dir.eol = true;
        dir.current_entry = None;
        return None;
    }

    let name = dir.entries[dir.cursor].clone();
    dir.cursor += 1;
    if dir.cursor >= dir.entries.len() {
        dir.eol = true;
    }
    dir.current_entry = Some(name);
    dir.current_entry.as_deref()
}

/// Rewind an open `VlcDir` stream to the beginning (`vlc_rewinddir`).
pub fn vlc_rewinddir(dir: &mut VlcDir) {
    if dir.drive_mode {
        dir.drives = dir.initial_drives;
    } else {
        dir.cursor = 0;
        dir.eol = dir.entries.is_empty();
        dir.insert_dot_dot = dir.initial_insert_dot_dot;
    }
    dir.current_entry = None;
}

/// Close and consume a `VlcDir` handle (`vlc_closedir`).
pub fn vlc_closedir(dir: VlcDir) {
    drop(dir);
}

/// Query file metadata and timestamps (`vlc_stat`).
pub fn vlc_stat(filename: &str) -> VlcResult<VlcStat> {
    let _wide = widen_path(filename)?;
    let meta = fs::metadata(Path::new(filename))
        .map_err(|e| VlcError::NotFound(format!("stat failed for {filename}: {e}")))?;

    let ctime = match meta.created() {
        Ok(t) => system_time_to_unix_secs(t)?,
        Err(_) => 0,
    };
    let atime = match meta.accessed() {
        Ok(t) => system_time_to_unix_secs(t)?,
        Err(_) => 0,
    };
    let mtime = match meta.modified() {
        Ok(t) => system_time_to_unix_secs(t)?,
        Err(_) => 0,
    };

    Ok(VlcStat {
        size: meta.len(),
        is_dir: meta.is_dir(),
        is_file: meta.is_file(),
        is_symlink: meta.file_type().is_symlink(),
        readonly: meta.permissions().readonly(),
        ctime,
        atime,
        mtime,
    })
}

/// Query link metadata; on Windows `vlc_lstat` delegates directly to `vlc_stat`.
pub fn vlc_lstat(filename: &str) -> VlcResult<VlcStat> {
    vlc_stat(filename)
}

/// Remove a file (`vlc_unlink`).
pub fn vlc_unlink(filename: &str) -> VlcResult<()> {
    let _wide = widen_path(filename)?;
    fs::remove_file(Path::new(filename))
        .map_err(|e| VlcError::Io(format!("unlink failed for {filename}: {e}")))
}

/// Rename a file, falling back to remove-then-rename when Windows denies atomic replacement (`vlc_rename`).
pub fn vlc_rename(oldpath: &str, newpath: &str) -> VlcResult<()> {
    let _wold = widen_path(oldpath)?;
    let _wnew = widen_path(newpath)?;

    let old = Path::new(oldpath);
    let new = Path::new(newpath);

    match fs::rename(old, new) {
        Ok(()) => Ok(()),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::AlreadyExists
            ) =>
        {
            fs::remove_file(new)
                .map_err(|_| VlcError::Io(format!("EACCES: cannot remove {newpath}")))?;
            fs::rename(old, new)
                .map_err(|err| VlcError::Io(format!("rename failed {oldpath} -> {newpath}: {err}")))
        }
        Err(e) => Err(VlcError::Io(format!(
            "rename failed {oldpath} -> {newpath}: {e}"
        ))),
    }
}

fn clone_fd_entry(entry: &Arc<Mutex<FdEntry>>) -> VlcResult<FdEntry> {
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::File { file, flags } => {
            let cloned = file
                .try_clone()
                .map_err(|e| VlcError::Io(format!("dup file clone failed: {e}")))?;
            Ok(FdEntry::File {
                file: cloned,
                flags: *flags | O_BINARY,
            })
        }
        FdEntry::PipeRead(pipe) => {
            if let Ok(mut p) = pipe.lock() {
                p.read_refs += 1;
            }
            Ok(FdEntry::PipeRead(Arc::clone(pipe)))
        }
        FdEntry::PipeWrite(pipe) => {
            if let Ok(mut p) = pipe.lock() {
                p.write_refs += 1;
            }
            Ok(FdEntry::PipeWrite(Arc::clone(pipe)))
        }
        FdEntry::TcpStream { stream, nonblock } => {
            let cloned = stream
                .try_clone()
                .map_err(|e| VlcError::Io(format!("dup stream clone failed: {e}")))?;
            Ok(FdEntry::TcpStream {
                stream: cloned,
                nonblock: *nonblock,
            })
        }
        FdEntry::TcpListener { listener, nonblock } => {
            let cloned = listener
                .try_clone()
                .map_err(|e| VlcError::Io(format!("dup listener clone failed: {e}")))?;
            Ok(FdEntry::TcpListener {
                listener: cloned,
                nonblock: *nonblock,
            })
        }
        FdEntry::UdpSocket { socket, nonblock } => {
            let cloned = socket
                .try_clone()
                .map_err(|e| VlcError::Io(format!("dup udp clone failed: {e}")))?;
            Ok(FdEntry::UdpSocket {
                socket: cloned,
                nonblock: *nonblock,
            })
        }
    }
}

/// Duplicate an open file descriptor (`vlc_dup`), preserving `O_BINARY`.
pub fn vlc_dup(oldfd: i32) -> VlcResult<i32> {
    let src = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(oldfd)?
    };
    let cloned = clone_fd_entry(&src)?;
    let mut table = fd_table()
        .lock()
        .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
    Ok(table.alloc(cloned))
}

/// Duplicate `oldfd` onto `newfd`, closing any prior binding at `newfd` (`vlc_dup2`).
pub fn vlc_dup2(oldfd: i32, newfd: i32) -> VlcResult<i32> {
    if newfd < 0 {
        return Err(VlcError::InvalidArg(format!("EBADF: negative newfd {newfd}")));
    }
    let src = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(oldfd)?
    };
    if oldfd == newfd {
        return Ok(newfd);
    }

    let cloned = clone_fd_entry(&src)?;
    let previous = {
        let mut table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.entries.insert(newfd, Arc::new(Mutex::new(cloned)))
    };
    if let Some(prev) = previous {
        release_fd_entry(&prev);
    }
    Ok(newfd)
}

/// Create an anonymous asynchronous pipe pair `[read_fd, write_fd]` (`vlc_pipe`).
pub fn vlc_pipe() -> VlcResult<[i32; 2]> {
    let id = PIPE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pipe_name = format!(r"\\.\pipe\AnonPipe_{id}");
    let pipe = Arc::new(Mutex::new(PipeBuffer {
        buf: VecDeque::with_capacity(4096 * 8),
        read_refs: 1,
        write_refs: 1,
        pipe_name,
    }));

    let mut table = fd_table()
        .lock()
        .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
    let rfd = table.alloc(FdEntry::PipeRead(Arc::clone(&pipe)));
    let wfd = table.alloc(FdEntry::PipeWrite(pipe));
    Ok([rfd, wfd])
}

/// Return the synthetic Windows pipe name associated with a pipe descriptor, if applicable.
pub fn vlc_pipe_name(fd: i32) -> VlcResult<Option<String>> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::PipeRead(pipe) | FdEntry::PipeWrite(pipe) => {
            let p = pipe
                .lock()
                .map_err(|_| VlcError::Generic("pipe lock poisoned".to_string()))?;
            Ok(Some(p.pipe_name.clone()))
        }
        _ => Ok(None),
    }
}

/// Write `buf` to an open file, pipe writer, or connected socket descriptor (`vlc_write`).
pub fn vlc_write(fd: i32, buf: &[u8]) -> VlcResult<usize> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let mut guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;

    match &mut *guard {
        FdEntry::File { file, .. } => file
            .write(buf)
            .map_err(|e| VlcError::Io(format!("write failed: {e}"))),
        FdEntry::PipeWrite(pipe) => {
            let mut p = pipe
                .lock()
                .map_err(|_| VlcError::Generic("pipe lock poisoned".to_string()))?;
            if p.read_refs == 0 {
                return Err(VlcError::Io("EPIPE: pipe read end closed".to_string()));
            }
            p.buf.extend(buf.iter().copied());
            Ok(buf.len())
        }
        FdEntry::TcpStream { stream, .. } => stream
            .write(buf)
            .map_err(|e| VlcError::Io(format!("socket write failed: {e}"))),
        FdEntry::UdpSocket { socket, .. } => socket
            .send(buf)
            .map_err(|e| VlcError::Io(format!("udp write failed: {e}"))),
        FdEntry::PipeRead(_) | FdEntry::TcpListener { .. } => {
            Err(VlcError::InvalidArg("EBADF: descriptor is not writable".to_string()))
        }
    }
}

/// Read into `buf` from an open file, pipe reader, or connected stream descriptor.
pub fn vlc_read(fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let mut guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;

    match &mut *guard {
        FdEntry::File { file, .. } => file
            .read(buf)
            .map_err(|e| VlcError::Io(format!("read failed: {e}"))),
        FdEntry::PipeRead(pipe) => {
            let mut p = pipe
                .lock()
                .map_err(|_| VlcError::Generic("pipe lock poisoned".to_string()))?;
            if p.buf.is_empty() {
                if p.write_refs == 0 {
                    return Ok(0);
                }
                return Err(VlcError::Io("EAGAIN: pipe buffer empty".to_string()));
            }
            let n = buf.len().min(p.buf.len());
            for (dst, byte) in buf[..n].iter_mut().zip(p.buf.drain(..n)) {
                *dst = byte;
            }
            Ok(n)
        }
        FdEntry::TcpStream { stream, .. } => stream
            .read(buf)
            .map_err(|e| VlcError::Io(format!("socket read failed: {e}"))),
        FdEntry::UdpSocket { socket, .. } => socket
            .recv(buf)
            .map_err(|e| VlcError::Io(format!("udp read failed: {e}"))),
        FdEntry::PipeWrite(_) | FdEntry::TcpListener { .. } => {
            Err(VlcError::InvalidArg("EBADF: descriptor is not readable".to_string()))
        }
    }
}

/// Vectored write across multiple byte slices (`vlc_writev`).
pub fn vlc_writev(fd: i32, iov: &[&[u8]]) -> VlcResult<usize> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let mut guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;

    match &mut *guard {
        FdEntry::File { file, .. } => {
            let slices: Vec<IoSlice<'_>> = iov.iter().map(|s| IoSlice::new(s)).collect();
            file.write_vectored(&slices)
                .map_err(|e| VlcError::Io(format!("writev failed: {e}")))
        }
        FdEntry::PipeWrite(pipe) => {
            let mut p = pipe
                .lock()
                .map_err(|_| VlcError::Generic("pipe lock poisoned".to_string()))?;
            if p.read_refs == 0 {
                return Err(VlcError::Io("EPIPE: pipe read end closed".to_string()));
            }
            let mut total = 0usize;
            for s in iov {
                p.buf.extend(s.iter().copied());
                total += s.len();
            }
            Ok(total)
        }
        FdEntry::TcpStream { stream, .. } => {
            let slices: Vec<IoSlice<'_>> = iov.iter().map(|s| IoSlice::new(s)).collect();
            stream
                .write_vectored(&slices)
                .map_err(|e| VlcError::Io(format!("socket writev failed: {e}")))
        }
        _ => Err(VlcError::InvalidArg(
            "EBADF: descriptor does not support writev".to_string(),
        )),
    }
}

/// Create and register a socket descriptor (`vlc_socket`).
///
/// For `SOCK_DGRAM`, binds an ephemeral UDP socket on `127.0.0.1:0` (or `[::1]:0` for `AF_INET6`)
/// and configures non-blocking mode according to `nonblock`. For `SOCK_STREAM`, binds an ephemeral
/// loopback TCP listener when `bind_addr` is requested, or use `vlc_socket_listen` / `vlc_socket_connect`.
pub fn vlc_socket(pf: i32, sock_type: i32, proto: i32, nonblock: bool) -> VlcResult<i32> {
    if pf != AF_INET && pf != AF_INET6 {
        return Err(VlcError::Unsupported(format!(
            "EAFNOSUPPORT: unsupported address family {pf}"
        )));
    }
    if sock_type == SOCK_DGRAM && (proto == 0 || proto == IPPROTO_UDP) {
        let bind_addr = if pf == AF_INET6 { "[::1]:0" } else { "127.0.0.1:0" };
        let socket = UdpSocket::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("udp socket bind failed: {e}")))?;
        socket
            .set_nonblocking(nonblock)
            .map_err(|e| VlcError::Io(format!("set_nonblocking failed: {e}")))?;
        let mut table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        return Ok(table.alloc(FdEntry::UdpSocket { socket, nonblock }));
    }
    if sock_type == SOCK_STREAM && (proto == 0 || proto == IPPROTO_TCP) {
        let bind_addr = if pf == AF_INET6 { "[::1]:0" } else { "127.0.0.1:0" };
        let listener = TcpListener::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("tcp listener bind failed: {e}")))?;
        listener
            .set_nonblocking(nonblock)
            .map_err(|e| VlcError::Io(format!("set_nonblocking failed: {e}")))?;
        let mut table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        return Ok(table.alloc(FdEntry::TcpListener { listener, nonblock }));
    }
    Err(VlcError::Unsupported(format!(
        "EPROTONOSUPPORT: unsupported socket type={sock_type} proto={proto}"
    )))
}

/// Socket pairs are unsupported on Windows (`vlc_socketpair` sets `ENOSYS`).
pub fn vlc_socketpair(
    _pf: i32,
    _sock_type: i32,
    _proto: i32,
    _nonblock: bool,
) -> VlcResult<[i32; 2]> {
    Err(VlcError::Unsupported(
        "ENOSYS: socketpair is not supported on Windows".to_string(),
    ))
}

/// Query whether a socket descriptor has non-blocking mode enabled.
pub fn vlc_is_nonblock(fd: i32) -> VlcResult<bool> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::TcpStream { nonblock, .. }
        | FdEntry::TcpListener { nonblock, .. }
        | FdEntry::UdpSocket { nonblock, .. } => Ok(*nonblock),
        FdEntry::File { flags, .. } => Ok((*flags & O_NONBLOCK) != 0),
        FdEntry::PipeRead(_) | FdEntry::PipeWrite(_) => Ok(true),
    }
}

/// Query normalized open flags associated with a file descriptor.
pub fn vlc_fd_flags(fd: i32) -> VlcResult<i32> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::File { flags, .. } => Ok(*flags),
        _ => Err(VlcError::InvalidArg("descriptor is not a file".to_string())),
    }
}

/// Query the local bound `SocketAddr` of a socket descriptor.
pub fn vlc_socket_local_addr(fd: i32) -> VlcResult<SocketAddr> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::TcpListener { listener, .. } => listener
            .local_addr()
            .map_err(|e| VlcError::Io(format!("local_addr failed: {e}"))),
        FdEntry::TcpStream { stream, .. } => stream
            .local_addr()
            .map_err(|e| VlcError::Io(format!("local_addr failed: {e}"))),
        FdEntry::UdpSocket { socket, .. } => socket
            .local_addr()
            .map_err(|e| VlcError::Io(format!("local_addr failed: {e}"))),
        _ => Err(VlcError::InvalidArg("ENOTSOCK: not a socket".to_string())),
    }
}

/// Accept an incoming connection on a listening socket descriptor (`vlc_accept`).
///
/// Maps `WouldBlock` (`WSAEWOULDBLOCK`) to `EAGAIN` matching `src/win32/filesystem.c`.
pub fn vlc_accept(lfd: i32, nonblock: bool) -> VlcResult<(i32, SocketAddr)> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(lfd)?
    };

    let (stream, addr) = {
        let guard = entry
            .lock()
            .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
        match &*guard {
            FdEntry::TcpListener { listener, .. } => listener.accept().map_err(|e| {
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    VlcError::Io("EAGAIN: accept would block".to_string())
                } else {
                    VlcError::Io(format!("accept failed: {e}"))
                }
            })?,
            _ => {
                return Err(VlcError::InvalidArg(
                    "ENOTSOCK: descriptor is not a listening socket".to_string(),
                ))
            }
        }
    };

    stream
        .set_nonblocking(nonblock)
        .map_err(|e| VlcError::Io(format!("set_nonblocking failed: {e}")))?;

    let mut table = fd_table()
        .lock()
        .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
    let fd = table.alloc(FdEntry::TcpStream { stream, nonblock });
    Ok((fd, addr))
}

/// Connect a TCP stream to `addr` with an optional bounded timeout and register it as an fd.
pub fn vlc_connect_tcp(addr: SocketAddr, nonblock: bool, timeout: Duration) -> VlcResult<i32> {
    let stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| VlcError::Io(format!("connect failed: {e}")))?;
    stream
        .set_nonblocking(nonblock)
        .map_err(|e| VlcError::Io(format!("set_nonblocking failed: {e}")))?;
    let mut table = fd_table()
        .lock()
        .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
    Ok(table.alloc(FdEntry::TcpStream { stream, nonblock }))
}

/// Send bytes on a connected socket (`vlc_send`).
pub fn vlc_send(fd: i32, buf: &[u8], _flags: i32) -> VlcResult<usize> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let mut guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &mut *guard {
        FdEntry::TcpStream { stream, .. } => stream
            .write(buf)
            .map_err(|e| VlcError::Io(format!("WSASend failed: {e}"))),
        FdEntry::UdpSocket { socket, .. } => socket
            .send(buf)
            .map_err(|e| VlcError::Io(format!("WSASend failed: {e}"))),
        _ => Err(VlcError::InvalidArg("ENOTSOCK: not a connected socket".to_string())),
    }
}

/// Send bytes to a specific destination address on a UDP socket (`vlc_sendto`).
pub fn vlc_sendto(fd: i32, buf: &[u8], _flags: i32, dst: SocketAddr) -> VlcResult<usize> {
    let entry = {
        let table = fd_table()
            .lock()
            .map_err(|_| VlcError::Generic("fd table lock poisoned".to_string()))?;
        table.get(fd)?
    };
    let guard = entry
        .lock()
        .map_err(|_| VlcError::Generic("fd entry lock poisoned".to_string()))?;
    match &*guard {
        FdEntry::UdpSocket { socket, .. } => socket
            .send_to(buf, dst)
            .map_err(|e| VlcError::Io(format!("WSASendTo failed: {e}"))),
        _ => Err(VlcError::InvalidArg("ENOTSOCK: not a UDP socket".to_string())),
    }
}

/// Send a scatter/gather message on a socket (`vlc_sendmsg`).
pub fn vlc_sendmsg(
    fd: i32,
    iov: &[&[u8]],
    dst: Option<SocketAddr>,
    flags: i32,
) -> VlcResult<usize> {
    let total_len: usize = iov.iter().map(|s| s.len()).sum();
    let mut coalesced = Vec::with_capacity(total_len);
    for s in iov {
        coalesced.extend_from_slice(s);
    }
    match dst {
        Some(addr) => vlc_sendto(fd, &coalesced, flags, addr),
        None => vlc_send(fd, &coalesced, flags),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_flags_and_path_widening() {
        let p = compute_open_params(O_WRONLY | O_CREAT | O_EXCL);
        assert_eq!(p.dw_desired_access, GENERIC_WRITE);
        assert_eq!(p.dw_creation_disposition, CREATE_NEW);
        assert_ne!(p.normalized_flags & O_BINARY, 0);
        assert_ne!(p.normalized_flags & O_NOINHERIT, 0);

        let w = widen_path("C:\\media\\test.mkv").expect("valid path");
        assert_eq!(w.last(), Some(&0));
        assert_eq!(from_wide(&w).expect("roundtrip"), "C:\\media\\test.mkv");
        assert!(widen_path("").is_err());
        assert!(widen_path("bad\0path").is_err());
    }

    #[test]
    fn filetime_conversions_and_overflow() {
        let epoch = WinFileTime::from_u64(FILETIME_UNIX_EPOCH_TICKS);
        assert_eq!(filetime_to_time_t(epoch).unwrap(), 0);

        // 100ns before Unix epoch must floor to -1 second (not truncate to 0).
        let just_before_epoch = WinFileTime::from_u64(FILETIME_UNIX_EPOCH_TICKS - 1);
        assert_eq!(filetime_to_time_t(just_before_epoch).unwrap(), -1);

        // FILETIME origin (1601-01-01) is -11644473600 Unix seconds.
        assert_eq!(
            filetime_to_time_t(WinFileTime::default()).unwrap(),
            -11_644_473_600
        );

        let max_ft = WinFileTime::from_u64(u64::MAX);
        assert!(filetime_to_time_t(max_ft).is_err());
    }

    #[test]
    fn wildcard_and_drive_letter_enumeration() {
        assert_eq!(
            build_win32_dir_wildcard("C:\\").unwrap(),
            ("C:\\\\*".to_string(), true)
        );
        assert_eq!(
            build_win32_dir_wildcard("C:\\Users/Media").unwrap(),
            (r"\\?\C:\Users\Media\*".to_string(), false)
        );
        assert_eq!(
            build_win32_dir_wildcard("relative\\dir").unwrap(),
            ("relative\\dir\\*".to_string(), false)
        );

        let mask = (1u32 << 2) | (1u32 << 3); // C:\ and D:\
        let mut dir = VlcDir::from_drive_mask(mask).unwrap();
        assert_eq!(vlc_readdir(&mut dir), Some("C:\\"));
        assert_eq!(vlc_readdir(&mut dir), Some("D:\\"));
        assert_eq!(vlc_readdir(&mut dir), None);

        vlc_rewinddir(&mut dir);
        assert_eq!(vlc_readdir(&mut dir), Some("C:\\"));
        vlc_closedir(dir);
    }

    #[test]
    fn pipe_dup_and_unsupported_syscalls() {
        assert!(vlc_openat(0, "foo", O_RDONLY).is_err());
        assert!(vlc_memfd().is_err());
        assert!(vlc_socketpair(AF_INET, SOCK_STREAM, IPPROTO_TCP, false).is_err());

        let [rfd, wfd] = vlc_pipe().unwrap();
        assert!(vlc_pipe_name(rfd).unwrap().unwrap().starts_with(r"\\.\pipe\AnonPipe_"));
        let dup_wfd = vlc_dup(wfd).unwrap();
        assert_ne!(dup_wfd, wfd);

        assert_eq!(vlc_writev(dup_wfd, &[b"vlc-", b"win32"]).unwrap(), 9);
        let mut buf = [0u8; 16];
        assert_eq!(vlc_read(rfd, &mut buf).unwrap(), 9);
        assert_eq!(&buf[..9], b"vlc-win32");

        vlc_close(dup_wfd).unwrap();
        // Original writer `wfd` is still open, so reading empty pipe returns EAGAIN, not EOF.
        assert!(vlc_read(rfd, &mut buf).is_err());
        vlc_close(wfd).unwrap();
        assert_eq!(vlc_read(rfd, &mut buf).unwrap(), 0);
        vlc_close(rfd).unwrap();
    }

    #[test]
    fn open_stat_rename_and_unlink_roundtrip() {
        let mut base = std::env::temp_dir();
        base.push(format!("vlc_win32_fs_test_{}", std::process::id()));
        let base_str = base.to_string_lossy().into_owned();
        let _ = fs::remove_dir_all(&base);
        vlc_mkdir(&base_str, 0o755).unwrap();

        let src = base.join("a.bin").to_string_lossy().into_owned();
        let dst = base.join("b.bin").to_string_lossy().into_owned();

        let fd = vlc_open(&src, O_WRONLY | O_CREAT).unwrap();
        assert_eq!(vlc_write(fd, b"hello").unwrap(), 5);
        vlc_close(fd).unwrap();

        let st = vlc_lstat(&src).unwrap();
        assert!(st.is_file);
        assert_eq!(st.size, 5);

        let dst_fd = vlc_open(&dst, O_WRONLY | O_CREAT).unwrap();
        vlc_write(dst_fd, b"old").unwrap();
        vlc_close(dst_fd).unwrap();

        vlc_rename(&src, &dst).unwrap();
        assert!(vlc_stat(&src).is_err());
        assert_eq!(vlc_stat(&dst).unwrap().size, 5);

        let mut d = vlc_opendir(&base_str).unwrap();
        assert_eq!(vlc_readdir(&mut d), Some("b.bin"));
        assert_eq!(vlc_readdir(&mut d), None);
        vlc_closedir(d);

        vlc_unlink(&dst).unwrap();
        let _ = fs::remove_dir_all(&base);
    }
}
