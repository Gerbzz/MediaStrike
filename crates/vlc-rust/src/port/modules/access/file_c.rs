//! Pure-Rust port of `videolan/vlc` `modules/access/file.c` (file/fd/stream access plug-in).
//!
//! Upstream source: `modules/access/file.c` (~401 LOC)
//! Copyright (C) 2001-2006 VLC authors and VideoLAN
//! Copyright (C) 2006-2007 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// Default local file caching duration in milliseconds (`var_InheritInteger(p_access, "file-caching")`).
pub const DEFAULT_FILE_CACHING_MS: i64 = 300;

/// Default network file caching duration in milliseconds (`var_InheritInteger(p_access, "network-caching")`).
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1_000;

/// Initial readahead window hinted via `posix_fadvise(..., 0, 4096, POSIX_FADV_WILLNEED)`.
pub const READAHEAD_PREFETCH_BYTES: u64 = 4096;

/// Linux filesystem magic constants checked by `IsRemote`.
pub const AFS_SUPER_MAGIC: u64 = 0x5346_414F;
pub const CODA_SUPER_MAGIC: u64 = 0x7375_7245;
pub const NCP_SUPER_MAGIC: u64 = 0x564C;
pub const NFS_SUPER_MAGIC: u64 = 0x6969;
pub const SMB_SUPER_MAGIC: u64 = 0x517B;
pub const CIFS_MAGIC_NUMBER: u64 = 0xFF53_4D42;

/// Drive classification mirroring Windows `GetDriveTypeA` return values used by `IsRemote`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DriveType {
    Unknown,
    NoRootDir,
    Removable,
    Fixed,
    Remote,
    CdRom,
    RamDisk,
}

impl DriveType {
    /// Returns `true` if `IsRemote` considers this drive type non-local.
    pub const fn is_remote(self) -> bool {
        !matches!(
            self,
            Self::Fixed | Self::Removable | Self::RamDisk | Self::CdRom
        )
    }
}

/// Checks whether a Linux `statfs.f_type` magic number identifies a remote filesystem.
pub const fn is_remote_fs_magic(fs_type: u64) -> bool {
    matches!(
        fs_type,
        AFS_SUPER_MAGIC
            | CODA_SUPER_MAGIC
            | NCP_SUPER_MAGIC
            | NFS_SUPER_MAGIC
            | SMB_SUPER_MAGIC
            | CIFS_MAGIC_NUMBER
    )
}

/// Determines whether a file path refers to a remote/network location (`IsRemote`).
///
/// Mirrors the Windows/OS2 UNC (`\\...`), SMB (`//...`), and drive-letter
/// (`GetDriveTypeA`) checks from `modules/access/file.c`.
pub fn is_remote_path(path: &str, drive_type: Option<DriveType>) -> bool {
    let bytes = path.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    if (bytes[0] == b'\\' && bytes[1] == b'\\') || (bytes[0] == b'/' && bytes[1] == b'/') {
        return true;
    }
    if bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return drive_type.is_some_and(DriveType::is_remote);
    }
    false
}

/// Decodes a percent-encoded URI substring (`vlc_uri_decode_duplicate`).
///
/// Returns `None` if an invalid `%` escape or an encoded NUL byte (`%00`) is encountered.
pub fn uri_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return None;
            }
            out.push(decoded);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parsed target of an `fd://` access location.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FdLocation {
    /// Duplicate an open descriptor (`fd://3`).
    Dup(i32),
    /// Open a relative path beneath an open directory descriptor (`fd://3/sub/file`).
    OpenAt { fd: i32, rel_path: String },
}

/// Parses `p_access->psz_location` for the `"fd"` access scheme in `FileOpen`.
pub fn parse_fd_location(location: &str) -> VlcResult<FdLocation> {
    let trimmed = location.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let digit_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid fd location: {location:?}"
        )));
    }

    let (digits, rest) = trimmed.split_at(digit_len);
    let old_fd: u64 = digits
        .parse()
        .map_err(|_| VlcError::Io("EBADF: fd number overflow".into()))?;
    if old_fd > i32::MAX as u64 {
        return Err(VlcError::Io("EBADF: fd exceeds i32::MAX".into()));
    }
    let fd = old_fd as i32;

    if rest.is_empty() {
        Ok(FdLocation::Dup(fd))
    } else if rest.starts_with('/') {
        let decoded = uri_decode(rest)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid URI escape in {rest:?}")))?;
        Ok(FdLocation::OpenAt {
            fd,
            rel_path: format!(".{decoded}"),
        })
    } else {
        Err(VlcError::InvalidArg(format!(
            "unexpected trailing characters in fd location: {location:?}"
        )))
    }
}

