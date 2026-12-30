//! Pure-Rust port of `videolan/vlc` `modules/access/directory.c`.
//!
//! Expands a local directory into `InputItem` entries (`directory` access_browser module).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/access/directory.c`
//! - Copyright (C) 2002-2015 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Rémi Denis-Courmont, Julien 'Lta' BALLET
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fs::{self, Metadata, ReadDir};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// Module capability name for directory expansion (`directory`).
pub const MODULE_NAME: &str = "directory";

/// VLC configuration option controlling whether block/char/FIFO nodes are listed.
pub const OPT_LIST_SPECIAL_FILES: &str = "list-special-files";

/// Numeric `input_item_type_e` constants matching `include/vlc_input_item.h`.
pub const ITEM_TYPE_UNKNOWN: i32 = 0;
pub const ITEM_TYPE_FILE: i32 = 1;
pub const ITEM_TYPE_DIRECTORY: i32 = 2;
pub const ITEM_TYPE_DISC: i32 = 3;
pub const ITEM_TYPE_CARD: i32 = 4;
pub const ITEM_TYPE_STREAM: i32 = 5;

/// Numeric `input_item_net_type` constant (`ITEM_NET_UNKNOWN`).
pub const ITEM_NET_UNKNOWN: i32 = 0;

/// Default directory read-ahead caching delay (`DEFAULT_PTS_DELAY` = 300 ms).
pub const DEFAULT_DIRECTORY_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
}

impl ItemType {
    /// Returns the upstream C integer discriminant for this item type.
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::Unknown => ITEM_TYPE_UNKNOWN,
            Self::File => ITEM_TYPE_FILE,
            Self::Directory => ITEM_TYPE_DIRECTORY,
            Self::Disc => ITEM_TYPE_DISC,
            Self::Card => ITEM_TYPE_CARD,
            Self::Stream => ITEM_TYPE_STREAM,
        }
    }
}

/// Network locality classification (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemNetType {
    #[default]
    Unknown,
    Sync,
    Push,
}

/// Filesystem node kind corresponding to `st.st_mode & S_IFMT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EntryFileKind {
    BlockDevice,
    CharDevice,
    Fifo,
    Regular,
    Directory,
    Symlink,
    Socket,
    Other,
}

/// Metadata for one directory entry yielded by `VlcDir`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirEntryInfo {
    pub name: String,
    pub kind: EntryFileKind,
    pub mtime: Option<i64>,
    pub size: Option<i64>,
}

/// Directory stream handle (`vlc_DIR`) wrapping either an OS `ReadDir` or
/// deterministic in-memory entries.
pub struct VlcDir {
    base_path: Option<PathBuf>,
    kind: VlcDirKind,
}

enum VlcDirKind {
    Fs(ReadDir),
    Memory(std::vec::IntoIter<DirEntryInfo>),
}

impl VlcDir {
    /// Opens a filesystem directory (`vlc_opendir`).
    pub fn open(path: impl AsRef<Path>) -> VlcResult<Self> {
        let base_path = path.as_ref().to_path_buf();
        let read_dir = fs::read_dir(&base_path)
            .map_err(|e| VlcError::Io(format!("cannot open directory {}: {e}", base_path.display())))?;
        Ok(Self {
            base_path: Some(base_path),
            kind: VlcDirKind::Fs(read_dir),
        })
    }

    /// Creates an in-memory directory stream from precomputed entries.
    pub fn from_entries(entries: Vec<DirEntryInfo>) -> Self {
        Self {
            base_path: None,
            kind: VlcDirKind::Memory(entries.into_iter()),
        }
    }

    /// Reads the next directory entry (`vlc_readdir` + `fstatat`/`vlc_stat`).
    ///
    /// Entries whose `stat`/`metadata` fails are skipped, matching `directory.c`.
    pub fn next_entry(&mut self) -> Option<DirEntryInfo> {
        match &mut self.kind {
            VlcDirKind::Memory(iter) => iter.next(),
            VlcDirKind::Fs(read_dir) => {
                for next_res in read_dir.by_ref() {
                    let Ok(entry) = next_res else {
                        continue;
                    };
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let full_path = match &self.base_path {
                        Some(base) => base.join(&name),
                        None => entry.path(),
                    };
                    // `fs::metadata` follows symbolic links like `fstatat(..., 0)` / `vlc_stat`.
                    let Ok(meta) = fs::metadata(&full_path) else {
                        continue;
                    };
                    let kind = file_kind_from_metadata(&meta);
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .and_then(|d| i64::try_from(d.as_secs()).ok());
                    let size = i64::try_from(meta.len()).ok();
                    return Some(DirEntryInfo {
                        name,
                        kind,
                        mtime,
                        size,
                    });
                }
                None
            }
        }
    }
}

