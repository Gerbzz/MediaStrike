//! Pure-Rust port of `videolan/vlc`: `modules/misc/medialibrary/fs/directory.cpp`.
//!
//! Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// VLC status code indicating success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// VLC status code indicating a generic error (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// VLC status code indicating operation timeout (`VLC_ETIMEOUT`).
pub const VLC_ETIMEOUT: i32 = -6;

/// Preparser task type flag (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;

/// Preparser option requesting subitems discovery (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x02;

/// Input item option flag marking an option as trusted (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x01;

/// Relationship of a linked file to a primary media file (`IFile::LinkedFileType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LinkedFileType {
    #[default]
    None,
    Subtitles,
    SoundTrack,
    Thumbnail,
    Attachment,
    Disc,
}

/// Media item category (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Attached slave track type (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SlaveType {
    Subtitle,
    Generic,
}

/// Slave attachment metadata (`input_item_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
}

impl InputItemSlave {
    pub fn new(uri: impl Into<String>, slave_type: SlaveType) -> Self {
        Self {
            uri: uri.into(),
            slave_type,
        }
    }
}

/// Input media item descriptor (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub options: Vec<(String, u32)>,
    pub slaves: Vec<InputItemSlave>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type: InputItemType::Unknown,
            options: Vec::new(),
            slaves: Vec::new(),
        }
    }

    pub fn with_type(
        uri: impl Into<String>,
        name: impl Into<String>,
        item_type: InputItemType,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type,
            options: Vec::new(),
            slaves: Vec::new(),
        }
    }

    /// Appends an input option (`input_item_AddOption`).
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push((option.into(), flags));
    }

    /// Attaches a slave item (subtitles or external audio track).
    pub fn add_slave(&mut self, slave: InputItemSlave) {
        self.slaves.push(slave);
    }
}

/// Tree node returned by preparser subtree callbacks (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItemNode {
    pub item: Option<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: Option<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn with_children(item: Option<InputItem>, children: Vec<InputItemNode>) -> Self {
        Self { item, children }
    }
}

/// File stat metadata produced by `vlc_stat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FileStatInfo {
    pub size: u64,
    pub last_modification_date: i64,
}

/// Media library file interface (`medialibrary::fs::IFile`).
pub trait IFile: Send + Sync {
    fn mrl(&self) -> &str;
    fn name(&self) -> &str;
    fn extension(&self) -> &str;
    fn linked_with(&self) -> &str;
    fn linked_type(&self) -> LinkedFileType;
    fn is_network(&self) -> bool;
    fn size(&self) -> u64;
    fn last_modification_date(&self) -> i64;
}

/// Media library storage device interface (`medialibrary::fs::IDevice`).
pub trait IDevice: Send + Sync {
    fn uuid(&self) -> &str;
    fn scheme(&self) -> &str;
    fn is_removable(&self) -> bool;
    fn is_present(&self) -> bool;
    fn mountpoints(&self) -> Vec<String>;
}

/// Concrete media library file entry (`vlc::medialibrary::SDFile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdFile {
    mrl: String,
    name: String,
    extension: String,
    linked_file: String,
    linked_type: LinkedFileType,
    is_network: bool,
    size: u64,
    last_modification_date: i64,
}

impl SdFile {
    /// Creates an unlinked `SdFile` (`SDFile::SDFile(mrl, size, lastModificationDate)`).
    pub fn new(mrl: impl Into<String>, size: u64, last_modification_date: i64) -> Self {
        let mrl = mrl.into();
        let name = extract_file_name(&mrl).to_string();
        let extension = extract_extension(&name).to_string();
        let is_network = !mrl.starts_with("file://");
        Self {
            mrl,
            name,
            extension,
            linked_file: String::new(),
            linked_type: LinkedFileType::None,
            is_network,
            size,
            last_modification_date,
        }
    }

    /// Creates a linked `SdFile` (`SDFile::SDFile(mrl, fType, linkedFile, size, lastModificationDate)`).
    pub fn new_linked(
        mrl: impl Into<String>,
        linked_type: LinkedFileType,
        linked_file: impl Into<String>,
        size: u64,
        last_modification_date: i64,
    ) -> Self {
        let mrl = mrl.into();
        let name = extract_file_name(&mrl).to_string();
        let extension = extract_extension(&name).to_string();
        let is_network = !mrl.starts_with("file://");
        Self {
            mrl,
            name,
            extension,
            linked_file: linked_file.into(),
            linked_type,
            is_network,
            size,
            last_modification_date,
        }
    }
}