/// Operational mode of an opened `FileAccess` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AccessMode {
    /// Regular file or non-seekable byte stream (`pf_read = Read`).
    File,
    /// Directory handed off to directory listing (`pf_read = NULL`, `DirInit` / `DirClose`).
    Directory,
    /// Closed via `FileClose`.
    Closed,
}

/// Stream control queries handled by `FileControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMtime,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Value returned by `FileControl` for a `StreamControlQuery`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Uint64(u64),
    Tick(VlcTick),
    Ack,
}

/// Result of a checked read attempt mirroring `Read` (`vlc_read_i11e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ReadOutcome {
    /// Successfully read `n` bytes (`n > 0`).
    Bytes(usize),
    /// End of stream reached (`0`), or fatal I/O error mapped to EOF after logging.
    Eof,
    /// Transient interruption or non-blocking retry (`EINTR` / `EAGAIN`, `-1` in C).
    Retry,
}

/// Configuration and input parameters corresponding to `stream_t` fields read by `FileOpen`.
#[derive(Debug, Clone)]
pub struct FileAccessConfig {
    /// Access name (`p_access->psz_name`), e.g. `"file"`, `"fd"`, or `"stream"`.
    pub name: String,
    /// Access location (`p_access->psz_location`).
    pub location: String,
    /// Local filesystem path (`p_access->psz_filepath`).
    pub filepath: Option<String>,
    /// Inherited `"file-caching"` value in milliseconds.
    pub file_caching_ms: i64,
    /// Inherited `"network-caching"` value in milliseconds.
    pub network_caching_ms: i64,
    /// Optional explicit Windows drive classification for `IsRemote`.
    pub drive_type: Option<DriveType>,
    /// Safe descriptor-to-path bindings for `"fd"` access without raw fd FFI.
    pub fd_paths: HashMap<i32, PathBuf>,
}

impl FileAccessConfig {
    /// Creates a standard `"file"` access configuration for the given path.
    pub fn for_path(path: impl Into<String>) -> Self {
        let path_str = path.into();
        Self {
            name: "file".to_string(),
            location: path_str.clone(),
            filepath: Some(path_str),
            file_caching_ms: DEFAULT_FILE_CACHING_MS,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            drive_type: None,
            fd_paths: HashMap::new(),
        }
    }
}

/// Internal state mirroring `access_sys_t` in `modules/access/file.c`.
#[derive(Debug)]
pub struct AccessSys {
    file: Option<File>,
    pub pace_control: bool,
}

/// Pure-Rust representation of the VLC `stream_t` + `access_sys_t` file access plug-in.
#[derive(Debug)]
pub struct FileAccess {
    sys: AccessSys,
    mode: AccessMode,
    can_seek: bool,
    filepath: Option<String>,
    file_caching_ms: i64,
    network_caching_ms: i64,
    drive_type: Option<DriveType>,
    dir_entries: Option<Vec<PathBuf>>,
    last_error: Option<String>,
}

