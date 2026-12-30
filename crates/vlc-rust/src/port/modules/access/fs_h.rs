//! Pure-Rust port of `videolan/vlc` `modules/access/fs.h`.
//!
//! File system access plug-in common header declaring the file and directory
//! access module entrypoints (`FileOpen`, `FileClose`, `DirOpen`, `DirInit`,
//! `DirClose`) and shared `<vlc_fs.h>` access abstractions.
//!
//! Upstream provenance:
//! - File: `modules/access/fs.h`
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::fs::{self, File, Metadata, ReadDir};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// Primary capability string registered by both file and directory access modules.
pub const FS_ACCESS_CAPABILITY: &str = "access";

/// Short name of the file access module (`set_shortname(N_("File"))`).
pub const FS_FILE_SHORTNAME: &str = "File";

/// Module priority score for the `file` access module (`50`).
pub const FS_FILE_CAPABILITY_SCORE: i32 = 50;

/// Module priority score for the `directory` access submodule (`55`).
pub const FS_DIR_CAPABILITY_SCORE: i32 = 55;

/// URI/module shortcuts registered by the file access module.
pub const FS_FILE_SHORTCUTS: &[&str] = &["file", "fd", "stream"];

/// URI/module shortcuts registered by the directory access submodule.
pub const FS_DIR_SHORTCUTS: &[&str] = &["file", "directory", "dir"];

/// Configuration variable name controlling whether special nodes (devices,
/// FIFOs, sockets) appear in directory listings (`"list-special-files"`).
pub const FS_OPT_LIST_SPECIAL_FILES: &str = "list-special-files";

/// Default read chunk size for file access streams (64 KiB).
pub const FS_DEFAULT_READ_SIZE: usize = 64 * 1024;

/// Access sub-plugin variant declared in `modules/access/fs.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FsAccessKind {
    /// Regular file / file descriptor input (`FileOpen` / `FileClose`).
    File,
    /// Directory expansion input (`DirOpen` / `DirInit` / `DirClose`).
    Directory,
}

/// Item type classification returned by `STREAM_GET_TYPE` in access control.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FsItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
}

/// Filesystem node kind derived from metadata or synthetic directory entries.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FsEntryKind {
    Regular,
    Directory,
    Symlink,
    Special,
    Other,
}

/// Single directory entry yielded by [`VlcDir`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDirEntry {
    pub name: String,
    pub kind: FsEntryKind,
    pub size: Option<u64>,
    pub mtime_secs: Option<i64>,
}

/// Resolved directory child item produced by reading a [`FsAccessStream`]
/// opened with [`dir_open`] or [`dir_init`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FsDirChildItem {
    pub name: String,
    pub uri: String,
    pub item_type: FsItemType,
    pub kind: FsEntryKind,
    pub size: Option<u64>,
    pub mtime_secs: Option<i64>,
}

enum VlcDirBacking {
    Fs(ReadDir),
    Memory(std::vec::IntoIter<VlcDirEntry>),
    Closed,
}

/// Directory stream handle mirroring `vlc_DIR` from `<vlc_fs.h>`.
pub struct VlcDir {
    base_path: Option<PathBuf>,
    backing: VlcDirBacking,
}

impl fmt::Debug for VlcDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &self.backing {
            VlcDirBacking::Fs(_) => "Fs(open)",
            VlcDirBacking::Memory(_) => "Memory(open)",
            VlcDirBacking::Closed => "Closed",
        };
        f.debug_struct("VlcDir")
            .field("base_path", &self.base_path)
            .field("backing", &state)
            .finish()
    }
}

impl VlcDir {
    /// Opens a filesystem directory (`vlc_opendir`).
    pub fn open(path: impl AsRef<Path>) -> VlcResult<Self> {
        let base_path = path.as_ref().to_path_buf();
        let read_dir = fs::read_dir(&base_path).map_err(|err| {
            VlcError::Io(format!(
                "cannot open directory '{}': {err}",
                base_path.display()
            ))
        })?;
        Ok(Self {
            base_path: Some(base_path),
            backing: VlcDirBacking::Fs(read_dir),
        })
    }

    /// Creates an in-memory `vlc_DIR` handle for deterministic directory tests
    /// or virtual directory streams passed to [`dir_init`].
    pub fn from_entries(entries: Vec<VlcDirEntry>) -> Self {
        Self {
            base_path: None,
            backing: VlcDirBacking::Memory(entries.into_iter()),
        }
    }

