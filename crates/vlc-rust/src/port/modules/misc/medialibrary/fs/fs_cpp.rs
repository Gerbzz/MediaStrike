//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/fs.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/medialibrary/fs/fs.cpp` (and companion declarations in `fs.h`)
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Implements [`SDFileSystemFactory`], the VLC service-discovery-backed
//! medialibrary filesystem factory that manages scheme matching, device
//! mount/unmount lifecycle events, longest-mountpoint MRL resolution,
//! directory/file construction, and lazy media preparser initialization.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Preparser request type flag matching `VLC_PREPARSER_TYPE_PARSE` (`vlc_preparser.h`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;

/// Default preparser timeout configured by `SDFileSystemFactory` (`VLC_TICK_FROM_SEC(15)`).
pub const SD_FS_PREPARSER_TIMEOUT: VlcTick = vlc_tick_from_sec(15);

/// Maximum concurrent parser threads configured by `SDFileSystemFactory`.
pub const SD_FS_MAX_PARSER_THREADS: u32 = 1;

/// Maximum concurrent thumbnailer threads configured by `SDFileSystemFactory`.
pub const SD_FS_MAX_THUMBNAILER_THREADS: u32 = 0;

/// Local filesystem MRL scheme prefix used to classify local vs. network filesystems.
pub const LOCAL_FILE_SCHEME: &str = "file://";

/// Default SMB TCP port used when matching SMB mountpoints without explicit port.
pub const SMB_DEFAULT_PORT: u16 = 445;

/// Lightweight safe handle mirroring `libvlc_int_t *`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LibVlcInstance {
    pub id: usize,
}

/// Lightweight safe handle mirroring `vlc_object_t *` and its parent `libvlc` instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VlcObjectRef {
    pub object_id: usize,
    pub libvlc_id: usize,
}

impl VlcObjectRef {
    /// Creates a new object reference associated with a `libvlc` instance ID.
    pub const fn new(object_id: usize, libvlc_id: usize) -> Self {
        Self {
            object_id,
            libvlc_id,
        }
    }

    /// Mirrors `vlc_object_instance(m_parent)`.
    pub const fn instance(self) -> LibVlcInstance {
        LibVlcInstance { id: self.libvlc_id }
    }
}

/// Configuration passed to `LazyPreparser` (`struct vlc_preparser_cfg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreparserConfig {
    pub types: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for PreparserConfig {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: SD_FS_MAX_PARSER_THREADS,
            max_thumbnailer_threads: SD_FS_MAX_THUMBNAILER_THREADS,
            timeout: SD_FS_PREPARSER_TIMEOUT,
            external_process: false,
        }
    }
}

/// Materialized preparser instance created lazily on first request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparserHandle {
    pub parent: VlcObjectRef,
    pub config: PreparserConfig,
}

/// Thread-safe lazy initializer mirroring `vlc::medialibrary::LazyPreparser`.
#[derive(Debug)]
pub struct LazyPreparser {
    parent: VlcObjectRef,
    config: PreparserConfig,
    instance: Mutex<Option<PreparserHandle>>,
}

impl LazyPreparser {
    /// Creates a lazy preparser bound to `parent` and `config`.
    pub fn new(parent: VlcObjectRef, config: PreparserConfig) -> Self {
        Self {
            parent,
            config,
            instance: Mutex::new(None),
        }
    }

    /// Returns the existing preparser handle or creates one on first request.
    pub fn instance(&self) -> PreparserHandle {
        let mut guard = self
            .instance
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .get_or_insert_with(|| PreparserHandle {
                parent: self.parent,
                config: self.config,
            })
            .clone()
    }

    /// Returns the current preparser handle if already instantiated.
    pub fn get(&self) -> Option<PreparserHandle> {
        let guard = self
            .instance
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.clone()
    }

    /// Returns the configured `PreparserConfig`.
    pub const fn config(&self) -> PreparserConfig {
        self.config
    }

    /// Returns the owning VLC object reference.
    pub const fn parent(&self) -> VlcObjectRef {
        self.parent
    }
}

/// Linked media file classification (`medialibrary::fs::IFile::LinkedFileType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LinkedFileType {
    #[default]
    None,
    Subtitles,
    Soundtrack,
    Thumbnail,
}

/// Abstract file interface mirroring `medialibrary::fs::IFile`.
pub trait FsFile: Send + Sync {
    fn mrl(&self) -> &str;
    fn name(&self) -> &str;
    fn extension(&self) -> &str;
    fn last_modification_date(&self) -> i64;
    fn size(&self) -> i64;
    fn is_network(&self) -> bool;
    fn linked_type(&self) -> LinkedFileType;
    fn linked_with(&self) -> Option<&str>;
}

