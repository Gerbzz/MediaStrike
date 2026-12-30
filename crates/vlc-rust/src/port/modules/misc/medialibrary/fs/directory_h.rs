//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/directory.h`.
//!
//! Media library network/SD directory abstraction (`SDDirectory`) and its
//! supporting filesystem interfaces (`IDirectory`, `IFile`, `IDevice`,
//! `InputItemPtr`).
//!
//! Upstream provenance:
//! - Original file: `modules/misc/medialibrary/fs/directory.h`
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later, as distributed with `videolan/vlc`.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Linked auxiliary file classification (`medialibrary::fs::IFile::LinkedFileType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LinkedFileType {
    #[default]
    None,
    Subtitles,
    SoundTrack,
}

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Net,
    Playlist,
    Node,
}

/// Attached slave classification (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SlaveType {
    #[default]
    Subtitle,
    Generic,
}

/// Attached slave media descriptor (`input_item_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
    pub priority: u8,
}

impl InputItemSlave {
    pub fn new(uri: impl Into<String>, slave_type: SlaveType, priority: u8) -> Self {
        Self {
            uri: uri.into(),
            slave_type,
            priority,
        }
    }
}

/// Pure-Rust representation of VLC's `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub slaves: Vec<InputItemSlave>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>, item_type: InputItemType) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            item_type,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            slaves: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    pub fn add_option(&mut self, option: impl Into<String>) {
        self.options.push(option.into());
    }

    pub fn add_slave(&mut self, slave: InputItemSlave) {
        self.slaves.push(slave);
    }
}

/// Shared reference-counted handle mirroring `vlc::medialibrary::InputItemPtr`
/// (`vlc_shared_data_ptr<input_item_t, &input_item_Hold, &input_item_Release>`).
pub type InputItemPtr = Arc<InputItem>;

/// File metadata returned when inspecting a non-network MRL.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FileStat {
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

/// Media library device interface (`medialibrary::fs::IDevice`).
pub trait IDevice: Send + Sync {
    fn uuid(&self) -> &str;
    fn is_removable(&self) -> bool;
    fn is_present(&self) -> bool;
    fn is_network(&self) -> bool;
    fn mountpoints(&self) -> Vec<String>;
    fn scheme(&self) -> &str;
}

/// Media library directory interface (`medialibrary::fs::IDirectory`).
pub trait IDirectory: Send + Sync {
    fn mrl(&self) -> &str;
    fn files(&self) -> VlcResult<Vec<Arc<dyn IFile>>>;
    fn dirs(&self) -> VlcResult<Vec<Arc<dyn IDirectory>>>;
    fn device(&self) -> VlcResult<Option<Arc<dyn IDevice>>>;
    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn IFile>>;
    fn contains(&self, file_name: &str) -> VlcResult<bool>;
}

/// Filesystem factory contract consumed by [`SDDirectory`] (mirroring `SDFileSystemFactory`).
pub trait SDFileSystemFactory: Send + Sync {
    fn scheme(&self) -> &str;
    fn is_network_file_system(&self) -> bool;
    fn create_device_from_mrl(&self, mrl: &str) -> VlcResult<Option<Arc<dyn IDevice>>>;
    fn request_metadata_sync(&self, media: &InputItem) -> VlcResult<Vec<InputItemPtr>>;

    /// Queries size and mtime for a local MRL.
    ///
    /// Returning `Ok(None)` corresponds to `EACCES` (permission denied), where
    /// the entry is skipped rather than failing directory enumeration.
    fn stat_mrl(&self, mrl: &str) -> VlcResult<Option<FileStat>>;
}

/// Concrete `IFile` implementation populated by [`SDDirectory`] (`SDFile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SDFile {
    mrl: String,
    name: String,
    extension: String,
    linked_with: String,
    linked_type: LinkedFileType,
    is_network: bool,
    size: u64,
    last_modification_date: i64,
}

impl SDFile {
    pub fn new(
        mrl: impl Into<String>,
        is_network: bool,
        size: u64,
        last_modification_date: i64,
    ) -> Self {
        Self::with_link(
            mrl,
            LinkedFileType::None,
            String::new(),
            is_network,
            size,
            last_modification_date,
        )
    }

    pub fn with_link(
        mrl: impl Into<String>,
        linked_type: LinkedFileType,
        linked_with: impl Into<String>,
        is_network: bool,
        size: u64,
        last_modification_date: i64,
    ) -> Self {
        let mrl = mrl.into();
        let name = extract_file_name(&mrl).to_owned();
        let extension = extract_extension(&name).to_owned();
        Self {
            mrl,
            name,
            extension,
            linked_with: linked_with.into(),
            linked_type,
            is_network,
            size,
            last_modification_date,
        }
    }
}