    /// Returns `true` if the underlying directory handle is still open.
    pub fn is_open(&self) -> bool {
        !matches!(self.backing, VlcDirBacking::Closed)
    }

    /// Reads the next entry from the directory stream (`vlc_readdir`).
    pub fn next_entry(&mut self) -> VlcResult<Option<VlcDirEntry>> {
        match &mut self.backing {
            VlcDirBacking::Fs(read_dir) => match read_dir.next() {
                None => Ok(None),
                Some(Err(err)) => Err(VlcError::Io(format!("directory read failed: {err}"))),
                Some(Ok(entry)) => {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let meta = fs::symlink_metadata(entry.path()).ok();
                    let (kind, size, mtime_secs) = match meta.as_ref() {
                        Some(m) => (
                            classify_metadata(m),
                            Some(m.len()),
                            metadata_mtime_secs(m),
                        ),
                        None => (FsEntryKind::Other, None, None),
                    };
                    Ok(Some(VlcDirEntry {
                        name,
                        kind,
                        size,
                        mtime_secs,
                    }))
                }
            },
            VlcDirBacking::Memory(iter) => Ok(iter.next()),
            VlcDirBacking::Closed => Err(VlcError::InvalidArg(
                "directory handle is already closed".into(),
            )),
        }
    }

    /// Closes the directory stream (`vlc_closedir`).
    pub fn close(&mut self) {
        self.backing = VlcDirBacking::Closed;
    }
}

/// Private state for an open file stream (mirrors `access_sys_t` in `file.c`).
#[derive(Debug)]
pub struct FileAccessSys {
    file: File,
    pub size: Option<u64>,
    pub position: u64,
    pub pace_control: bool,
    pub can_seek: bool,
    pub can_fastseek: bool,
}

impl FileAccessSys {
    /// Reads up to `buf.len()` bytes from the current position.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self
            .file
            .read(buf)
            .map_err(|err| VlcError::Io(format!("file read error: {err}")))?;
        self.position = self.position.saturating_add(n as u64);
        Ok(n)
    }

    /// Seeks to `offset` bytes from the start of the file.
    pub fn seek(&mut self, offset: u64) -> VlcResult<u64> {
        if !self.can_seek {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let pos = self
            .file
            .seek(SeekFrom::Start(offset))
            .map_err(|err| VlcError::Io(format!("file seek error: {err}")))?;
        self.position = pos;
        Ok(pos)
    }
}

/// Private state for an open directory stream (mirrors `access_sys_t` in `directory.c`).
#[derive(Debug)]
pub struct DirAccessSys {
    pub base_uri: String,
    pub need_separator: bool,
    pub list_special_files: bool,
    pub is_fd: bool,
    dir: Option<VlcDir>,
}

impl DirAccessSys {
    /// Reads all remaining directory entries, applying VLC's `.` / `..` and
    /// `list-special-files` filtering and constructing child URIs.
    pub fn read_all(&mut self) -> VlcResult<Vec<FsDirChildItem>> {
        let dir = self
            .dir
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("directory stream is closed".into()))?;
        let mut items = Vec::new();
        while let Some(entry) = dir.next_entry()? {
            if entry.name == "." || entry.name == ".." {
                continue;
            }
            if entry.kind == FsEntryKind::Special && !self.list_special_files {
                continue;
            }
            let uri = build_child_uri(&self.base_uri, self.need_separator, &entry.name);
            let item_type = match entry.kind {
                FsEntryKind::Directory => FsItemType::Directory,
                _ => FsItemType::File,
            };
            items.push(FsDirChildItem {
                name: entry.name,
                uri,
                item_type,
                kind: entry.kind,
                size: entry.size,
                mtime_secs: entry.mtime_secs,
            });
        }
        Ok(items)
    }
}

/// Lifecycle state of a [`FsAccessStream`].
#[derive(Debug)]
pub enum FsAccessState {
    /// Initial unopened state before `FileOpen`, `DirOpen`, or `DirInit`.
    Unopened,
    /// Open file stream (`FileOpen`).
    File(FileAccessSys),
    /// Open directory stream (`DirOpen` / `DirInit`).
    Directory(DirAccessSys),
    /// Closed via `FileClose` or `DirClose`.
    Closed,
}