/// Abstract directory interface mirroring `medialibrary::fs::IDirectory`.
pub trait FsDirectory: Send + Sync {
    fn mrl(&self) -> &str;
    fn files(&self) -> Vec<Arc<dyn FsFile>>;
    fn dirs(&self) -> Vec<Arc<dyn FsDirectory>>;
    fn device(&self) -> Option<Arc<dyn FsDevice>>;
    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>>;
    fn contains(&self, file: &str) -> bool;
}

/// Abstract storage device interface mirroring `medialibrary::fs::IDevice`.
pub trait FsDevice: Send + Sync {
    fn uuid(&self) -> &str;
    fn is_removable(&self) -> bool;
    fn is_present(&self) -> bool;
    fn is_network(&self) -> bool;
    fn mountpoints(&self) -> Vec<String>;
    fn add_mountpoint(&self, mrl: &str);
    fn remove_mountpoint(&self, mrl: &str);
    fn matches_mountpoint(&self, mrl: &str) -> (bool, String);
    fn relative_mrl(&self, absolute_mrl: &str) -> String;
    fn absolute_mrl(&self, relative_mrl: &str) -> Option<String>;
    fn scheme(&self) -> &str;
}

/// Callback receiver for device mount/unmount notifications (`medialibrary::IDeviceListerCb`).
pub trait DeviceListerCb: Send + Sync {
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool);
    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str);
}

/// Device discovery source (`medialibrary::IDeviceLister`).
pub trait DeviceLister: Send + Sync {
    fn refresh(&self);
    fn start(&self, callbacks: Arc<dyn DeviceListerCb>) -> bool;
    fn stop(&self);
}

/// Medialibrary entry point used during factory initialization (`medialibrary::IMediaLibrary`).
pub trait MediaLibrary: Send + Sync {
    fn device_lister(&self, scheme: &str) -> Option<Arc<dyn DeviceLister>>;
}

/// Filesystem factory event callbacks (`medialibrary::fs::IFileSystemFactoryCb`).
pub trait FileSystemFactoryCb: Send + Sync {
    fn on_device_mounted(&self, device: &dyn FsDevice, mountpoint: &str);
    fn on_device_unmounted(&self, device: &dyn FsDevice, mountpoint: &str);
}

/// Filesystem factory contract (`medialibrary::fs::IFileSystemFactory`).
pub trait FileSystemFactory: Send + Sync {
    fn initialize(&self, ml: &dyn MediaLibrary) -> bool;
    fn create_directory(&self, mrl: &str) -> Arc<dyn FsDirectory>;
    fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>>;
    fn create_device(&self, uuid: &str) -> VlcResult<Option<Arc<dyn FsDevice>>>;
    fn create_device_from_mrl(&self, mrl: &str) -> VlcResult<Option<Arc<dyn FsDevice>>>;
    fn refresh_devices(&self);
    fn is_mrl_supported(&self, path: &str) -> bool;
    fn is_network_file_system(&self) -> bool;
    fn scheme(&self) -> &str;
    fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> VlcResult<bool>;
    fn stop(&self) -> VlcResult<()>;
    fn is_started(&self) -> bool;
    fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool;
}

/// Extracts the file name portion from a path or MRL (`utils::fileName`).
pub fn utils_file_name(file_path: &str) -> &str {
    match find_last_dir_separator(file_path) {
        Some(pos) => &file_path[pos + 1..],
        None => file_path,
    }
}

/// Extracts the extension from a file name (`utils::extension`).
pub fn utils_extension(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(pos) => &file_name[pos + 1..],
        None => "",
    }
}

/// Extracts the parent directory from a path or MRL (`utils::directory`).
pub fn utils_directory(file_path: &str) -> String {
    match find_last_dir_separator(file_path) {
        Some(pos) => file_path[..pos].to_string(),
        None => file_path.to_string(),
    }
}

fn find_last_dir_separator(path: &str) -> Option<usize> {
    if cfg!(windows) {
        path.rfind(['/', '\\'])
    } else {
        path.rfind('/')
    }
}

/// Parses an MRL/URL into `(protocol, host, port, path)` for mountpoint matching.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUrl {
    protocol: String,
    host: String,
    port: u16,
    path: String,
}