impl FileAccess {
    /// Opens a file, descriptor binding, or directory (`FileOpen`).
    pub fn open(config: FileAccessConfig) -> VlcResult<Self> {
        let target_path = resolve_target_path(&config)?;
        let metadata = fs::metadata(&target_path).map_err(|err| {
            let label = config
                .filepath
                .as_deref()
                .unwrap_or(config.location.as_str());
            VlcError::Generic(format!("cannot open file {label} ({err})"))
        })?;

        if metadata.is_dir() {
            let entries_iter = fs::read_dir(&target_path).map_err(|err| {
                VlcError::Generic(format!("fdopendir error: {err}"))
            })?;
            let mut entries = Vec::new();
            for entry in entries_iter {
                let entry = entry.map_err(|err| {
                    VlcError::Generic(format!("directory read error: {err}"))
                })?;
                entries.push(entry.path());
            }
            entries.sort();

            return Ok(Self {
                sys: AccessSys {
                    file: None,
                    pace_control: false,
                },
                mode: AccessMode::Directory,
                can_seek: false,
                filepath: Some(target_path.to_string_lossy().into_owned()),
                file_caching_ms: config.file_caching_ms,
                network_caching_ms: config.network_caching_ms,
                drive_type: config.drive_type,
                dir_entries: Some(entries),
                last_error: None,
            });
        }

        let file = File::open(&target_path).map_err(|err| {
            let label = config
                .filepath
                .as_deref()
                .unwrap_or(config.location.as_str());
            VlcError::Generic(format!("cannot open file {label} ({err})"))
        })?;

        let meta = file.metadata().map_err(|err| {
            VlcError::Generic(format!("read error: {err}"))
        })?;

        let is_regular = meta.is_file();
        let can_seek = is_regular;
        let pace_control = if is_regular {
            true
        } else {
            !config.name.eq_ignore_ascii_case("stream")
        };

        Ok(Self {
            sys: AccessSys {
                file: Some(file),
                pace_control,
            },
            mode: AccessMode::File,
            can_seek,
            filepath: config
                .filepath
                .or_else(|| Some(target_path.to_string_lossy().into_owned())),
            file_caching_ms: config.file_caching_ms,
            network_caching_ms: config.network_caching_ms,
            drive_type: config.drive_type,
            dir_entries: None,
            last_error: None,
        })
    }

    /// Closes the opened file or directory state (`FileClose`).
    pub fn close(&mut self) {
        if self.mode == AccessMode::Directory {
            self.dir_entries = None;
        }
        self.sys.file = None;
        self.can_seek = false;
        self.mode = AccessMode::Closed;
    }

    /// Reads up to `buf.len()` bytes with exact C `Read` return semantics:
    /// `> 0` bytes read, `0` on EOF or logged fatal read error, `-1` on `EINTR`/`EAGAIN`.
    pub fn read(&mut self, buf: &mut [u8]) -> isize {
        match self.try_read(buf) {
            Ok(ReadOutcome::Bytes(n)) => n as isize,
            Ok(ReadOutcome::Eof) => 0,
            Ok(ReadOutcome::Retry) => -1,
            Err(err) => {
                self.last_error = Some(err.to_string());
                0
            }
        }
    }

    /// Reads up to `buf.len()` bytes into `buf`, distinguishing EOF, retryable interrupts, and errors.
    pub fn try_read(&mut self, buf: &mut [u8]) -> VlcResult<ReadOutcome> {
        if self.mode != AccessMode::File {
            return Err(VlcError::Generic("stream is not open for file reading".into()));
        }
        let Some(file) = self.sys.file.as_mut() else {
            return Err(VlcError::Generic("missing file handle".into()));
        };

        match file.read(buf) {
            Ok(0) => Ok(ReadOutcome::Eof),
            Ok(n) => Ok(ReadOutcome::Bytes(n)),
            Err(err) if matches!(err.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {
                Ok(ReadOutcome::Retry)
            }
            Err(err) => {
                let msg = format!("read error: {err}");
                self.last_error = Some(msg.clone());
                Err(VlcError::Io(msg))
            }
        }
    }

    /// Seeks to `pos` bytes from the start of the file (`FileSeek`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.can_seek {
            return Err(VlcError::Generic("stream is not seekable".into()));
        }
        let Some(file) = self.sys.file.as_mut() else {
            return Err(VlcError::Generic("stream is closed".into()));
        };
        file.seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|err| VlcError::Generic(format!("seek failed: {err}")))
    }

    /// Handles stream control queries (`FileControl`).
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamControlQuery::CanSeek | StreamControlQuery::CanFastSeek => {
                Ok(StreamControlValue::Bool(self.can_seek))
            }
            StreamControlQuery::CanPause | StreamControlQuery::CanControlPace => {
                Ok(StreamControlValue::Bool(self.sys.pace_control))
            }
            StreamControlQuery::CanDownload => Ok(StreamControlValue::Bool(true)),
            StreamControlQuery::GetSize | StreamControlQuery::GetMtime => {
                let Some(file) = self.sys.file.as_ref() else {
                    return Err(VlcError::Generic("stream is closed".into()));
                };
                let meta = file
                    .metadata()
                    .map_err(|err| VlcError::Generic(format!("fstat failed: {err}")))?;
                if !meta.is_file() {
                    return Err(VlcError::Generic("not a regular file".into()));
                }
                if query == StreamControlQuery::GetSize {
                    Ok(StreamControlValue::Uint64(meta.len()))
                } else {
                    let modified = meta
                        .modified()
                        .map_err(|err| VlcError::Generic(format!("mtime unavailable: {err}")))?;
                    let secs = modified
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    Ok(StreamControlValue::Uint64(secs))
                }
            }
            StreamControlQuery::GetPtsDelay => {
                let is_remote = self
                    .filepath
                    .as_deref()
                    .is_some_and(|p| is_remote_path(p, self.drive_type));
                let delay_ms = if is_remote {
                    self.network_caching_ms
                } else {
                    self.file_caching_ms
                };
                Ok(StreamControlValue::Tick(vlc_tick_from_ms(delay_ms)))
            }
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
        }
    }

    /// Returns the current access mode (`File`, `Directory`, or `Closed`).
    pub const fn mode(&self) -> AccessMode {
        self.mode
    }

    /// Returns whether the stream supports seeking (`p_access->pf_seek != NULL`).
    pub const fn can_seek(&self) -> bool {
        self.can_seek
    }

    /// Returns whether pace control is enabled (`p_sys->b_pace_control`).
    pub const fn is_pace_control(&self) -> bool {
        self.sys.pace_control
    }

    /// Returns sorted directory entries if opened in `AccessMode::Directory`.
    pub fn dir_entries(&self) -> Option<&[PathBuf]> {
        self.dir_entries.as_deref()
    }

    /// Returns the most recent fatal read error message, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