/// Maps `std::fs::Metadata` into `EntryFileKind`.
fn file_kind_from_metadata(meta: &Metadata) -> EntryFileKind {
    let ft = meta.file_type();
    if ft.is_dir() {
        return EntryFileKind::Directory;
    }
    if ft.is_file() {
        return EntryFileKind::Regular;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if ft.is_block_device() {
            return EntryFileKind::BlockDevice;
        }
        if ft.is_char_device() {
            return EntryFileKind::CharDevice;
        }
        if ft.is_fifo() {
            return EntryFileKind::Fifo;
        }
        if ft.is_socket() {
            return EntryFileKind::Socket;
        }
    }
    if ft.is_symlink() {
        EntryFileKind::Symlink
    } else {
        EntryFileKind::Other
    }
}

/// Represents a populated VLC `input_item_t` created during directory expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: ItemType,
    pub net_type: ItemNetType,
    pub stats: HashMap<String, i64>,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem`.
    pub fn new(
        uri: impl Into<String>,
        name: impl Into<String>,
        item_type: ItemType,
        net_type: ItemNetType,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type,
            net_type,
            stats: HashMap::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `input_item_AddStat(p_item, key, value)`.
    pub fn add_stat(&mut self, key: impl Into<String>, value: i64) {
        self.stats.insert(key.into(), value);
    }
}

/// Tree node collecting expanded directory items (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemNode {
    pub root_name: String,
    pub children: Vec<InputItem>,
    pub finalized: bool,
    pub success: bool,
}

impl InputItemNode {
    /// Creates a new empty `InputItemNode`.
    pub fn new(root_name: impl Into<String>) -> Self {
        Self {
            root_name: root_name.into(),
            children: Vec::new(),
            finalized: false,
            success: false,
        }
    }
}

/// Mirrors `struct vlc_readdir_helper` lifecycle (`init` / `additem` / `finish`).
pub struct VlcReaddirHelper<'a> {
    node: &'a mut InputItemNode,
}

impl<'a> VlcReaddirHelper<'a> {
    /// Initializes a directory read helper (`vlc_readdir_helper_init`).
    pub fn init(node: &'a mut InputItemNode) -> Self {
        node.finalized = false;
        node.success = false;
        Self { node }
    }

    /// Adds a directory entry (`vlc_readdir_helper_additem`), skipping `.` and `..`.
    ///
    /// Returns a mutable reference to the inserted `InputItem` if it was added, or
    /// `None` if the entry was filtered (e.g. `.` or `..`).
    pub fn add_item(
        &mut self,
        uri: &str,
        _opt: Option<&str>,
        name: &str,
        item_type: ItemType,
        net_type: ItemNetType,
    ) -> VlcResult<Option<&mut InputItem>> {
        if name == "." || name == ".." || name.is_empty() {
            return Ok(None);
        }
        self.node
            .children
            .push(InputItem::new(uri, name, item_type, net_type));
        Ok(self.node.children.last_mut())
    }

    /// Finalizes the directory helper (`vlc_readdir_helper_finish`).
    pub fn finish(self, success: bool) {
        self.node.finalized = true;
        self.node.success = success;
    }
}

/// Stream control queries handled by `DirControl` (`enum stream_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    GetType,
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    IsDirectory,
}

/// Typed output of `DirControl` / `access_vaDirectoryControlHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    ItemType(ItemType),
    Bool(bool),
    Tick(VlcTick),
}

/// Private state for the directory access (`access_sys_t`).
pub struct AccessSys {
    pub base_uri: String,
    pub need_separator: bool,
    pub dir: Option<VlcDir>,
}

/// Directory access stream context (`stream_t` subset used by `directory.c`).
pub struct DirectoryStream {
    pub name: String,
    pub location: Option<String>,
    pub filepath: Option<PathBuf>,
    pub list_special_files: bool,
    pub sys: Option<AccessSys>,
}