impl IFile for SdFile {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn extension(&self) -> &str {
        &self.extension
    }

    fn linked_with(&self) -> &str {
        &self.linked_file
    }

    fn linked_type(&self) -> LinkedFileType {
        self.linked_type
    }

    fn is_network(&self) -> bool {
        self.is_network
    }

    fn size(&self) -> u64 {
        self.size
    }

    fn last_modification_date(&self) -> i64 {
        self.last_modification_date
    }
}

/// Preparser abstraction corresponding to `vlc_preparser_t` + `vlc_preparser_Submit`.
pub trait Preparser: Send + Sync {
    /// Submits `media` for synchronous/callback-driven directory parsing.
    ///
    /// Implementations must invoke `req.on_parser_subtree_added` (if subitems are
    /// discovered) and `req.on_parser_ended` before or asynchronously while
    /// `req.wait_for_probe()` is waiting, returning `VLC_SUCCESS` if submission
    /// succeeded.
    fn submit(&self, media: &InputItem, options: u32, req: &MetadataRequest) -> i32;
}

/// Filesystem factory services required by `SDDirectory` (`SDFileSystemFactory`).
pub trait SdFileSystemBackend: Send + Sync {
    fn is_network_file_system(&self) -> bool;
    fn create_device_from_mrl(&self, mrl: &str) -> Option<Arc<dyn IDevice>>;
    fn preparser(&self) -> Option<Arc<dyn Preparser>>;

    /// Stats a local file path (`vlc_stat`). Defaults to `std::fs::metadata`.
    fn stat_file(&self, path: &Path) -> io::Result<FileStatInfo> {
        default_stat_file(path)
    }
}

#[derive(Debug, Default)]
struct MetadataRequestState {
    status: i32,
    probe: bool,
    children: Vec<InputItem>,
}

/// Synchronization context for preparser callbacks (`struct metadata_request`).
#[derive(Debug, Default)]
pub struct MetadataRequest {
    state: Mutex<MetadataRequestState>,
    cond: Condvar,
}

impl MetadataRequest {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MetadataRequestState {
                status: VLC_EGENERIC,
                probe: false,
                children: Vec::new(),
            }),
            cond: Condvar::new(),
        }
    }

    /// Callback invoked when preparsing completes (`onParserEnded`).
    pub fn on_parser_ended(&self, status: i32) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.status = status;
        guard.probe = true;
        self.cond.notify_one();
    }

    /// Callback invoked when preparser discovers child nodes (`onParserSubtreeAdded`).
    ///
    /// Upstream assumes a flat subtree (`child->i_children == 0`) and collects
    /// every valid child item.
    pub fn on_parser_subtree_added(&self, subtree: &InputItemNode) -> VlcResult<()> {
        let mut collected = Vec::with_capacity(subtree.children.len());
        for child in &subtree.children {
            if !child.children.is_empty() {
                return Err(VlcError::InvalidArg(
                    "SDDirectory expects a flat preparser subtree".to_string(),
                ));
            }
            if let Some(item) = &child.item {
                collected.push(item.clone());
            }
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.children.extend(collected);
        Ok(())
    }

    /// Blocks until `on_parser_ended` marks `probe = true`.
    pub fn wait_for_probe(&self) -> (i32, Vec<InputItem>) {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut guard = self
            .cond
            .wait_while(guard, |state| !state.probe)
            .unwrap_or_else(|e| e.into_inner());
        let children = std::mem::take(&mut guard.children);
        (guard.status, children)
    }
}

#[derive(Default)]
struct SdDirectoryCache {
    read_done: bool,
    files: Vec<Arc<SdFile>>,
    dirs: Vec<Arc<SdDirectory>>,
    device: Option<Arc<dyn IDevice>>,
}

/// Media library network/local directory (`vlc::medialibrary::SDDirectory`).
pub struct SdDirectory {
    mrl: String,
    fs: Arc<dyn SdFileSystemBackend>,
    cache: Mutex<SdDirectoryCache>,
}

impl SdDirectory {
    /// Constructs an `SdDirectory`, ensuring `mrl` ends with `'/'`.
    pub fn new(mrl: impl Into<String>, fs: Arc<dyn SdFileSystemBackend>) -> Self {
        let mut mrl = mrl.into();
        if !mrl.ends_with('/') {
            mrl.push('/');
        }
        Self {
            mrl,
            fs,
            cache: Mutex::new(SdDirectoryCache::default()),
        }
    }