fn resolve_target_path(config: &FileAccessConfig) -> VlcResult<PathBuf> {
    if config.name.eq_ignore_ascii_case("fd") {
        let parsed = parse_fd_location(&config.location)?;
        match parsed {
            FdLocation::Dup(fd) => config.fd_paths.get(&fd).cloned().ok_or_else(|| {
                VlcError::Generic(format!("cannot open file {} (EBADF)", config.location))
            }),
            FdLocation::OpenAt { fd, rel_path } => {
                let base = config.fd_paths.get(&fd).ok_or_else(|| {
                    VlcError::Generic(format!("cannot open file {} (EBADF)", config.location))
                })?;
                let clean_rel = rel_path.strip_prefix("./").unwrap_or(&rel_path);
                let rel = Path::new(clean_rel);
                if rel.is_absolute() {
                    return Err(VlcError::InvalidArg(format!(
                        "relative path required for fd openat: {rel_path:?}"
                    )));
                }
                Ok(base.join(rel))
            }
        }
    } else {
        let filepath = config
            .filepath
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing file path".into()))?;
        Ok(PathBuf::from(filepath))
    }
}

/// Functional wrapper around [`FileAccess::open`] (`FileOpen`).
pub fn file_open(config: FileAccessConfig) -> VlcResult<FileAccess> {
    FileAccess::open(config)
}

/// Functional wrapper around [`FileAccess::close`] (`FileClose`).
pub fn file_close(access: &mut FileAccess) {
    access.close();
}

/// Functional wrapper around [`FileAccess::seek`] (`FileSeek`).
pub fn file_seek(access: &mut FileAccess, pos: u64) -> VlcResult<()> {
    access.seek(pos)
}