impl ParsedUrl {
    fn parse(raw: &str) -> Option<Self> {
        let sep = raw.find("://")?;
        let protocol = raw[..sep].to_string();
        if protocol.is_empty() {
            return None;
        }
        let rest = &raw[sep + 3..];
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        // Strip optional `user[:pass]@` info before host[:port].
        let host_port = match authority.rsplit_once('@') {
            Some((_, hp)) => hp,
            None => authority,
        };

        let (host, port) = if host_port.starts_with('[') {
            // IPv6 literal `[::1]:port`
            if let Some(close) = host_port.find(']') {
                let h = &host_port[..=close];
                let after = &host_port[close + 1..];
                let p = if let Some(port_str) = after.strip_prefix(':') {
                    port_str.parse::<u16>().ok()?
                } else {
                    0
                };
                (h.to_string(), p)
            } else {
                return None;
            }
        } else if let Some((h, port_str)) = host_port.rsplit_once(':') {
            let p = if port_str.is_empty() {
                0
            } else {
                port_str.parse::<u16>().ok()?
            };
            (h.to_string(), p)
        } else {
            (host_port.to_string(), 0)
        };

        Some(Self {
            protocol,
            host,
            port,
            path: path.to_string(),
        })
    }

    fn compose_with_port(&self, port: u16) -> String {
        if port == 0 {
            format!("{}://{}{}", self.protocol, self.host, self.path)
        } else {
            format!("{}://{}:{}{}", self.protocol, self.host, port, self.path)
        }
    }
}

#[derive(Debug, Clone)]
struct Mountpoint {
    mrl: String,
    url: ParsedUrl,
}

/// Service-discovery storage device representation (`vlc::medialibrary::SDDevice`).
#[derive(Debug)]
pub struct SDDevice {
    uuid: String,
    scheme: String,
    removable: bool,
    is_network: bool,
    mountpoints: Mutex<Vec<Mountpoint>>,
}

impl SDDevice {
    /// Creates a new `SDDevice`.
    pub fn new(
        uuid: impl Into<String>,
        scheme: impl Into<String>,
        removable: bool,
        is_network: bool,
    ) -> Self {
        Self {
            uuid: uuid.into(),
            scheme: scheme.into(),
            removable,
            is_network,
            mountpoints: Mutex::new(Vec::new()),
        }
    }
}

impl FsDevice for SDDevice {
    fn uuid(&self) -> &str {
        &self.uuid
    }

    fn is_removable(&self) -> bool {
        self.removable
    }

    fn is_present(&self) -> bool {
        let guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        !guard.is_empty()
    }

    fn is_network(&self) -> bool {
        self.is_network
    }

    fn mountpoints(&self) -> Vec<String> {
        let guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.iter().map(|mp| mp.mrl.clone()).collect()
    }

    fn add_mountpoint(&self, mrl: &str) {
        let mut normalized = mrl.to_string();
        if !normalized.ends_with('/') {
            normalized.push('/');
        }
        let Some(url) = ParsedUrl::parse(&normalized) else {
            return;
        };
        let mut guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.iter().any(|mp| mp.mrl == normalized) {
            return;
        }
        guard.push(Mountpoint {
            mrl: normalized,
            url,
        });
    }

    fn remove_mountpoint(&self, mrl: &str) {
        let mut normalized = mrl.to_string();
        if !normalized.ends_with('/') {
            normalized.push('/');
        }
        let mut guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(pos) = guard.iter().position(|mp| mp.mrl == normalized) {
            guard.remove(pos);
        }
    }

    fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        let Some(probed) = ParsedUrl::parse(mrl) else {
            return (false, String::new());
        };
        let guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for mp in guard.iter() {
            if !probed.protocol.eq_ignore_ascii_case(&mp.url.protocol) {
                continue;
            }
            if !probed.host.eq_ignore_ascii_case(&mp.url.host) {
                continue;
            }
            if !mp.url.path.is_empty() {
                if probed.path.len() < mp.url.path.len()
                    || !probed.path.as_bytes()[..mp.url.path.len()]
                        .eq_ignore_ascii_case(mp.url.path.as_bytes())
                {
                    continue;
                }
            }
            if probed.port != mp.url.port {
                let default_port = if probed.protocol.eq_ignore_ascii_case("smb") {
                    SMB_DEFAULT_PORT
                } else {
                    0
                };
                if default_port != 0 {
                    if probed.port != 0
                        && probed.port != default_port
                        && mp.url.port != 0
                        && mp.url.port != default_port
                    {
                        continue;
                    }
                    return (true, mp.url.compose_with_port(probed.port));
                }
                continue;
            }
            return (true, mp.mrl.clone());
        }
        (false, String::new())
    }

    fn relative_mrl(&self, absolute_mrl: &str) -> String {
        let (matched, mountpoint) = self.matches_mountpoint(absolute_mrl);
        if !matched {
            return absolute_mrl.to_string();
        }
        absolute_mrl
            .get(mountpoint.len()..)
            .unwrap_or("")
            .to_string()
    }

    fn absolute_mrl(&self, relative_mrl: &str) -> Option<String> {
        let guard = self
            .mountpoints
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .first()
            .map(|first| format!("{}{}", first.mrl, relative_mrl))
    }

    fn scheme(&self) -> &str {
        &self.scheme
    }
}