impl IFile for SDFile {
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
        &self.linked_with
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

#[derive(Default)]
struct DirectoryCache {
    read_done: bool,
    files: Vec<Arc<dyn IFile>>,
    dirs: Vec<Arc<dyn IDirectory>>,
    device: Option<Arc<dyn IDevice>>,
}

/// Media library network / service-discovery directory (`vlc::medialibrary::SDDirectory`).
pub struct SDDirectory {
    mrl: String,
    fs: Arc<dyn SDFileSystemFactory>,
    cache: Mutex<DirectoryCache>,
}

impl fmt::Debug for SDDirectory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let read_done = self.cache.lock().map(|c| c.read_done).unwrap_or(false);
        f.debug_struct("SDDirectory")
            .field("mrl", &self.mrl)
            .field("scheme", &self.fs.scheme())
            .field("read_done", &read_done)
            .finish()
    }
}

impl SDDirectory {
    /// Constructs a new `SDDirectory` ensuring `mrl` ends with `'/'`.
    pub fn new(mrl: impl Into<String>, fs: Arc<dyn SDFileSystemFactory>) -> Self {
        let mut normalized = mrl.into();
        if !normalized.ends_with('/') {
            normalized.push('/');
        }
        Self {
            mrl: normalized,
            fs,
            cache: Mutex::new(DirectoryCache::default()),
        }
    }

    /// Returns the normalized directory MRL (always trailing-slash terminated).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns whether directory contents have already been read and cached.
    pub fn is_read_done(&self) -> bool {
        self.cache.lock().map(|c| c.read_done).unwrap_or(false)
    }

    /// Returns the files inside this directory, lazily reading on first access.
    pub fn files(&self) -> VlcResult<Vec<Arc<dyn IFile>>> {
        self.ensure_read()?;
        let guard = self
            .cache
            .lock()
            .map_err(|_| VlcError::Generic("SDDirectory cache mutex poisoned".into()))?;
        Ok(guard.files.clone())
    }

    /// Returns the subdirectories inside this directory, lazily reading on first access.
    pub fn dirs(&self) -> VlcResult<Vec<Arc<dyn IDirectory>>> {
        self.ensure_read()?;
        let guard = self
            .cache
            .lock()
            .map_err(|_| VlcError::Generic("SDDirectory cache mutex poisoned".into()))?;
        Ok(guard.dirs.clone())
    }

    /// Returns the backing device for this directory's MRL, caching the lookup.
    pub fn device(&self) -> VlcResult<Option<Arc<dyn IDevice>>> {
        let mut guard = self
            .cache
            .lock()
            .map_err(|_| VlcError::Generic("SDDirectory cache mutex poisoned".into()))?;
        if guard.device.is_none() {
            guard.device = self.fs.create_device_from_mrl(&self.mrl)?;
        }
        Ok(guard.device.clone())
    }

    /// Finds a file in this directory matching the file name of `mrl`.
    pub fn file(&self, mrl: &str) -> VlcResult<Arc<dyn IFile>> {
        let target_name = extract_file_name(mrl);
        let entries = self.files()?;
        entries
            .into_iter()
            .find(|f| f.name() == target_name)
            .ok_or_else(|| {
                VlcError::NotFound(format!("file '{mrl}' not found in '{}'", self.mrl))
            })
    }

    /// Returns `true` if a file with the exact name `file_name` exists in this directory.
    pub fn contains(&self, file_name: &str) -> VlcResult<bool> {
        let entries = self.files()?;
        Ok(entries.iter().any(|f| f.name() == file_name))
    }

    fn ensure_read(&self) -> VlcResult<()> {
        let already_done = self
            .cache
            .lock()
            .map_err(|_| VlcError::Generic("SDDirectory cache mutex poisoned".into()))?
            .read_done;
        if !already_done {
            self.read()?;
        }
        Ok(())
    }

    fn request_metadata_sync(&self, media: &InputItem) -> VlcResult<Vec<InputItemPtr>> {
        self.fs.request_metadata_sync(media)
    }