/// Functional wrapper around [`FileAccess::control`] (`FileControl`).
pub fn file_control(
    access: &mut FileAccess,
    query: StreamControlQuery,
) -> VlcResult<StreamControlValue> {
    access.control(query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_is_remote_and_fs_magic() {
        assert!(is_remote_path(r"\\server\share\video.mkv", None));
        assert!(is_remote_path("//nas/media/clip.mp4", None));
        assert!(!is_remote_path(r"C:\Media\clip.mp4", Some(DriveType::Fixed)));
        assert!(is_remote_path(r"Z:\Media\clip.mp4", Some(DriveType::Remote)));
        assert!(!is_remote_path("/tmp/local.ts", None));
        assert!(!is_remote_path("a", None));

        assert!(is_remote_fs_magic(NFS_SUPER_MAGIC));
        assert!(is_remote_fs_magic(CIFS_MAGIC_NUMBER));
        assert!(!is_remote_fs_magic(0xEF53));
    }

    #[test]
    fn test_parse_fd_location_and_uri_decode() {
        assert_eq!(parse_fd_location("7"), Ok(FdLocation::Dup(7)));
        assert_eq!(
            parse_fd_location("12/my%20folder/test%2B1.mkv"),
            Ok(FdLocation::OpenAt {
                fd: 12,
                rel_path: "./my folder/test+1.mkv".to_string(),
            })
        );
        assert!(parse_fd_location("99999999999999").is_err());
        assert!(parse_fd_location("3abc").is_err());
        assert!(parse_fd_location("3/bad%ZZ").is_err());
        assert_eq!(uri_decode("a%00b"), None);
    }

    #[test]
    fn test_open_read_seek_control_and_close() {
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_file_c_test_{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&dir);
        let file_path = dir.join("sample.bin");
        {
            let mut f = File::create(&file_path).expect("create temp test file");
            f.write_all(b"VLC_FILE_ACCESS_DATA").expect("write temp data");
        }

        let cfg = FileAccessConfig::for_path(file_path.to_string_lossy().into_owned());
        let mut access = file_open(cfg).expect("open regular file");
        assert_eq!(access.mode(), AccessMode::File);
        assert!(access.can_seek());
        assert!(access.is_pace_control());

        assert_eq!(
            file_control(&mut access, StreamControlQuery::CanSeek),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            file_control(&mut access, StreamControlQuery::CanDownload),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            file_control(&mut access, StreamControlQuery::GetSize),
            Ok(StreamControlValue::Uint64(20))
        );
        assert_eq!(
            file_control(&mut access, StreamControlQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(vlc_tick_from_ms(
                DEFAULT_FILE_CACHING_MS
            )))
        );

        let mut buf = [0u8; 4];
        assert_eq!(access.read(&mut buf), 4);
        assert_eq!(&buf, b"VLC_");

        file_seek(&mut access, 9).expect("seek to offset 9");
        let mut tail = [0u8; 6];
        assert_eq!(access.read(&mut tail), 6);
        assert_eq!(&tail, b"ACCESS");

        file_close(&mut access);
        assert_eq!(access.mode(), AccessMode::Closed);

        let dir_cfg = FileAccessConfig::for_path(dir.to_string_lossy().into_owned());
        let mut dir_access = file_open(dir_cfg).expect("open directory");
        assert_eq!(dir_access.mode(), AccessMode::Directory);
        assert!(!dir_access.can_seek());
        assert!(dir_access
            .dir_entries()
            .is_some_and(|entries| entries.contains(&file_path)));
        file_close(&mut dir_access);
        assert_eq!(dir_access.mode(), AccessMode::Closed);

        let _ = fs::remove_file(&file_path);
        let _ = fs::remove_dir(&dir);
    }

    #[test]
    fn test_stream_pts_delay_remote_and_fd_openat() {
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_file_c_fd_test_{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&dir);
        let file_path = dir.join("my clip.ts");
        fs::write(&file_path, b"TS_PKT").expect("write fd target");

        let mut cfg = FileAccessConfig {
            name: "fd".to_string(),
            location: "5/my%20clip.ts".to_string(),
            filepath: Some(r"\\fileserver\media\my clip.ts".to_string()),
            file_caching_ms: 300,
            network_caching_ms: 1500,
            drive_type: None,
            fd_paths: HashMap::new(),
        };
        cfg.fd_paths.insert(5, dir.clone());

        let mut access = file_open(cfg).expect("open via fd openat");
        assert_eq!(
            file_control(&mut access, StreamControlQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(vlc_tick_from_ms(1500)))
        );
        let mut buf = [0u8; 6];
        assert_eq!(access.read(&mut buf), 6);
        assert_eq!(&buf, b"TS_PKT");
        assert_eq!(access.read(&mut buf), 0);

        file_close(&mut access);
        let _ = fs::remove_file(&file_path);
        let _ = fs::remove_dir(&dir);
    }
}