/// Service-discovery file representation (`vlc::medialibrary::SDFile`).
#[derive(Debug, Clone)]
pub struct SDFile {
    mrl: String,
    name: String,
    extension: String,
    is_network: bool,
    linked_type: LinkedFileType,
    linked_with: Option<String>,
}

impl SDFile {
    /// Creates a file node for the given MRL and network flag.
    pub fn new(mrl: impl Into<String>, is_network: bool) -> Self {
        let mrl = mrl.into();
        let name = utils_file_name(&mrl).to_string();
        let extension = utils_extension(&name).to_string();
        Self {
            mrl,
            name,
            extension,
            is_network,
            linked_type: LinkedFileType::None,
            linked_with: None,
        }
    }
}

impl FsFile for SDFile {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn extension(&self) -> &str {
        &self.extension
    }

    fn last_modification_date(&self) -> i64 {
        0
    }

    fn size(&self) -> i64 {
        0
    }

    fn is_network(&self) -> bool {
        self.is_network
    }

    fn linked_type(&self) -> LinkedFileType {
        self.linked_type
    }

    fn linked_with(&self) -> Option<&str> {
        self.linked_with.as_deref()
    }
}

/// Service-discovery directory representation (`vlc::medialibrary::SDDirectory`).
#[derive(Debug, Clone)]
pub struct SDDirectory {
    mrl: String,
    fs: SDFileSystemFactory,
}

impl SDDirectory {
    /// Creates a directory backed by `fs` at `mrl`.
    pub fn new(mrl: impl Into<String>, fs: SDFileSystemFactory) -> Self {
        Self {
            mrl: mrl.into(),
            fs,
        }
    }
}

impl FsDirectory for SDDirectory {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn files(&self) -> Vec<Arc<dyn FsFile>> {
        Vec::new()
    }

    fn dirs(&self) -> Vec<Arc<dyn FsDirectory>> {
        Vec::new()
    }

    fn device(&self) -> Option<Arc<dyn FsDevice>> {
        self.fs
            .create_device_from_mrl(&self.mrl)
            .ok()
            .flatten()
    }

    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        Ok(Arc::new(SDFile::new(mrl, self.fs.is_network_file_system())))
    }

    fn contains(&self, file: &str) -> bool {
        let name = utils_file_name(file);
        self.files().iter().any(|f| f.name() == name)
    }
}

struct FactoryState {
    callbacks: Option<Arc<dyn FileSystemFactoryCb>>,
    devices: Vec<Arc<SDDevice>>,
    device_lister: Option<Arc<dyn DeviceLister>>,
}

struct SDFileSystemFactoryInner {
    parent: VlcObjectRef,
    scheme: String,
    is_network: bool,
    state: Mutex<FactoryState>,
    cond: Condvar,
    parser: LazyPreparser,
}

/// Pure-Rust port of `vlc::medialibrary::SDFileSystemFactory` (`modules/misc/medialibrary/fs/fs.cpp`).
///
/// Cloning shares the underlying synchronized factory state, allowing it to act safely
/// as an `Arc<dyn DeviceListerCb>` listener without raw pointers.
#[derive(Clone)]
pub struct SDFileSystemFactory {
    inner: Arc<SDFileSystemFactoryInner>,
}

impl std::fmt::Debug for SDFileSystemFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SDFileSystemFactory")
            .field("parent", &self.inner.parent)
            .field("scheme", &self.inner.scheme)
            .field("is_network", &self.inner.is_network)
            .field("is_started", &self.is_started())
            .finish()
    }
}

impl SDFileSystemFactory {
    /// Constructs a new `SDFileSystemFactory` (`fs.cpp:41-60`).
    ///
    /// Mirrors `strncasecmp(m_scheme.c_str(), "file://", m_scheme.length()) != 0`
    /// and initializes `LazyPreparser` with `VLC_PREPARSER_TYPE_PARSE`,
    /// `max_parser_threads = 1`, `max_thumbnailer_threads = 0`, and
    /// `timeout = VLC_TICK_FROM_SEC(15)`.
    pub fn new(parent: VlcObjectRef, scheme: impl Into<String>) -> Self {
        let scheme = scheme.into();
        let is_network = is_network_scheme(&scheme);
        let parser_cfg = PreparserConfig::default();
        let parser = LazyPreparser::new(parent, parser_cfg);

        Self {
            inner: Arc::new(SDFileSystemFactoryInner {
                parent,
                scheme,
                is_network,
                state: Mutex::new(FactoryState {
                    callbacks: None,
                    devices: Vec::new(),
                    device_lister: None,
                }),
                cond: Condvar::new(),
                parser,
            }),
        }
    }