    /// Returns the directory's normalized MRL (`SDDirectory::mrl`).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Lazily reads and returns all files in this directory (`SDDirectory::files`).
    pub fn files(&self) -> VlcResult<Vec<Arc<SdFile>>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if !cache.read_done {
            self.read_into(&mut cache)?;
        }
        Ok(cache.files.clone())
    }

    /// Lazily reads and returns all subdirectories (`SDDirectory::dirs`).
    pub fn dirs(&self) -> VlcResult<Vec<Arc<SdDirectory>>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if !cache.read_done {
            self.read_into(&mut cache)?;
        }
        Ok(cache.dirs.clone())
    }

    /// Lazily resolves the storage device owning this directory (`SDDirectory::device`).
    pub fn device(&self) -> Option<Arc<dyn IDevice>> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.device.is_none() {
            cache.device = self.fs.create_device_from_mrl(self.mrl());
        }
        cache.device.clone()
    }

    /// Looks up a file by MRL (comparing by file name to tolerate multiple mountpoints).
    pub fn file(&self, mrl: &str) -> VlcResult<Arc<SdFile>> {
        let fs = self.files()?;
        let file_name = extract_file_name(mrl);
        fs.into_iter()
            .find(|f| f.name() == file_name)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "File '{mrl}' was not found in directory '{}'",
                    self.mrl
                ))
            })
    }

    /// Returns `true` if a file with `file_name` exists in this directory (`SDDirectory::contains`).
    pub fn contains(&self, file_name: &str) -> VlcResult<bool> {
        let fs = self.files()?;
        Ok(fs.iter().any(|f| f.name() == file_name))
    }

    fn request_metadata_sync(&self, media: &InputItem) -> VlcResult<(bool, Vec<InputItem>)> {
        let Some(preparser) = self.fs.preparser() else {
            return Ok((false, Vec::new()));
        };

        let options = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS;
        let req = MetadataRequest::new();
        if preparser.submit(media, options, &req) != VLC_SUCCESS {
            return Ok((false, Vec::new()));
        }

        let (status, children) = req.wait_for_probe();
        if status == VLC_ETIMEOUT {
            return Err(VlcError::Timeout);
        }
        Ok((status == VLC_SUCCESS, children))
    }

    fn read_into(&self, cache: &mut SdDirectoryCache) -> VlcResult<()> {
        let mut media = InputItem::new(&self.mrl, &self.mrl);
        media.add_option("show-hiddenfiles", VLC_INPUT_OPTION_TRUSTED);
        media.add_option("ignore-filetypes=''", VLC_INPUT_OPTION_TRUSTED);
        media.add_option("sub-autodetect-fuzzy=2", VLC_INPUT_OPTION_TRUSTED);

        let (status, children) = self.request_metadata_sync(&media)?;
        if !status {
            return Err(VlcError::Io(
                "Failed to browse directory: Unknown error".to_string(),
            ));
        }

        let mut parsed_files = Vec::new();
        let mut parsed_dirs = Vec::new();

        for item in children {
            match item.item_type {
                InputItemType::Directory => {
                    parsed_dirs.push(Arc::new(SdDirectory::new(item.uri, Arc::clone(&self.fs))));
                }
                InputItemType::File => {
                    self.add_file(
                        &mut parsed_files,
                        item.uri.clone(),
                        LinkedFileType::None,
                        String::new(),
                    )?;
                    for slave in &item.slaves {
                        let linked_type = match slave.slave_type {
                            SlaveType::Generic => LinkedFileType::SoundTrack,
                            SlaveType::Subtitle => LinkedFileType::Subtitles,
                        };
                        self.add_file(
                            &mut parsed_files,
                            slave.uri.clone(),
                            linked_type,
                            item.uri.clone(),
                        )?;
                    }
                }
                _ => {}
            }
        }

        cache.files = parsed_files;
        cache.dirs = parsed_dirs;
        cache.read_done = true;
        Ok(())
    }

    fn add_file(
        &self,
        files: &mut Vec<Arc<SdFile>>,
        mrl: String,
        f_type: LinkedFileType,
        linked_file: String,
    ) -> VlcResult<()> {
        let mut last_modification_date = 0i64;
        let mut file_size = 0u64;

        if !self.fs.is_network_file_system() {
            let path = vlc_uri2path(&mrl).ok_or_else(|| {
                VlcError::Io(format!("Failed to get file info: invalid file URI '{mrl}'"))
            })?;
            match self.fs.stat_file(&path) {
                Ok(stat) => {
                    last_modification_date = stat.last_modification_date;
                    file_size = stat.size;
                }
                Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
                    return Ok(());
                }
                Err(err) => {
                    return Err(VlcError::Io(format!("Failed to get file info: {err}")));
                }
            }
        }

        let file = if f_type == LinkedFileType::None {
            SdFile::new(mrl, file_size, last_modification_date)
        } else {
            SdFile::new_linked(mrl, f_type, linked_file, file_size, last_modification_date)
        };
        files.push(Arc::new(file));
        Ok(())
    }
}