impl DirectoryStream {
    /// Creates a new `DirectoryStream` for a local filesystem path.
    pub fn new(filepath: impl AsRef<Path>) -> Self {
        let pb = filepath.as_ref().to_path_buf();
        Self {
            name: MODULE_NAME.to_string(),
            location: Some(pb.to_string_lossy().into_owned()),
            filepath: Some(pb),
            list_special_files: false,
            sys: None,
        }
    }

    /// Creates a new `DirectoryStream` for an `"fd"` access location (`fd://<location>`).
    pub fn new_fd(location: impl Into<String>) -> Self {
        Self {
            name: "fd".to_string(),
            location: Some(location.into()),
            filepath: None,
            list_special_files: false,
            sys: None,
        }
    }
}

/// Percent-encodes a single path component or URI segment according to `vlc_uri_encode`.
///
/// Unreserved RFC 3986 characters (`A-Z`, `a-z`, `0-9`, `-`, `.`, `_`, `~`) are kept
/// verbatim; all other bytes are encoded as uppercase `%XX`.
pub fn vlc_uri_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Converts a local filesystem path to a URI (`vlc_path2uri`).
///
/// Supports POSIX paths (`/a/b`), Windows drive paths (`C:\a\b`, `C:/a/b`),
/// and Windows UNC paths (`\\server\share\a`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path cannot be converted to URI".into()));
    }
    let scheme = scheme.unwrap_or("file");
    let bytes = path.as_bytes();

    // Windows UNC path: \\server\share\...
    if path.starts_with(r"\\") {
        let rest = path.trim_start_matches('\\').replace('\\', "/");
        if rest.is_empty() {
            return Err(VlcError::InvalidArg("invalid UNC path".into()));
        }
        let mut parts = rest.splitn(2, '/');
        let host = parts.next().unwrap_or("");
        let tail = parts.next().unwrap_or("");
        let encoded_tail = encode_slash_separated(tail);
        if encoded_tail.is_empty() {
            return Ok(format!("{scheme}://{host}"));
        }
        return Ok(format!("{scheme}://{host}/{encoded_tail}"));
    }

    // Windows drive path: X:\... or X:/...
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        let rest = path[2..].replace('\\', "/");
        let trimmed = rest.trim_start_matches('/');
        let encoded_tail = encode_slash_separated(trimmed);
        return Ok(format!("{scheme}:///{drive}:/{encoded_tail}"));
    }

    // Standard POSIX absolute or relative path
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        let encoded = encode_slash_separated(&normalized[1..]);
        Ok(format!("{scheme}:///{encoded}"))
    } else {
        let encoded = encode_slash_separated(&normalized);
        Ok(format!("{scheme}:///{encoded}"))
    }
}

fn encode_slash_separated(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (idx, seg) in s.split('/').enumerate() {
        if idx > 0 {
            out.push('/');
        }
        out.push_str(&vlc_uri_encode(seg));
    }
    out
}

/// Maps an `EntryFileKind` (`st.st_mode & S_IFMT`) to `ItemType`, respecting
/// `list-special-files`. Returns `None` if the entry should be ignored.
pub fn classify_file_kind(kind: EntryFileKind, special_files: bool) -> Option<ItemType> {
    match kind {
        EntryFileKind::BlockDevice => {
            if special_files {
                Some(ItemType::Disc)
            } else {
                None
            }
        }
        EntryFileKind::CharDevice => {
            if special_files {
                Some(ItemType::Card)
            } else {
                None
            }
        }
        EntryFileKind::Fifo => {
            if special_files {
                Some(ItemType::Stream)
            } else {
                None
            }
        }
        EntryFileKind::Regular => Some(ItemType::File),
        EntryFileKind::Directory => Some(ItemType::Directory),
        // S_IFLNK cannot occur while following symbolic links; S_IFSOCK cannot be opened.
        EntryFileKind::Symlink | EntryFileKind::Socket | EntryFileKind::Other => None,
    }
}

/// Fallback directory control handler (`access_vaDirectoryControlHelper`).
pub fn access_va_directory_control_helper(
    _access: &DirectoryStream,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamQuery::CanSeek
        | StreamQuery::CanFastSeek
        | StreamQuery::CanPause
        | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
        StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_DIRECTORY_PTS_DELAY)),
        StreamQuery::IsDirectory => Ok(StreamControlValue::Bool(true)),
        StreamQuery::GetType => Ok(StreamControlValue::ItemType(ItemType::Directory)),
    }
}