    /// Initializes the factory's device lister from `ml` (`fs.cpp:62-66`).
    pub fn initialize(&self, ml: &dyn MediaLibrary) -> bool {
        let lister = ml.device_lister(&self.inner.scheme);
        let has_lister = lister.is_some();
        let mut guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.device_lister = lister;
        has_lister
    }

    /// Creates an `SDDirectory` bound to this factory (`fs.cpp:68-72`).
    pub fn create_directory(&self, mrl: &str) -> Arc<SDDirectory> {
        Arc::new(SDDirectory::new(mrl, self.clone()))
    }

    /// Creates an `FsFile` by resolving its parent directory (`fs.cpp:74-80`).
    pub fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        let dir_mrl = utils_directory(mrl);
        let dir = self.create_directory(&dir_mrl);
        dir.file(mrl)
    }

    /// Looks up a mounted device by UUID (`fs.cpp:82-90`).
    ///
    /// Returns `Err` if the factory has not been started.
    pub fn create_device(&self, uuid: &str) -> VlcResult<Option<Arc<dyn FsDevice>>> {
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.callbacks.is_none() {
            return Err(VlcError::Generic(
                "SDFileSystemFactory must be started before create_device".to_string(),
            ));
        }
        Ok(device_by_uuid(&guard.devices, uuid).map(|d| d as Arc<dyn FsDevice>))
    }

    /// Resolves the device whose mountpoint best matches `mrl` (`fs.cpp:92-99`).
    ///
    /// Returns `Err` if the factory has not been started.
    pub fn create_device_from_mrl(&self, mrl: &str) -> VlcResult<Option<Arc<dyn FsDevice>>> {
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.callbacks.is_none() {
            return Err(VlcError::Generic(
                "SDFileSystemFactory must be started before create_device_from_mrl".to_string(),
            ));
        }
        Ok(device_by_mrl(&guard.devices, mrl).map(|d| d as Arc<dyn FsDevice>))
    }

    /// Refreshes devices via the underlying `DeviceLister` (`fs.cpp:101-105`).
    pub fn refresh_devices(&self) {
        let lister = {
            let guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.device_lister.clone()
        };
        if let Some(lister) = lister {
            lister.refresh();
        }
    }

    /// Checks whether `path` begins with this factory's scheme (`fs.cpp:107-111`).
    pub fn is_mrl_supported(&self, path: &str) -> bool {
        path.starts_with(&self.inner.scheme)
    }

    /// Returns `true` if the scheme represents a network filesystem (`fs.cpp:113-117`).
    pub fn is_network_file_system(&self) -> bool {
        self.inner.is_network
    }

    /// Returns the factory's MRL scheme (`fs.cpp:119-123`).
    pub fn scheme(&self) -> &str {
        &self.inner.scheme
    }

    /// Starts listening for device mount/unmount events (`fs.cpp:125-131`).
    pub fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> VlcResult<bool> {
        let lister = {
            let mut guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.callbacks.is_some() {
                return Err(VlcError::InvalidArg(
                    "SDFileSystemFactory is already started".to_string(),
                ));
            }
            let lister = guard.device_lister.clone().ok_or(VlcError::NoObj)?;
            guard.callbacks = Some(callbacks);
            lister
        };
        Ok(lister.start(Arc::new(self.clone())))
    }

    /// Stops listening for device events and clears callbacks (`fs.cpp:133-139`).
    pub fn stop(&self) -> VlcResult<()> {
        let lister = {
            let guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.callbacks.is_none() {
                return Err(VlcError::InvalidArg(
                    "SDFileSystemFactory is not started".to_string(),
                ));
            }
            guard.device_lister.clone()
        };
        if let Some(lister) = lister {
            lister.stop();
        }
        let mut guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.callbacks = None;
        Ok(())
    }

    /// Returns the owning `libvlc` instance (`fs.cpp:141-145`).
    pub fn libvlc(&self) -> LibVlcInstance {
        self.inner.parent.instance()
    }

    /// Returns the lazy preparser (`fs.cpp:147-152`).
    pub fn get_preparser(&self) -> &LazyPreparser {
        &self.inner.parser
    }

    /// Handles a device mount event from the device lister (`fs.cpp:154-174`).
    pub fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) {
        if !mountpoint_matches_scheme(mountpoint, &self.inner.scheme) {
            return;
        }

        let (device, callbacks) = {
            let mut guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let device = match device_by_uuid(&guard.devices, uuid) {
                Some(existing) => existing,
                None => {
                    let created = Arc::new(SDDevice::new(
                        uuid,
                        self.inner.scheme.clone(),
                        removable,
                        self.inner.is_network,
                    ));
                    guard.devices.push(Arc::clone(&created));
                    created
                }
            };
            device.add_mountpoint(mountpoint);
            self.inner.cond.notify_all();
            (device, guard.callbacks.clone())
        };

        if let Some(cb) = callbacks {
            cb.on_device_mounted(device.as_ref(), mountpoint);
        }
    }

    /// Handles a device unmount event from the device lister (`fs.cpp:176-194`).
    pub fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
        if !mountpoint_matches_scheme(mountpoint, &self.inner.scheme) {
            return;
        }

        let (device, callbacks) = {
            let guard = self
                .inner
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (device_by_uuid(&guard.devices, uuid), guard.callbacks.clone())
        };

        let Some(device) = device else {
            return;
        };

        device.remove_mountpoint(mountpoint);
        if let Some(cb) = callbacks {
            cb.on_device_unmounted(device.as_ref(), mountpoint);
        }
    }

    /// Waits up to `timeout_ms` milliseconds for a device matching `mrl` (`fs.cpp:196-207`).
    pub fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool {
        let timeout_ticks = vlc_tick_from_ms(timeout_ms as i64).max(0) as u64;
        let deadline = Instant::now() + Duration::from_micros(timeout_ticks);
        let mut guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        while device_by_mrl(&guard.devices, mrl).is_none() {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_guard, wait_res) = self
                .inner
                .cond
                .wait_timeout(guard, remaining)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard = next_guard;
            if wait_res.timed_out() && device_by_mrl(&guard.devices, mrl).is_none() {
                return false;
            }
        }
        true
    }

    /// Returns `true` if `start()` has been called and not yet stopped (`fs.cpp:220-223`).
    pub fn is_started(&self) -> bool {
        let guard = self
            .inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.callbacks.is_some()
    }
}