/// Pure-Rust representation of the `stream_t` / `vlc_object_t` passed to
/// `FileOpen`, `FileClose`, `DirOpen`, `DirInit`, and `DirClose`.
#[derive(Debug)]
pub struct FsAccessStream {
    /// Access module name (`psz_name`, e.g., `"file"`, `"fd"`, `"directory"`).
    pub name: String,
    /// Location string (`psz_location`, e.g., path or fd number).
    pub location: String,
    /// Local filesystem path (`psz_filepath`), when resolved from a URI.
    pub filepath: Option<PathBuf>,
    /// Value of `"list-special-files"` option.
    pub list_special_files: bool,
    /// Stream metadata / configuration attributes.
    pub meta: VlcMeta,
    /// Active access state (`Unopened`, `File`, `Directory`, `Closed`).
    pub state: FsAccessState,
    /// Tick recorded when opened (or `VLC_TICK_INVALID` if never opened).
    pub opened_tick: VlcTick,
    /// Tick recorded when closed (or `VLC_TICK_INVALID` if not yet closed).
    pub closed_tick: VlcTick,
}

impl FsAccessStream {
    /// Creates an unopened file access stream for `filepath`.
    pub fn new_file(filepath: impl AsRef<Path>) -> Self {
        let path = filepath.as_ref().to_path_buf();
        let location = path.to_string_lossy().into_owned();
        Self {
            name: "file".to_owned(),
            location,
            filepath: Some(path),
            list_special_files: false,
            meta: VlcMeta::new(),
            state: FsAccessState::Unopened,
            opened_tick: VLC_TICK_INVALID,
            closed_tick: VLC_TICK_INVALID,
        }
    }

    /// Creates an unopened directory access stream for `filepath`.
    pub fn new_directory(filepath: impl AsRef<Path>) -> Self {
        let path = filepath.as_ref().to_path_buf();
        let location = path.to_string_lossy().into_owned();
        Self {
            name: "directory".to_owned(),
            location,
            filepath: Some(path),
            list_special_files: false,
            meta: VlcMeta::new(),
            state: FsAccessState::Unopened,
            opened_tick: VLC_TICK_INVALID,
            closed_tick: VLC_TICK_INVALID,
        }
    }

    /// Creates an unopened `"fd"` access stream for `DirInit`.
    pub fn new_fd(fd_location: impl Into<String>) -> Self {
        Self {
            name: "fd".to_owned(),
            location: fd_location.into(),
            filepath: None,
            list_special_files: false,
            meta: VlcMeta::new(),
            state: FsAccessState::Unopened,
            opened_tick: VLC_TICK_INVALID,
            closed_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns `true` if the stream currently holds an open file or directory.
    pub fn is_open(&self) -> bool {
        matches!(
            self.state,
            FsAccessState::File(_) | FsAccessState::Directory(_)
        )
    }

    /// Returns the VLC item type (`STREAM_GET_TYPE`) for the active stream.
    pub fn item_type(&self) -> FsItemType {
        match &self.state {
            FsAccessState::File(_) => FsItemType::File,
            FsAccessState::Directory(_) => FsItemType::Directory,
            FsAccessState::Unopened | FsAccessState::Closed => FsItemType::Unknown,
        }
    }

    /// Returns the byte length of the open file, if known.
    pub fn file_size(&self) -> Option<u64> {
        match &self.state {
            FsAccessState::File(sys) => sys.size,
            _ => None,
        }
    }

    /// Returns `true` if the open stream supports seeking (`STREAM_CAN_SEEK`).
    pub fn can_seek(&self) -> bool {
        match &self.state {
            FsAccessState::File(sys) => sys.can_seek,
            _ => false,
        }
    }

    /// Returns `true` if the open stream supports fast seeking (`STREAM_CAN_FASTSEEK`).
    pub fn can_fastseek(&self) -> bool {
        match &self.state {
            FsAccessState::File(sys) => sys.can_fastseek,
            _ => false,
        }
    }

    /// Returns `true` if pace control is enabled (`STREAM_CAN_CONTROL_PACE`).
    pub fn can_control_pacing(&self) -> bool {
        match &self.state {
            FsAccessState::File(sys) => sys.pace_control,
            _ => false,
        }
    }

    /// Reads bytes from an open file stream (`pf_read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        match &mut self.state {
            FsAccessState::File(sys) => sys.read(buf),
            FsAccessState::Directory(_) => Err(VlcError::Unsupported(
                "cannot byte-read from a directory stream".into(),
            )),
            FsAccessState::Unopened | FsAccessState::Closed => {
                Err(VlcError::InvalidArg("file stream is not open".into()))
            }
        }
    }