/// Control query handler (`DirControl`).
pub fn dir_control(
    access: &DirectoryStream,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    match query {
        StreamQuery::GetType => Ok(StreamControlValue::ItemType(ItemType::Directory)),
        other => access_va_directory_control_helper(access, other),
    }
}

/// Initializes the directory access with an open `VlcDir` (`DirInit`).
pub fn dir_init(access: &mut DirectoryStream, dir: VlcDir) -> VlcResult<()> {
    let base_uri = if access.name == "fd" {
        let loc = access
            .location
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing fd location".into()))?;
        format!("fd://{loc}")
    } else {
        let fp = access
            .filepath
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing directory filepath".into()))?;
        let fp_str = fp
            .to_str()
            .ok_or_else(|| VlcError::InvalidArg("non-UTF-8 directory path".into()))?;
        vlc_path2uri(fp_str, Some("file"))?
    };

    if base_uri.is_empty() {
        return Err(VlcError::NoMem);
    }

    let last_char = base_uri.chars().last();
    let need_separator = match last_char {
        Some('/') => false,
        Some('\\') if cfg!(windows) => false,
        _ => true,
    };

    access.sys = Some(AccessSys {
        base_uri,
        need_separator,
        dir: Some(dir),
    });
    Ok(())
}

/// Opens the directory access (`DirOpen`).
pub fn dir_open(access: &mut DirectoryStream) -> VlcResult<()> {
    let filepath = access
        .filepath
        .as_ref()
        .ok_or_else(|| VlcError::Generic("no filepath specified for directory access".into()))?
        .clone();
    let dir = VlcDir::open(&filepath)?;
    dir_init(access, dir)
}

/// Closes the directory access and releases its `VlcDir` handle (`DirClose`).
pub fn dir_close(access: &mut DirectoryStream) {
    if let Some(mut sys) = access.sys.take() {
        sys.dir.take();
    }
}