    fn read(&self) -> VlcResult<()> {
        let mut media = InputItem::new(&self.mrl, &self.mrl, InputItemType::Directory);
        media.add_option("show-hiddenfiles");
        media.add_option("ignore-filetypes=''");
        media.add_option("sub-autodetect-fuzzy=2");

        let children = self.request_metadata_sync(&media)?;

        let mut files = Vec::new();
        let mut dirs: Vec<Arc<dyn IDirectory>> = Vec::new();

        for child in &children {
            match child.item_type {
                InputItemType::Directory => {
                    let sub_dir = SDDirectory::new(child.uri.clone(), Arc::clone(&self.fs));
                    dirs.push(Arc::new(sub_dir));
                }
                InputItemType::File => {
                    self.add_file(
                        &mut files,
                        child.uri.clone(),
                        LinkedFileType::None,
                        String::new(),
                    )?;
                    for slave in &child.slaves {
                        let linked_type = match slave.slave_type {
                            SlaveType::Generic => LinkedFileType::SoundTrack,
                            SlaveType::Subtitle => LinkedFileType::Subtitles,
                        };
                        self.add_file(
                            &mut files,
                            slave.uri.clone(),
                            linked_type,
                            child.uri.clone(),
                        )?;
                    }
                }
                _ => {}
            }
        }

        let mut guard = self
            .cache
            .lock()
            .map_err(|_| VlcError::Generic("SDDirectory cache mutex poisoned".into()))?;
        if !guard.read_done {
            guard.files = files;
            guard.dirs = dirs;
            guard.read_done = true;
        }
        Ok(())
    }

    fn add_file(
        &self,
        out_files: &mut Vec<Arc<dyn IFile>>,
        mrl: String,
        linked_type: LinkedFileType,
        linked_with: String,
    ) -> VlcResult<()> {
        let is_network = self.fs.is_network_file_system();
        let mut last_modification_date = 0i64;
        let mut file_size = 0u64;

        if !is_network {
            match self.fs.stat_mrl(&mrl)? {
                Some(st) => {
                    last_modification_date = st.last_modification_date;
                    file_size = st.size;
                }
                // Matches upstream EACCES handling: skip inaccessible files.
                None => return Ok(()),
            }
        }

        let file = SDFile::with_link(
            mrl,
            linked_type,
            linked_with,
            is_network,
            file_size,
            last_modification_date,
        );
        out_files.push(Arc::new(file));
        Ok(())
    }
}

impl IDirectory for SDDirectory {
    fn mrl(&self) -> &str {
        SDDirectory::mrl(self)
    }

    fn files(&self) -> VlcResult<Vec<Arc<dyn IFile>>> {
        SDDirectory::files(self)
    }

    fn dirs(&self) -> VlcResult<Vec<Arc<dyn IDirectory>>> {
        SDDirectory::dirs(self)
    }

    fn device(&self) -> VlcResult<Option<Arc<dyn IDevice>>> {
        SDDirectory::device(self)
    }

    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn IFile>> {
        SDDirectory::file(self, mrl)
    }

    fn contains(&self, file_name: &str) -> VlcResult<bool> {
        SDDirectory::contains(self, file_name)
    }
}

/// Extracts the file name component from an MRL or path, stripping trailing
/// slashes, queries, and fragments.
pub fn extract_file_name(mrl: &str) -> &str {
    let without_query = mrl.split(['?', '#']).next().unwrap_or(mrl);
    let trimmed = without_query.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(pos) => &trimmed[pos + 1..],
        None => trimmed,
    }
}