impl DeviceListerCb for SDFileSystemFactory {
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) {
        SDFileSystemFactory::on_device_mounted(self, uuid, mountpoint, removable);
    }

    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
        SDFileSystemFactory::on_device_unmounted(self, uuid, mountpoint);
    }
}

impl FileSystemFactory for SDFileSystemFactory {
    fn initialize(&self, ml: &dyn MediaLibrary) -> bool {
        SDFileSystemFactory::initialize(self, ml)
    }

    fn create_directory(&self, mrl: &str) -> Arc<dyn FsDirectory> {
        SDFileSystemFactory::create_directory(self, mrl)
    }

    fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        SDFileSystemFactory::create_file(self, mrl)
    }

    fn create_device(&self, uuid: &str) -> VlcResult<Option<Arc<dyn FsDevice>>> {
        SDFileSystemFactory::create_device(self, uuid)
    }

    fn create_device_from_mrl(&self, mrl: &str) -> VlcResult<Option<Arc<dyn FsDevice>>> {
        SDFileSystemFactory::create_device_from_mrl(self, mrl)
    }

    fn refresh_devices(&self) {
        SDFileSystemFactory::refresh_devices(self);
    }

    fn is_mrl_supported(&self, path: &str) -> bool {
        SDFileSystemFactory::is_mrl_supported(self, path)
    }

    fn is_network_file_system(&self) -> bool {
        SDFileSystemFactory::is_network_file_system(self)
    }

    fn scheme(&self) -> &str {
        SDFileSystemFactory::scheme(self)
    }

    fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> VlcResult<bool> {
        SDFileSystemFactory::start(self, callbacks)
    }

    fn stop(&self) -> VlcResult<()> {
        SDFileSystemFactory::stop(self)
    }

    fn is_started(&self) -> bool {
        SDFileSystemFactory::is_started(self)
    }

    fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool {
        SDFileSystemFactory::wait_for_device(self, mrl, timeout_ms)
    }
}

/// Mirrors `strncasecmp(scheme.c_str(), "file://", scheme.length()) != 0`.
fn is_network_scheme(scheme: &str) -> bool {
    let target = LOCAL_FILE_SCHEME.as_bytes();
    let s = scheme.as_bytes();
    if s.len() > target.len() {
        return true;
    }
    !s.eq_ignore_ascii_case(&target[..s.len()])
}