    /// Seeks to `offset` in an open file stream (`pf_seek`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<u64> {
        match &mut self.state {
            FsAccessState::File(sys) => sys.seek(offset),
            FsAccessState::Directory(_) => Err(VlcError::Unsupported(
                "cannot seek a directory stream".into(),
            )),
            FsAccessState::Unopened | FsAccessState::Closed => {
                Err(VlcError::InvalidArg("file stream is not open".into()))
            }
        }
    }

    /// Reads all child entries from an open directory stream (`pf_readdir`).
    pub fn read_dir_entries(&mut self) -> VlcResult<Vec<FsDirChildItem>> {
        match &mut self.state {
            FsAccessState::Directory(sys) => sys.read_all(),
            FsAccessState::File(_) => Err(VlcError::Unsupported(
                "cannot readdir on a regular file stream".into(),
            )),
            FsAccessState::Unopened | FsAccessState::Closed => {
                Err(VlcError::InvalidArg("directory stream is not open".into()))
            }
        }
    }
}

/// Callback interface mirroring all five prototypes in `modules/access/fs.h`:
/// `FileOpen`, `FileClose`, `DirOpen`, `DirInit`, and `DirClose`.
pub trait FsAccessCallbacks {
    /// Opens a file access stream (`int FileOpen(vlc_object_t *)`).
    fn file_open(&mut self, access: &mut FsAccessStream) -> VlcResult<()>;

    /// Closes a file access stream (`void FileClose(vlc_object_t *)`).
    fn file_close(&mut self, access: &mut FsAccessStream);

    /// Opens a directory access stream (`int DirOpen(vlc_object_t *)`).
    fn dir_open(&mut self, access: &mut FsAccessStream) -> VlcResult<()>;

    /// Initializes a directory access stream from an existing `vlc_DIR *`
    /// (`int DirInit(stream_t *p_access, vlc_DIR *handle)`).
    fn dir_init(&mut self, access: &mut FsAccessStream, handle: VlcDir) -> VlcResult<()>;

    /// Closes a directory access stream (`void DirClose(vlc_object_t *)`).
    fn dir_close(&mut self, access: &mut FsAccessStream);
}

/// Stateless/default implementation of [`FsAccessCallbacks`] backed by the
/// pure-Rust [`file_open`], [`file_close`], [`dir_open`], [`dir_init`], and
/// [`dir_close`] entrypoints.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct FsAccessModule;

impl FsAccessCallbacks for FsAccessModule {
    fn file_open(&mut self, access: &mut FsAccessStream) -> VlcResult<()> {
        file_open(access)
    }

    fn file_close(&mut self, access: &mut FsAccessStream) {
        file_close(access);
    }

    fn dir_open(&mut self, access: &mut FsAccessStream) -> VlcResult<()> {
        dir_open(access)
    }

    fn dir_init(&mut self, access: &mut FsAccessStream, handle: VlcDir) -> VlcResult<()> {
        dir_init(access, handle)
    }

    fn dir_close(&mut self, access: &mut FsAccessStream) {
        dir_close(access);
    }
}

/// Opens a file input stream (`FileOpen` in `modules/access/fs.h`).
///
/// Mirrors VLC's `FileOpen` contract: requires `access.filepath` to resolve
/// to an existing non-directory file; directories return an error so the
/// higher-priority `directory` access submodule can handle them.
pub fn file_open(access: &mut FsAccessStream) -> VlcResult<()> {
    if access.is_open() {
        return Err(VlcError::InvalidArg("access stream is already open".into()));
    }
    let path = access
        .filepath
        .as_deref()
        .ok_or_else(|| VlcError::InvalidArg("missing filepath for FileOpen".into()))?;

    // Check metadata before File::open because Windows rejects opening a directory
    // with PermissionDenied rather than letting fstat inspect it.
    if let Ok(meta) = fs::metadata(path) {
        if meta.is_dir() {
            return Err(VlcError::InvalidArg(format!(
                "path '{}' is a directory (handled by DirOpen)",
                path.display()
            )));
        }
    }

    let file = File::open(path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            VlcError::NotFound(format!("file not found: '{}'", path.display()))
        } else {
            VlcError::Io(format!("cannot open file '{}': {err}", path.display()))
        }
    })?;

    let meta = file
        .metadata()
        .map_err(|err| VlcError::Io(format!("fstat failed for '{}': {err}", path.display())))?;

    if meta.is_dir() {
        return Err(VlcError::InvalidArg(format!(
            "path '{}' is a directory (handled by DirOpen)",
            path.display()
        )));
    }

    let is_regular = meta.is_file();
    let sys = FileAccessSys {
        file,
        size: if is_regular { Some(meta.len()) } else { None },
        position: 0,
        pace_control: true,
        can_seek: is_regular,
        can_fastseek: is_regular,
    };

    access.state = FsAccessState::File(sys);
    access.opened_tick = VLC_TICK_0;
    access.closed_tick = VLC_TICK_INVALID;
    Ok(())
}