/// Reads all entries from the open directory into `node` (`DirRead`).
pub fn dir_read(access: &mut DirectoryStream, node: &mut InputItemNode) -> VlcResult<()> {
    let special_files = access.list_special_files;
    let sys = access
        .sys
        .as_mut()
        .ok_or_else(|| VlcError::Generic("directory access not initialized".into()))?;
    let dir = sys
        .dir
        .as_mut()
        .ok_or_else(|| VlcError::Generic("directory stream already closed".into()))?;

    let sep = if sys.need_separator { "/" } else { "" };
    let base_uri = sys.base_uri.clone();

    let mut rdh = VlcReaddirHelper::init(node);
    let mut result: VlcResult<()> = Ok(());

    while result.is_ok() {
        let Some(entry) = dir.next_entry() else {
            break;
        };

        let Some(item_type) = classify_file_kind(entry.kind, special_files) else {
            continue;
        };

        let encoded = vlc_uri_encode(&entry.name);
        let uri = format!("{base_uri}{sep}{encoded}");

        match rdh.add_item(&uri, None, &entry.name, item_type, ItemNetType::Unknown) {
            Ok(Some(item)) => {
                if let (Some(mtime), Some(size)) = (entry.mtime, entry.size)
                    && mtime >= 0
                    && size >= 0
                {
                    item.add_stat("mtime", mtime);
                    item.add_stat("size", size);
                }
            }
            Ok(None) => {}
            Err(err) => {
                result = Err(err);
            }
        }
    }

    rdh.finish(result.is_ok());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uri_encode_and_path2uri() {
        assert_eq!(vlc_uri_encode("hello world~1_2.mp4"), "hello%20world~1_2.mp4");
        assert_eq!(vlc_uri_encode("a+b&c%d"), "a%2Bb%26c%25d");

        assert_eq!(
            vlc_path2uri("/media/my videos/clip 1.mkv", Some("file")).unwrap(),
            "file:///media/my%20videos/clip%201.mkv"
        );
        assert_eq!(
            vlc_path2uri(r"C:\Users\Alice\My Music", Some("file")).unwrap(),
            "file:///C:/Users/Alice/My%20Music"
        );
        assert_eq!(
            vlc_path2uri(r"\\nas\media\folder name", Some("file")).unwrap(),
            "file://nas/media/folder%20name"
        );
        assert!(vlc_path2uri("", Some("file")).is_err());
    }

    #[test]
    fn test_classify_file_kind_special_files() {
        assert_eq!(classify_file_kind(EntryFileKind::Regular, false), Some(ItemType::File));
        assert_eq!(classify_file_kind(EntryFileKind::Directory, false), Some(ItemType::Directory));
        assert_eq!(classify_file_kind(EntryFileKind::Socket, true), None);
        assert_eq!(classify_file_kind(EntryFileKind::Symlink, true), None);

        assert_eq!(classify_file_kind(EntryFileKind::BlockDevice, false), None);
        assert_eq!(classify_file_kind(EntryFileKind::CharDevice, false), None);
        assert_eq!(classify_file_kind(EntryFileKind::Fifo, false), None);

        assert_eq!(
            classify_file_kind(EntryFileKind::BlockDevice, true),
            Some(ItemType::Disc)
        );
        assert_eq!(
            classify_file_kind(EntryFileKind::CharDevice, true),
            Some(ItemType::Card)
        );
        assert_eq!(
            classify_file_kind(EntryFileKind::Fifo, true),
            Some(ItemType::Stream)
        );
    }

    #[test]
    fn test_dir_init_fd_and_control() {
        let mut stream = DirectoryStream::new_fd("42");
        let dir = VlcDir::from_entries(vec![
            DirEntryInfo {
                name: "track #1.flac".to_string(),
                kind: EntryFileKind::Regular,
                mtime: Some(1_700_000_000),
                size: Some(4096),
            },
            DirEntryInfo {
                name: "sub dir".to_string(),
                kind: EntryFileKind::Directory,
                mtime: Some(1_700_000_100),
                size: Some(0),
            },
            DirEntryInfo {
                name: "pipe0".to_string(),
                kind: EntryFileKind::Fifo,
                mtime: Some(10),
                size: Some(0),
            },
            DirEntryInfo {
                name: ".".to_string(),
                kind: EntryFileKind::Directory,
                mtime: Some(10),
                size: Some(0),
            },
        ]);

        dir_init(&mut stream, dir).unwrap();
        assert_eq!(
            dir_control(&stream, StreamQuery::GetType).unwrap(),
            StreamControlValue::ItemType(ItemType::Directory)
        );
        assert_eq!(
            dir_control(&stream, StreamQuery::IsDirectory).unwrap(),
            StreamControlValue::Bool(true)
        );

        let mut node = InputItemNode::new("root");
        dir_read(&mut stream, &mut node).unwrap();
        assert!(node.finalized);
        assert!(node.success);
        assert_eq!(node.children.len(), 2);

        assert_eq!(node.children[0].uri, "fd://42/track%20%231.flac");
        assert_eq!(node.children[0].item_type, ItemType::File);
        assert_eq!(node.children[0].stats.get("mtime"), Some(&1_700_000_000));
        assert_eq!(node.children[0].stats.get("size"), Some(&4096));

        assert_eq!(node.children[1].uri, "fd://42/sub%20dir");
        assert_eq!(node.children[1].item_type, ItemType::Directory);

        dir_close(&mut stream);
        assert!(stream.sys.is_none());
    }

    #[test]
    fn test_dir_open_real_temp_directory() {
        let mut dir_path = std::env::temp_dir();
        dir_path.push(format!("vlc_rust_dir_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir_path);
        fs::create_dir_all(&dir_path).unwrap();
        let file_path = dir_path.join("sample video.mp4");
        fs::write(&file_path, b"ftypisom").unwrap();

        let mut stream = DirectoryStream::new(&dir_path);
        dir_open(&mut stream).unwrap();

        let mut node = InputItemNode::new("temp");
        dir_read(&mut stream, &mut node).unwrap();
        assert_eq!(node.children.len(), 1);
        assert_eq!(node.children[0].name, "sample video.mp4");
        assert_eq!(node.children[0].item_type, ItemType::File);
        assert!(node.children[0].uri.ends_with("/sample%20video.mp4"));
        assert_eq!(node.children[0].stats.get("size"), Some(&8));

        dir_close(&mut stream);
        let _ = fs::remove_dir_all(&dir_path);
    }
}