/// Mirrors `strncasecmp(mountpoint.c_str(), m_scheme.c_str(), m_scheme.length()) == 0`.
fn mountpoint_matches_scheme(mountpoint: &str, scheme: &str) -> bool {
    let mp = mountpoint.as_bytes();
    let sc = scheme.as_bytes();
    mp.len() >= sc.len() && mp[..sc.len()].eq_ignore_ascii_case(sc)
}

/// Mirrors `SDFileSystemFactory::deviceByUuid` (`fs.cpp:209-218`).
fn device_by_uuid(devices: &[Arc<SDDevice>], uuid: &str) -> Option<Arc<SDDevice>> {
    devices
        .iter()
        .find(|d| d.uuid().eq_ignore_ascii_case(uuid))
        .cloned()
}

/// Mirrors `SDFileSystemFactory::deviceByMrl` (`fs.cpp:225-242`).
fn device_by_mrl(devices: &[Arc<SDDevice>], mrl: &str) -> Option<Arc<SDDevice>> {
    let mut best: Option<Arc<SDDevice>> = None;
    let mut best_mountpoint = String::new();
    for device in devices {
        let (matched, new_mountpoint) = device.matches_mountpoint(mrl);
        if !matched {
            continue;
        }
        if best.is_none() || new_mountpoint.len() > best_mountpoint.len() {
            best = Some(Arc::clone(device));
            best_mountpoint = new_mountpoint;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Default)]
    struct MockDeviceLister {
        refreshed: AtomicUsize,
        started: AtomicBool,
        cb: Mutex<Option<Arc<dyn DeviceListerCb>>>,
    }

    impl DeviceLister for MockDeviceLister {
        fn refresh(&self) {
            self.refreshed.fetch_add(1, Ordering::SeqCst);
        }

        fn start(&self, callbacks: Arc<dyn DeviceListerCb>) -> bool {
            *self.cb.lock().unwrap() = Some(callbacks);
            self.started.store(true, Ordering::SeqCst);
            true
        }

        fn stop(&self) {
            self.started.store(false, Ordering::SeqCst);
            *self.cb.lock().unwrap() = None;
        }
    }

    struct MockMediaLibrary {
        scheme: String,
        lister: Arc<MockDeviceLister>,
    }

    impl MediaLibrary for MockMediaLibrary {
        fn device_lister(&self, scheme: &str) -> Option<Arc<dyn DeviceLister>> {
            if scheme == self.scheme {
                Some(Arc::clone(&self.lister) as Arc<dyn DeviceLister>)
            } else {
                None
            }
        }
    }

    #[derive(Default)]
    struct MockFactoryCb {
        mounted: Mutex<Vec<(String, String)>>,
        unmounted: Mutex<Vec<(String, String)>>,
    }

    impl FileSystemFactoryCb for MockFactoryCb {
        fn on_device_mounted(&self, device: &dyn FsDevice, mountpoint: &str) {
            self.mounted
                .lock()
                .unwrap()
                .push((device.uuid().to_string(), mountpoint.to_string()));
        }

        fn on_device_unmounted(&self, device: &dyn FsDevice, mountpoint: &str) {
            self.unmounted
                .lock()
                .unwrap()
                .push((device.uuid().to_string(), mountpoint.to_string()));
        }
    }

    #[test]
    fn test_scheme_network_classification_and_preparser_defaults() {
        let parent = VlcObjectRef::new(7, 42);

        let local = SDFileSystemFactory::new(parent, "file://");
        assert!(!local.is_network_file_system());
        assert_eq!(local.scheme(), "file://");
        assert!(local.is_mrl_supported("file:///tmp/video.mp4"));
        assert!(!local.is_mrl_supported("smb://nas/video.mp4"));
        assert_eq!(local.libvlc(), LibVlcInstance { id: 42 });

        let local_upper = SDFileSystemFactory::new(parent, "FILE://");
        assert!(!local_upper.is_network_file_system());

        let smb = SDFileSystemFactory::new(parent, "smb://");
        assert!(smb.is_network_file_system());

        let preparser = smb.get_preparser();
        assert!(preparser.get().is_none());
        let cfg = preparser.config();
        assert_eq!(cfg.types, VLC_PREPARSER_TYPE_PARSE);
        assert_eq!(cfg.max_parser_threads, 1);
        assert_eq!(cfg.max_thumbnailer_threads, 0);
        assert_eq!(cfg.timeout, vlc_tick_from_sec(15));
        assert!(!cfg.external_process);
        let handle = preparser.instance();
        assert_eq!(handle.config, cfg);
        assert!(preparser.get().is_some());
    }

    #[test]
    fn test_lifecycle_initialize_start_refresh_and_stop() {
        let lister = Arc::new(MockDeviceLister::default());
        let ml = MockMediaLibrary {
            scheme: "smb://".to_string(),
            lister: Arc::clone(&lister),
        };
        let parent = VlcObjectRef::new(1, 9);
        let wrong = SDFileSystemFactory::new(parent, "nfs://");
        assert!(!wrong.initialize(&ml));

        let factory = SDFileSystemFactory::new(parent, "smb://");
        assert!(factory.initialize(&ml));
        assert!(!factory.is_started());
        assert!(factory.create_device("any").is_err());

        let cb = Arc::new(MockFactoryCb::default());
        assert_eq!(factory.start(Arc::clone(&cb) as Arc<dyn FileSystemFactoryCb>), Ok(true));
        assert!(factory.is_started());
        assert!(lister.started.load(Ordering::SeqCst));
        assert!(factory
            .start(Arc::clone(&cb) as Arc<dyn FileSystemFactoryCb>)
            .is_err());

        factory.refresh_devices();
        assert_eq!(lister.refreshed.load(Ordering::SeqCst), 1);

        assert_eq!(factory.stop(), Ok(()));
        assert!(!factory.is_started());
        assert!(!lister.started.load(Ordering::SeqCst));
        assert!(factory.stop().is_err());
    }

    #[test]
    fn test_mount_unmount_and_longest_mountpoint_resolution() {
        let lister = Arc::new(MockDeviceLister::default());
        let ml = MockMediaLibrary {
            scheme: "smb://".to_string(),
            lister,
        };
        let factory = SDFileSystemFactory::new(VlcObjectRef::new(2, 10), "smb://");
        assert!(factory.initialize(&ml));
        let cb = Arc::new(MockFactoryCb::default());
        assert_eq!(factory.start(Arc::clone(&cb) as Arc<dyn FileSystemFactoryCb>), Ok(true));

        // Non-matching scheme must be ignored.
        factory.on_device_mounted("uuid-ignored", "nfs://server/export", true);
        assert!(factory.create_device("uuid-ignored").unwrap().is_none());

        // Mount two overlapping SMB paths; longest mountpoint must win.
        factory.on_device_mounted("uuid-root", "SMB://nas/", false);
        factory.on_device_mounted("uuid-movies", "smb://nas/movies", true);

        let by_uuid = factory
            .create_device("UUID-MOVIES")
            .unwrap()
            .expect("case-insensitive uuid lookup should find device");
        assert_eq!(by_uuid.uuid(), "uuid-movies");
        assert!(by_uuid.is_removable());
        assert!(by_uuid.is_network());
        assert!(by_uuid.is_present());

        let matched = factory
            .create_device_from_mrl("smb://nas/movies/action/clip.mkv")
            .unwrap()
            .expect("mrl should resolve to device");
        assert_eq!(matched.uuid(), "uuid-movies");

        assert_eq!(cb.mounted.lock().unwrap().len(), 2);

        factory.on_device_unmounted("uuid-movies", "smb://nas/movies/");
        assert!(!by_uuid.is_present());
        assert_eq!(
            factory
                .create_device_from_mrl("smb://nas/movies/action/clip.mkv")
                .unwrap()
                .expect("falls back to shorter parent mountpoint")
                .uuid(),
            "uuid-root"
        );
        assert_eq!(cb.unmounted.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_directory_file_creation_and_wait_for_device() {
        let lister = Arc::new(MockDeviceLister::default());
        let ml = MockMediaLibrary {
            scheme: "smb://".to_string(),
            lister,
        };
        let factory = SDFileSystemFactory::new(VlcObjectRef::new(3, 11), "smb://");
        assert!(factory.initialize(&ml));
        let cb = Arc::new(MockFactoryCb::default());
        assert_eq!(factory.start(cb), Ok(true));

        assert!(!factory.wait_for_device("smb://server/share/movie.mkv", 0));

        factory.on_device_mounted("uuid-1", "smb://server/share", false);
        assert!(factory.wait_for_device("smb://server/share/movie.mkv", 5));

        let file = factory
            .create_file("smb://server/share/movie.mkv")
            .expect("create_file should succeed");
        assert_eq!(file.mrl(), "smb://server/share/movie.mkv");
        assert_eq!(file.name(), "movie.mkv");
        assert_eq!(file.extension(), "mkv");
        assert!(file.is_network());

        let dir = factory.create_directory("smb://server/share/sub");
        assert_eq!(dir.mrl(), "smb://server/share/sub");
        assert_eq!(dir.device().unwrap().uuid(), "uuid-1");
    }
}