/// Closes a file input stream (`FileClose` in `modules/access/fs.h`).
pub fn file_close(access: &mut FsAccessStream) {
    if matches!(access.state, FsAccessState::File(_)) {
        access.state = FsAccessState::Closed;
        access.closed_tick = VLC_TICK_0;
    }
}

/// Initializes a directory access stream using an open [`VlcDir`] handle
/// (`DirInit` in `modules/access/fs.h`).
///
/// If initialization fails, `handle` is closed before returning the error,
/// matching upstream `DirInit`'s `vlc_closedir(dir)` error path.
pub fn dir_init(access: &mut FsAccessStream, mut handle: VlcDir) -> VlcResult<()> {
    if access.is_open() {
        handle.close();
        return Err(VlcError::InvalidArg("access stream is already open".into()));
    }
    if !handle.is_open() {
        return Err(VlcError::InvalidArg(
            "directory handle passed to DirInit is already closed".into(),
        ));
    }

    let is_fd = access.name == "fd";
    let base_uri = if is_fd {
        if access.location.is_empty() {
            handle.close();
            return Err(VlcError::InvalidArg(
                "missing location for fd directory stream".into(),
            ));
        }
        format!("fd://{}", access.location)
    } else {
        let Some(path) = access.filepath.as_deref() else {
            handle.close();
            return Err(VlcError::InvalidArg(
                "missing filepath for directory stream".into(),
            ));
        };
        path_to_file_uri(path)
    };

    let need_separator = !base_uri.ends_with('/') && !base_uri.ends_with('\\');
    access.state = FsAccessState::Directory(DirAccessSys {
        base_uri,
        need_separator,
        list_special_files: access.list_special_files,
        is_fd,
        dir: Some(handle),
    });
    access.opened_tick = VLC_TICK_0;
    access.closed_tick = VLC_TICK_INVALID;
    Ok(())
}

/// Opens a directory access stream from `access.filepath` (`DirOpen` in
/// `modules/access/fs.h`).
pub fn dir_open(access: &mut FsAccessStream) -> VlcResult<()> {
    if access.is_open() {
        return Err(VlcError::InvalidArg("access stream is already open".into()));
    }
    let path = access
        .filepath
        .as_deref()
        .ok_or_else(|| VlcError::Generic("missing filepath for DirOpen".into()))?;
    let handle = VlcDir::open(path)?;
    dir_init(access, handle)
}

/// Closes a directory access stream (`DirClose` in `modules/access/fs.h`).
pub fn dir_close(access: &mut FsAccessStream) {
    if let FsAccessState::Directory(sys) = &mut access.state {
        if let Some(mut dir) = sys.dir.take() {
            dir.close();
        }
        access.state = FsAccessState::Closed;
        access.closed_tick = VLC_TICK_0;
    }
}

/// Converts a local filesystem path to a `file://` URI (`vlc_path2uri`).
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let encoded = percent_encode_uri_path(&raw);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

fn build_child_uri(base_uri: &str, need_separator: bool, entry_name: &str) -> String {
    let encoded_name = percent_encode_uri_component(entry_name);
    if need_separator {
        format!("{base_uri}/{encoded_name}")
    } else {
        format!("{base_uri}{encoded_name}")
    }
}

fn percent_encode_uri_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if is_uri_path_unreserved(byte) || byte == b'/' || byte == b':' {
            out.push(byte as char);
        } else {
            push_percent_encoded(&mut out, byte);
        }
    }
    out
}

fn percent_encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if is_uri_path_unreserved(byte) {
            out.push(byte as char);
        } else {
            push_percent_encoded(&mut out, byte);
        }
    }
    out
}

const fn is_uri_path_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

fn push_percent_encoded(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(HEX[(byte >> 4) as usize] as char);
    out.push(HEX[(byte & 0x0f) as usize] as char);
}

fn classify_metadata(meta: &Metadata) -> FsEntryKind {
    let ft = meta.file_type();
    if ft.is_dir() {
        FsEntryKind::Directory
    } else if ft.is_file() {
        FsEntryKind::Regular
    } else if ft.is_symlink() {
        FsEntryKind::Symlink
    } else {
        FsEntryKind::Special
    }
}