/// Extracts the terminal file name component from a path or MRL (`utils::fileName`).
pub fn extract_file_name(file_path: &str) -> &str {
    let pos = if cfg!(windows) {
        file_path.rfind(['/', '\\'])
    } else {
        file_path.rfind('/')
    };
    match pos {
        Some(idx) => &file_path[idx + 1..],
        None => file_path,
    }
}

/// Extracts the extension without leading dot from a file name (`utils::extension`).
pub fn extract_extension(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(idx) => &file_name[idx + 1..],
        None => "",
    }
}

/// Converts a `file://` URI into a local filesystem path (`vlc_uri2path`).
pub fn vlc_uri2path(uri: &str) -> Option<PathBuf> {
    let rest = strip_file_scheme(uri)?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);

    let (authority, raw_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => return None,
    };

    if !authority.is_empty() && !authority.eq_ignore_ascii_case("localhost") {
        return None;
    }

    let decoded = percent_decode(raw_path)?;
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes.len() == 3 || bytes[3] == b'/')
    {
        return Some(PathBuf::from(&decoded[1..]));
    }
    Some(PathBuf::from(decoded))
}

fn strip_file_scheme(uri: &str) -> Option<&str> {
    let prefix = uri.get(..7)?;
    if prefix.eq_ignore_ascii_case("file://") {
        Some(&uri[7..])
    } else {
        None
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            let decoded_byte = (hi << 4) | lo;
            if decoded_byte == 0 {
                return None;
            }
            out.push(decoded_byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn default_stat_file(path: &Path) -> io::Result<FileStatInfo> {
    let meta = std::fs::metadata(path)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| match t.duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).ok(),
            Err(e) => i64::try_from(e.duration().as_secs())
                .ok()
                .map(|s| -s),
        })
        .unwrap_or(0);
    Ok(FileStatInfo {
        size: meta.len(),
        last_modification_date: mtime,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct StubDevice {
        uuid: String,
    }

    impl IDevice for StubDevice {
        fn uuid(&self) -> &str {
            &self.uuid
        }
        fn scheme(&self) -> &str {
            "smb://"
        }
        fn is_removable(&self) -> bool {
            false
        }
        fn is_present(&self) -> bool {
            true
        }
        fn mountpoints(&self) -> Vec<String> {
            vec!["smb://nas/media/".to_string()]
        }
    }

    struct MockPreparser {
        submit_calls: AtomicUsize,
        submit_result: i32,
        end_status: i32,
        subtree: Option<InputItemNode>,
        last_options: Mutex<Vec<(String, u32)>>,
        last_flags: Mutex<u32>,
    }

    impl MockPreparser {
        fn ok(subtree: InputItemNode) -> Self {
            Self {
                submit_calls: AtomicUsize::new(0),
                submit_result: VLC_SUCCESS,
                end_status: VLC_SUCCESS,
                subtree: Some(subtree),
                last_options: Mutex::new(Vec::new()),
                last_flags: Mutex::new(0),
            }
        }
    }

    impl Preparser for MockPreparser {
        fn submit(&self, media: &InputItem, options: u32, req: &MetadataRequest) -> i32 {
            self.submit_calls.fetch_add(1, Ordering::SeqCst);
            *self.last_options.lock().unwrap() = media.options.clone();
            *self.last_flags.lock().unwrap() = options;
            if self.submit_result != VLC_SUCCESS {
                return self.submit_result;
            }
            if let Some(tree) = &self.subtree {
                let _ = req.on_parser_subtree_added(tree);
            }
            req.on_parser_ended(self.end_status);
            VLC_SUCCESS
        }
    }

    struct MockFsBackend {
        is_network: bool,
        preparser: Option<Arc<dyn Preparser>>,
        stats: Mutex<HashMap<PathBuf, Result<FileStatInfo, io::ErrorKind>>>,
    }

    impl MockFsBackend {
        fn network(preparser: Option<Arc<dyn Preparser>>) -> Arc<Self> {
            Arc::new(Self {
                is_network: true,
                preparser,
                stats: Mutex::new(HashMap::new()),
            })
        }

        fn local(
            preparser: Option<Arc<dyn Preparser>>,
            stats: HashMap<PathBuf, Result<FileStatInfo, io::ErrorKind>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                is_network: false,
                preparser,
                stats: Mutex::new(stats),
            })
        }
    }

    impl SdFileSystemBackend for MockFsBackend {
        fn is_network_file_system(&self) -> bool {
            self.is_network
        }

        fn create_device_from_mrl(&self, _mrl: &str) -> Option<Arc<dyn IDevice>> {
            Some(Arc::new(StubDevice {
                uuid: "dev-uuid-1".to_string(),
            }))
        }

        fn preparser(&self) -> Option<Arc<dyn Preparser>> {
            self.preparser.clone()
        }

        fn stat_file(&self, path: &Path) -> io::Result<FileStatInfo> {
            let map = self.stats.lock().unwrap();
            match map.get(path) {
                Some(Ok(info)) => Ok(*info),
                Some(Err(kind)) => Err(io::Error::new(*kind, "mock stat failure")),
                None => Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
            }
        }
    }

    #[test]
    fn constructor_normalizes_trailing_slash() {
        let fs: Arc<dyn SdFileSystemBackend> = MockFsBackend::network(None);
        let dir_no_slash = SdDirectory::new("smb://nas/media", Arc::clone(&fs));
        assert_eq!(dir_no_slash.mrl(), "smb://nas/media/");

        let dir_with_slash = SdDirectory::new("smb://nas/media/", Arc::clone(&fs));
        assert_eq!(dir_with_slash.mrl(), "smb://nas/media/");

        let empty_dir = SdDirectory::new("", fs);
        assert_eq!(empty_dir.mrl(), "/");
    }

    #[test]
    fn read_populates_files_dirs_slaves_and_caches() {
        let mut movie = InputItem::with_type(
            "smb://nas/media/movie.mkv",
            "movie.mkv",
            InputItemType::File,
        );
        movie.add_slave(InputItemSlave::new(
            "smb://nas/media/movie.srt",
            SlaveType::Subtitle,
        ));
        movie.add_slave(InputItemSlave::new(
            "smb://nas/media/movie.ac3",
            SlaveType::Generic,
        ));
        let subdir =
            InputItem::with_type("smb://nas/media/extras", "extras", InputItemType::Directory);
        let subtree = InputItemNode::with_children(
            None,
            vec![
                InputItemNode::new(Some(movie)),
                InputItemNode::new(Some(subdir)),
            ],
        );

        let preparser = Arc::new(MockPreparser::ok(subtree));
        let fs = MockFsBackend::network(Some(Arc::clone(&preparser) as Arc<dyn Preparser>));
        let dir = SdDirectory::new("smb://nas/media", fs);

        let files = dir.files().expect("files read succeeds");
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].name(), "movie.mkv");
        assert_eq!(files[0].extension(), "mkv");
        assert_eq!(files[0].linked_type(), LinkedFileType::None);
        assert!(files[0].is_network());

        assert_eq!(files[1].name(), "movie.srt");
        assert_eq!(files[1].linked_type(), LinkedFileType::Subtitles);
        assert_eq!(files[1].linked_with(), "smb://nas/media/movie.mkv");

        assert_eq!(files[2].name(), "movie.ac3");
        assert_eq!(files[2].linked_type(), LinkedFileType::SoundTrack);
        assert_eq!(files[2].linked_with(), "smb://nas/media/movie.mkv");

        let dirs = dir.dirs().expect("dirs read succeeds");
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0].mrl(), "smb://nas/media/extras/");
        assert_eq!(preparser.submit_calls.load(Ordering::SeqCst), 1);

        // Verify filename-only matching across different mountpoint MRLs.
        let found = dir.file("smb://other-mount/movie.srt").unwrap();
        assert_eq!(found.name(), "movie.srt");
        assert!(dir.contains("movie.ac3").unwrap());
        assert!(!dir.contains("missing.mp4").unwrap());
        assert!(matches!(
            dir.file("smb://nas/media/missing.mp4"),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(
            *preparser.last_flags.lock().unwrap(),
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS
        );
        assert_eq!(
            *preparser.last_options.lock().unwrap(),
            vec![
                ("show-hiddenfiles".to_string(), VLC_INPUT_OPTION_TRUSTED),
                ("ignore-filetypes=''".to_string(), VLC_INPUT_OPTION_TRUSTED),
                ("sub-autodetect-fuzzy=2".to_string(), VLC_INPUT_OPTION_TRUSTED),
            ]
        );
        assert_eq!(dir.device().unwrap().uuid(), "dev-uuid-1");
    }

    #[test]
    fn preparser_timeout_and_error_mapping() {
        let timeout_preparser = Arc::new(MockPreparser {
            submit_calls: AtomicUsize::new(0),
            submit_result: VLC_SUCCESS,
            end_status: VLC_ETIMEOUT,
            subtree: None,
            last_options: Mutex::new(Vec::new()),
            last_flags: Mutex::new(0),
        });
        let dir_timeout = SdDirectory::new(
            "smb://nas/slow",
            MockFsBackend::network(Some(timeout_preparser)),
        );
        assert_eq!(dir_timeout.files().unwrap_err(), VlcError::Timeout);

        let fail_preparser = Arc::new(MockPreparser {
            submit_calls: AtomicUsize::new(0),
            submit_result: VLC_SUCCESS,
            end_status: VLC_EGENERIC,
            subtree: None,
            last_options: Mutex::new(Vec::new()),
            last_flags: Mutex::new(0),
        });
        let dir_fail = SdDirectory::new(
            "smb://nas/broken",
            MockFsBackend::network(Some(fail_preparser)),
        );
        assert!(matches!(dir_fail.files(), Err(VlcError::Io(_))));

        let dir_no_preparser = SdDirectory::new("smb://nas/none", MockFsBackend::network(None));
        assert!(matches!(dir_no_preparser.dirs(), Err(VlcError::Io(_))));
    }

    #[test]
    fn local_fs_stat_and_eacces_skip() {
        let ok_item = InputItem::with_type(
            "file:///tmp/media/track%2001.flac",
            "track 01.flac",
            InputItemType::File,
        );
        let denied_item = InputItem::with_type(
            "file:///tmp/media/secret.flac",
            "secret.flac",
            InputItemType::File,
        );
        let subtree = InputItemNode::with_children(
            None,
            vec![
                InputItemNode::new(Some(ok_item)),
                InputItemNode::new(Some(denied_item)),
            ],
        );

        let mut stats = HashMap::new();
        stats.insert(
            PathBuf::from("/tmp/media/track 01.flac"),
            Ok(FileStatInfo {
                size: 4_096,
                last_modification_date: 1_700_000_000,
            }),
        );
        stats.insert(
            PathBuf::from("/tmp/media/secret.flac"),
            Err(io::ErrorKind::PermissionDenied),
        );

        let preparser = Arc::new(MockPreparser::ok(subtree));
        let fs = MockFsBackend::local(Some(preparser), stats);
        let dir = SdDirectory::new("file:///tmp/media", fs);

        let files = dir.files().expect("EACCES entry skipped cleanly");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].mrl(), "file:///tmp/media/track%2001.flac");
        assert_eq!(files[0].name(), "track%2001.flac");
        assert_eq!(files[0].size(), 4_096);
        assert_eq!(files[0].last_modification_date(), 1_700_000_000);
        assert!(!files[0].is_network());
        assert_eq!(
            dir.file("file:///other/track%2001.flac").unwrap().size(),
            4_096
        );
    }

    #[test]
    fn uri_to_path_and_flat_subtree_check() {
        assert_eq!(
            vlc_uri2path("file:///var/media/my%20film.mkv"),
            Some(PathBuf::from("/var/media/my film.mkv"))
        );
        assert_eq!(
            vlc_uri2path("file://localhost/var/media/a.mp3"),
            Some(PathBuf::from("/var/media/a.mp3"))
        );
        assert_eq!(
            vlc_uri2path("file:///C:/Videos/clip.mp4"),
            Some(PathBuf::from("C:/Videos/clip.mp4"))
        );
        assert_eq!(vlc_uri2path("file://remote-host/share/clip.mp4"), None);
        assert_eq!(vlc_uri2path("https://example.com/clip.mp4"), None);

        let nested = InputItemNode::with_children(
            None,
            vec![InputItemNode::with_children(
                Some(InputItem::new("file:///a", "a")),
                vec![InputItemNode::new(Some(InputItem::new("file:///a/b", "b")))],
            )],
        );
        let req = MetadataRequest::new();
        assert!(matches!(
            req.on_parser_subtree_added(&nested),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