/// Extracts the lowercase-preserved extension (without leading `'.'`) from a file name.
pub fn extract_extension(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < file_name.len() => &file_name[pos + 1..],
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockDevice {
        uuid: String,
        scheme: String,
        network: bool,
    }

    impl IDevice for MockDevice {
        fn uuid(&self) -> &str {
            &self.uuid
        }
        fn is_removable(&self) -> bool {
            false
        }
        fn is_present(&self) -> bool {
            true
        }
        fn is_network(&self) -> bool {
            self.network
        }
        fn mountpoints(&self) -> Vec<String> {
            vec![format!("{}://nas/", self.scheme)]
        }
        fn scheme(&self) -> &str {
            &self.scheme
        }
    }

    struct MockFs {
        scheme: String,
        network: bool,
        entries: HashMap<String, Vec<InputItemPtr>>,
        stats: HashMap<String, Option<FileStat>>,
        parse_calls: AtomicUsize,
    }

    impl SDFileSystemFactory for MockFs {
        fn scheme(&self) -> &str {
            &self.scheme
        }

        fn is_network_file_system(&self) -> bool {
            self.network
        }

        fn create_device_from_mrl(&self, _mrl: &str) -> VlcResult<Option<Arc<dyn IDevice>>> {
            Ok(Some(Arc::new(MockDevice {
                uuid: "dev-001".to_owned(),
                scheme: self.scheme.clone(),
                network: self.network,
            })))
        }

        fn request_metadata_sync(&self, media: &InputItem) -> VlcResult<Vec<InputItemPtr>> {
            self.parse_calls.fetch_add(1, Ordering::SeqCst);
            assert!(media.options.iter().any(|o| o == "show-hiddenfiles"));
            Ok(self.entries.get(&media.uri).cloned().unwrap_or_default())
        }

        fn stat_mrl(&self, mrl: &str) -> VlcResult<Option<FileStat>> {
            Ok(self.stats.get(mrl).copied().unwrap_or(Some(FileStat {
                size: 0,
                last_modification_date: 0,
            })))
        }
    }

    #[test]
    fn normalizes_trailing_slash_on_mrl() {
        let fs = Arc::new(MockFs {
            scheme: "smb".to_owned(),
            network: true,
            entries: HashMap::new(),
            stats: HashMap::new(),
            parse_calls: AtomicUsize::new(0),
        });

        let dir_no_slash = SDDirectory::new("smb://server/share", Arc::clone(&fs) as Arc<dyn SDFileSystemFactory>);
        assert_eq!(dir_no_slash.mrl(), "smb://server/share/");

        let dir_with_slash = SDDirectory::new("smb://server/share/", fs);
        assert_eq!(dir_with_slash.mrl(), "smb://server/share/");
    }

    #[test]
    fn lazy_read_populates_files_slaves_and_subdirs_once() {
        let mut movie = InputItem::new(
            "smb://nas/movies/film.mkv",
            "film.mkv",
            InputItemType::File,
        );
        movie.add_slave(InputItemSlave::new(
            "smb://nas/movies/film.srt",
            SlaveType::Subtitle,
            1,
        ));
        movie.add_slave(InputItemSlave::new(
            "smb://nas/movies/film.ac3",
            SlaveType::Generic,
            1,
        ));

        let subdir = InputItem::new(
            "smb://nas/movies/extras",
            "extras",
            InputItemType::Directory,
        );

        let mut entries = HashMap::new();
        entries.insert(
            "smb://nas/movies/".to_owned(),
            vec![Arc::new(movie), Arc::new(subdir)],
        );

        let fs = Arc::new(MockFs {
            scheme: "smb".to_owned(),
            network: true,
            entries,
            stats: HashMap::new(),
            parse_calls: AtomicUsize::new(0),
        });

        let dir = SDDirectory::new("smb://nas/movies", Arc::clone(&fs) as Arc<dyn SDFileSystemFactory>);
        assert!(!dir.is_read_done());

        let files = dir.files().expect("files should read cleanly");
        assert!(dir.is_read_done());
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].name(), "film.mkv");
        assert_eq!(files[0].extension(), "mkv");
        assert_eq!(files[0].linked_type(), LinkedFileType::None);

        assert_eq!(files[1].name(), "film.srt");
        assert_eq!(files[1].linked_type(), LinkedFileType::Subtitles);
        assert_eq!(files[1].linked_with(), "smb://nas/movies/film.mkv");

        assert_eq!(files[2].name(), "film.ac3");
        assert_eq!(files[2].linked_type(), LinkedFileType::SoundTrack);

        let dirs = dir.dirs().expect("dirs should reuse cached read");
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0].mrl(), "smb://nas/movies/extras/");
        assert_eq!(fs.parse_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn file_lookup_contains_and_local_eacces_skip() {
        let accessible = InputItem::new(
            "file:///media/track.flac",
            "track.flac",
            InputItemType::File,
        );
        let denied = InputItem::new(
            "file:///media/secret.flac",
            "secret.flac",
            InputItemType::File,
        );

        let mut entries = HashMap::new();
        entries.insert(
            "file:///media/".to_owned(),
            vec![Arc::new(accessible), Arc::new(denied)],
        );

        let mut stats = HashMap::new();
        stats.insert(
            "file:///media/track.flac".to_owned(),
            Some(FileStat {
                size: 4096,
                last_modification_date: 1_700_000_000,
            }),
        );
        stats.insert("file:///media/secret.flac".to_owned(), None);

        let fs = Arc::new(MockFs {
            scheme: "file".to_owned(),
            network: false,
            entries,
            stats,
            parse_calls: AtomicUsize::new(0),
        });

        let dir = SDDirectory::new("file:///media", fs);
        assert!(dir.contains("track.flac").unwrap());
        assert!(!dir.contains("secret.flac").unwrap());

        let found = dir.file("file:///other_mount/track.flac").unwrap();
        assert_eq!(found.size(), 4096);
        assert_eq!(found.last_modification_date(), 1_700_000_000);

        let missing = dir.file("file:///media/missing.flac");
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
    }

    #[test]
    fn device_lookup_is_cached_and_returned() {
        let fs = Arc::new(MockFs {
            scheme: "smb".to_owned(),
            network: true,
            entries: HashMap::new(),
            stats: HashMap::new(),
            parse_calls: AtomicUsize::new(0),
        });

        let dir = SDDirectory::new("smb://nas/music", fs);
        let dev = dir.device().unwrap().expect("device should be created");
        assert_eq!(dev.uuid(), "dev-001");
        assert!(dev.is_network());
        assert_eq!(dev.scheme(), "smb");
    }
}