fn metadata_mtime_secs(meta: &Metadata) -> Option<i64> {
    let modified = meta.modified().ok()?;
    match modified.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(e) => i64::try_from(e.duration().as_secs()).ok().map(|s| -s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mediastrike_fs_h_{label}_{}_{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn file_open_read_seek_close_roundtrip() {
        let dir = unique_temp_dir("file_rt");
        let file_path = dir.join("sample.bin");
        fs::write(&file_path, b"VLC-FS-HEADER").expect("write temp file");

        let mut stream = FsAccessStream::new_file(&file_path);
        assert!(!stream.is_open());
        assert_eq!(stream.item_type(), FsItemType::Unknown);

        file_open(&mut stream).expect("FileOpen should succeed");
        assert!(stream.is_open());
        assert_eq!(stream.item_type(), FsItemType::File);
        assert_eq!(stream.file_size(), Some(13));
        assert!(stream.can_seek());
        assert!(stream.can_fastseek());
        assert!(stream.can_control_pacing());

        let mut buf = [0u8; 3];
        assert_eq!(stream.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf, b"VLC");

        assert_eq!(stream.seek(7).unwrap(), 7);
        let mut tail = [0u8; 6];
        assert_eq!(stream.read(&mut tail).unwrap(), 6);
        assert_eq!(&tail, b"HEADER");

        file_close(&mut stream);
        assert!(!stream.is_open());
        assert!(matches!(stream.state, FsAccessState::Closed));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_open_rejects_directory_and_missing_file() {
        let dir = unique_temp_dir("file_reject");
        let mut dir_as_file = FsAccessStream::new_file(&dir);
        assert!(matches!(
            file_open(&mut dir_as_file),
            Err(VlcError::InvalidArg(_))
        ));

        let mut missing = FsAccessStream::new_file(dir.join("does_not_exist.bin"));
        assert!(matches!(file_open(&mut missing), Err(VlcError::NotFound(_))));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dir_open_and_close_lists_real_filesystem_entries() {
        let dir = unique_temp_dir("dir_open");
        fs::write(dir.join("clip one.mkv"), b"abc").expect("write child file");
        fs::create_dir(dir.join("sub")).expect("create child dir");

        let mut module = FsAccessModule;
        let mut stream = FsAccessStream::new_directory(&dir);
        module.dir_open(&mut stream).expect("DirOpen should succeed");
        assert!(stream.is_open());
        assert_eq!(stream.item_type(), FsItemType::Directory);

        let mut entries = stream.read_dir_entries().expect("readdir");
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "clip one.mkv");
        assert_eq!(entries[0].item_type, FsItemType::File);
        assert!(entries[0].uri.ends_with("/clip%20one.mkv"));
        assert_eq!(entries[1].name, "sub");
        assert_eq!(entries[1].item_type, FsItemType::Directory);
        assert!(entries[1].uri.ends_with("/sub"));

        module.dir_close(&mut stream);
        assert!(!stream.is_open());
        assert!(matches!(stream.state, FsAccessState::Closed));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dir_init_handles_fd_uri_and_special_file_filtering() {
        let synthetic_entries = vec![
            VlcDirEntry {
                name: ".".into(),
                kind: FsEntryKind::Directory,
                size: None,
                mtime_secs: None,
            },
            VlcDirEntry {
                name: "..".into(),
                kind: FsEntryKind::Directory,
                size: None,
                mtime_secs: None,
            },
            VlcDirEntry {
                name: "fifo0".into(),
                kind: FsEntryKind::Special,
                size: None,
                mtime_secs: None,
            },
            VlcDirEntry {
                name: "video.mp4".into(),
                kind: FsEntryKind::Regular,
                size: Some(1024),
                mtime_secs: Some(1_700_000_000),
            },
        ];

        let mut fd_stream = FsAccessStream::new_fd("42");
        dir_init(&mut fd_stream, VlcDir::from_entries(synthetic_entries.clone()))
            .expect("DirInit on fd stream");
        let filtered = fd_stream.read_dir_entries().unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].uri, "fd://42/video.mp4");
        dir_close(&mut fd_stream);

        let mut show_special = FsAccessStream::new_fd("7/");
        show_special.list_special_files = true;
        dir_init(&mut show_special, VlcDir::from_entries(synthetic_entries))
            .expect("DirInit with special files");
        let all = show_special.read_dir_entries().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].uri, "fd://7/fifo0");
        assert_eq!(all[1].uri, "fd://7/video.mp4");
        dir_close(&mut show_special);
    }
}
