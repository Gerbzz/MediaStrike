//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/fs.h`.
//!
//! Media library network/services-discovery file system factory declaration and
//! supporting abstractions (`SDFileSystemFactory`, `LazyPreparser`, and
//! medialibrary filesystem/device interfaces).
//!
//! Upstream provenance:
//! - File: `modules/misc/medialibrary/fs/fs.h`
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: LGPL-2.1-or-later

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Preparser flag requesting media parsing (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;

/// Default preparser timeout for media library network FS (15 seconds).
pub const SD_FS_DEFAULT_PREPARSER_TIMEOUT: VlcTick = vlc_tick_from_sec(15);

/// Opaque representation of `libvlc_int_t` associated with a VLC object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcInt {
    pub instance_id: u64,
    pub name: String,
}

impl Default for LibvlcInt {
    fn default() -> Self {
        Self {
            instance_id: 1,
            name: String::from("libvlc"),
        }
    }
}

/// Pure-Rust representation of `vlc_object_t`.
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub object_type: String,
    pub libvlc: Arc<LibvlcInt>,
}

impl VlcObject {
    pub fn new(object_type: impl Into<String>, libvlc: Arc<LibvlcInt>) -> Self {
        Self {
            object_type: object_type.into(),
            libvlc,
        }
    }

    pub fn instance(&self) -> Arc<LibvlcInt> {
        Arc::clone(&self.libvlc)
    }
}

impl Default for VlcObject {
    fn default() -> Self {
        Self::new("vlc_object", Arc::new(LibvlcInt::default()))
    }
}

/// Configuration for `vlc_preparser_t` (`struct vlc_preparser_cfg`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPreparserCfg {
    pub types: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: SD_FS_DEFAULT_PREPARSER_TIMEOUT,
            external_process: false,
        }
    }
}

/// Pure-Rust handle representing an instantiated `vlc_preparser_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPreparser {
    pub owner_type: String,
    pub cfg: VlcPreparserCfg,
}

impl VlcPreparser {
    pub fn new(obj: &VlcObject, cfg: VlcPreparserCfg) -> Self {
        Self {
            owner_type: obj.object_type.clone(),
            cfg,
        }
    }
}

/// Lazily initializes a `VlcPreparser` upon first request (`LazyPreparser`).
#[derive(Debug)]
pub struct LazyPreparser {
    obj: Arc<VlcObject>,
    cfg: VlcPreparserCfg,
    preparser: Mutex<Option<Arc<VlcPreparser>>>,
}

impl LazyPreparser {
    pub fn new(obj: Arc<VlcObject>, cfg: VlcPreparserCfg) -> Self {
        Self {
            obj,
            cfg,
            preparser: Mutex::new(None),
        }
    }

    /// Returns the existing preparser instance, creating it on first access.
    pub fn instance(&self) -> VlcResult<Arc<VlcPreparser>> {
        let mut guard = self
            .preparser
            .lock()
            .map_err(|_| VlcError::Generic(String::from("preparser mutex poisoned")))?;
        if let Some(ref existing) = *guard {
            return Ok(Arc::clone(existing));
        }
        let created = Arc::new(VlcPreparser::new(&self.obj, self.cfg.clone()));
        *guard = Some(Arc::clone(&created));
        Ok(created)
    }

    /// Returns the preparser instance if it has already been created.
    pub fn get(&self) -> Option<Arc<VlcPreparser>> {
        let guard = self.preparser.lock().ok()?;
        guard.as_ref().map(Arc::clone)
    }

    pub fn config(&self) -> &VlcPreparserCfg {
        &self.cfg
    }
}

/// Media library file abstraction (`medialibrary::fs::IFile`).
pub trait FsFile: Send + Sync + std::fmt::Debug {
    fn mrl(&self) -> &str;
    fn name(&self) -> &str;
}

/// Media library directory abstraction (`medialibrary::fs::IDirectory`).
pub trait FsDirectory: Send + Sync + std::fmt::Debug {
    fn mrl(&self) -> &str;
    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>>;
}

/// Media library storage/network device abstraction (`medialibrary::fs::IDevice`).
pub trait FsDevice: Send + Sync + std::fmt::Debug {
    fn uuid(&self) -> &str;
    fn scheme(&self) -> &str;
    fn is_removable(&self) -> bool;
    fn is_network(&self) -> bool;
    fn is_present(&self) -> bool;
    fn add_mountpoint(&self, mountpoint: &str);
    fn remove_mountpoint(&self, mountpoint: &str);
    fn matches_mountpoint(&self, mrl: &str) -> (bool, String);
    fn mountpoints(&self) -> Vec<String>;
}

/// Callback interface for device lister events (`medialibrary::IDeviceListerCb`).
pub trait DeviceListerCb: Send + Sync {
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool);
    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str);
    fn is_started(&self) -> bool;
}

/// Device discovery lister (`medialibrary::IDeviceLister`).
pub trait DeviceLister: Send + Sync + std::fmt::Debug {
    fn refresh(&self);
    fn start(&self, cb: Arc<dyn DeviceListerCb>) -> bool;
    fn stop(&self);
}

/// Callback interface notified when factory devices mount or unmount
/// (`medialibrary::fs::IFileSystemFactoryCb`).
pub trait FileSystemFactoryCb: Send + Sync + std::fmt::Debug {
    fn on_device_mounted(&self, device: &dyn FsDevice, mountpoint: &str);
    fn on_device_unmounted(&self, device: &dyn FsDevice, mountpoint: &str);
}

/// Minimal `medialibrary::IMediaLibrary` view required by `initialize`.
pub trait MediaLibrary: Send + Sync {
    fn device_lister(&self, scheme: &str) -> Option<Arc<dyn DeviceLister>>;
}

/// File system factory contract (`medialibrary::fs::IFileSystemFactory`).
pub trait FileSystemFactory: Send + Sync {
    fn initialize(&mut self, ml: &dyn MediaLibrary) -> bool;
    fn create_directory(&self, mrl: &str) -> VlcResult<Arc<dyn FsDirectory>>;
    fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>>;
    fn create_device(&self, uuid: &str) -> Option<Arc<dyn FsDevice>>;
    fn create_device_from_mrl(&self, path: &str) -> Option<Arc<dyn FsDevice>>;
    fn refresh_devices(&self);
    fn is_mrl_supported(&self, path: &str) -> bool;
    fn is_network_file_system(&self) -> bool;
    fn scheme(&self) -> &str;
    fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> bool;
    fn stop(&self);
    fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool;
}

/// Concrete pure-Rust file item produced by `SdDirectory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdFile {
    mrl: String,
    name: String,
}

impl SdFile {
    pub fn new(mrl: impl Into<String>) -> Self {
        let mrl = mrl.into();
        let name = mrl
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
        Self { mrl, name }
    }
}

impl FsFile for SdFile {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn name(&self) -> &str {
        &self.name
    }
}

/// Concrete pure-Rust directory item produced by `SdFileSystemFactory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdDirectory {
    mrl: String,
}

impl SdDirectory {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self { mrl: mrl.into() }
    }
}

impl FsDirectory for SdDirectory {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg(String::from("empty MRL")));
        }
        Ok(Arc::new(SdFile::new(mrl)))
    }
}

/// Concrete pure-Rust device item tracked by `SdFileSystemFactory`.
#[derive(Debug)]
pub struct SdDevice {
    uuid: String,
    scheme: String,
    removable: bool,
    network: bool,
    mountpoints: Mutex<Vec<String>>,
}

impl SdDevice {
    pub fn new(
        uuid: impl Into<String>,
        scheme: impl Into<String>,
        removable: bool,
        network: bool,
    ) -> Self {
        Self {
            uuid: uuid.into(),
            scheme: scheme.into(),
            removable,
            network,
            mountpoints: Mutex::new(Vec::new()),
        }
    }
}

impl FsDevice for SdDevice {
    fn uuid(&self) -> &str {
        &self.uuid
    }

    fn scheme(&self) -> &str {
        &self.scheme
    }

    fn is_removable(&self) -> bool {
        self.removable
    }

    fn is_network(&self) -> bool {
        self.network
    }

    fn is_present(&self) -> bool {
        self.mountpoints
            .lock()
            .map(|m| !m.is_empty())
            .unwrap_or(false)
    }

    fn add_mountpoint(&self, mountpoint: &str) {
        if let Ok(mut guard) = self.mountpoints.lock()
            && !guard
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(mountpoint))
        {
            guard.push(mountpoint.to_string());
        }
    }

    fn remove_mountpoint(&self, mountpoint: &str) {
        if let Ok(mut guard) = self.mountpoints.lock() {
            guard.retain(|existing| !existing.eq_ignore_ascii_case(mountpoint));
        }
    }

    fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        let Ok(guard) = self.mountpoints.lock() else {
            return (false, String::new());
        };
        let mut best: Option<&str> = None;
        for mp in guard.iter() {
            if starts_with_ignore_ascii_case(mrl, mp.as_str())
                && best.is_none_or(|prev| mp.len() > prev.len())
            {
                best = Some(mp.as_str());
            }
        }
        match best {
            Some(mp) => (true, mp.to_string()),
            None => (false, String::new()),
        }
    }

    fn mountpoints(&self) -> Vec<String> {
        self.mountpoints
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Default)]
struct SdFsState {
    callbacks: Option<Arc<dyn FileSystemFactoryCb>>,
    devices: Vec<Arc<dyn FsDevice>>,
}

/// Media library network/services-discovery file system factory
/// (`vlc::medialibrary::SDFileSystemFactory`).
#[derive(Debug)]
pub struct SdFileSystemFactory {
    parent: Arc<VlcObject>,
    scheme: String,
    is_network: bool,
    state: Mutex<SdFsState>,
    cond: Condvar,
    device_lister: Option<Arc<dyn DeviceLister>>,
    parser: LazyPreparser,
}

impl SdFileSystemFactory {
    /// Constructs a new factory bound to `parent` and URI `scheme` (e.g. `"smb://"`).
    pub fn new(parent: Arc<VlcObject>, scheme: impl Into<String>) -> Self {
        let scheme = scheme.into();
        let is_network = !scheme.eq_ignore_ascii_case("file://");
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: SD_FS_DEFAULT_PREPARSER_TIMEOUT,
            external_process: false,
        };
        let parser = LazyPreparser::new(Arc::clone(&parent), cfg);
        Self {
            parent,
            scheme,
            is_network,
            state: Mutex::new(SdFsState::default()),
            cond: Condvar::new(),
            device_lister: None,
            parser,
        }
    }

    /// Initializes the device lister from `ml` for this factory's `scheme`.
    pub fn initialize(&mut self, ml: &dyn MediaLibrary) -> bool {
        self.device_lister = ml.device_lister(&self.scheme);
        self.device_lister.is_some()
    }

    pub fn create_directory(&self, mrl: &str) -> VlcResult<Arc<dyn FsDirectory>> {
        if !self.is_mrl_supported(mrl) {
            return Err(VlcError::Unsupported(format!(
                "unsupported MRL '{mrl}' for scheme '{}'",
                self.scheme
            )));
        }
        Ok(Arc::new(SdDirectory::new(mrl)))
    }

    pub fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        let dir_mrl = extract_directory_mrl(mrl);
        let dir = self.create_directory(&dir_mrl)?;
        dir.file(mrl)
    }

    pub fn create_device(&self, uuid: &str) -> Option<Arc<dyn FsDevice>> {
        let guard = self.state.lock().ok()?;
        if guard.callbacks.is_none() {
            return None;
        }
        Self::device_by_uuid(&guard.devices, uuid)
    }

    pub fn create_device_from_mrl(&self, path: &str) -> Option<Arc<dyn FsDevice>> {
        let guard = self.state.lock().ok()?;
        if guard.callbacks.is_none() {
            return None;
        }
        Self::device_by_mrl(&guard.devices, path)
    }

    pub fn refresh_devices(&self) {
        if let Some(ref lister) = self.device_lister {
            lister.refresh();
        }
    }

    pub fn is_mrl_supported(&self, path: &str) -> bool {
        path.starts_with(&self.scheme)
    }

    pub fn is_network_file_system(&self) -> bool {
        self.is_network
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Starts the factory and registers `callbacks` with the underlying device lister.
    ///
    /// Note: Pass `Arc<Self>` to `start_with_self` when the lister needs callbacks
    /// routed back into this factory via `DeviceListerCb`.
    pub fn start_with_self(
        self: &Arc<Self>,
        callbacks: Arc<dyn FileSystemFactoryCb>,
    ) -> bool {
        {
            let Ok(mut guard) = self.state.lock() else {
                return false;
            };
            if guard.callbacks.is_some() {
                return false;
            }
            guard.callbacks = Some(callbacks);
        }
        match self.device_lister {
            Some(ref lister) => {
                let cb: Arc<dyn DeviceListerCb> = Arc::clone(self) as Arc<dyn DeviceListerCb>;
                if lister.start(cb) {
                    true
                } else {
                    if let Ok(mut guard) = self.state.lock() {
                        guard.callbacks = None;
                    }
                    false
                }
            }
            None => true,
        }
    }

    pub fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> bool {
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if guard.callbacks.is_some() {
            return false;
        }
        guard.callbacks = Some(callbacks);
        true
    }

    pub fn stop(&self) {
        if let Some(ref lister) = self.device_lister {
            lister.stop();
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.callbacks = None;
        }
        self.cond.notify_all();
    }

    pub fn libvlc(&self) -> Arc<LibvlcInt> {
        self.parent.instance()
    }

    pub fn get_preparser(&self) -> &LazyPreparser {
        &self.parser
    }

    pub fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) {
        if !starts_with_ignore_ascii_case(mountpoint, &self.scheme) {
            return;
        }

        let (device, callbacks) = {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            let device = match Self::device_by_uuid(&guard.devices, uuid) {
                Some(existing) => existing,
                None => {
                    let created: Arc<dyn FsDevice> = Arc::new(SdDevice::new(
                        uuid,
                        self.scheme.clone(),
                        removable,
                        self.is_network,
                    ));
                    guard.devices.push(Arc::clone(&created));
                    created
                }
            };
            device.add_mountpoint(mountpoint);
            let cb = guard.callbacks.as_ref().map(Arc::clone);
            (device, cb)
        };

        self.cond.notify_all();
        if let Some(cb) = callbacks {
            cb.on_device_mounted(device.as_ref(), mountpoint);
        }
    }

    pub fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
        if !starts_with_ignore_ascii_case(mountpoint, &self.scheme) {
            return;
        }

        let (device, callbacks) = {
            let Ok(guard) = self.state.lock() else {
                return;
            };
            let Some(device) = Self::device_by_uuid(&guard.devices, uuid) else {
                return;
            };
            let cb = guard.callbacks.as_ref().map(Arc::clone);
            (device, cb)
        };

        device.remove_mountpoint(mountpoint);
        if let Some(cb) = callbacks {
            cb.on_device_unmounted(device.as_ref(), mountpoint);
        }
    }

    pub fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool {
        let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        while Self::device_by_mrl(&guard.devices, mrl).is_none() {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline.saturating_duration_since(now);
            let Ok((next_guard, wait_res)) = self.cond.wait_timeout(guard, remaining) else {
                return false;
            };
            guard = next_guard;
            if wait_res.timed_out() && Self::device_by_mrl(&guard.devices, mrl).is_none() {
                return false;
            }
        }
        true
    }

    pub fn is_started(&self) -> bool {
        self.state
            .lock()
            .map(|g| g.callbacks.is_some())
            .unwrap_or(false)
    }

    fn device_by_uuid(devices: &[Arc<dyn FsDevice>], uuid: &str) -> Option<Arc<dyn FsDevice>> {
        devices
            .iter()
            .find(|d| d.uuid().eq_ignore_ascii_case(uuid))
            .map(Arc::clone)
    }

    fn device_by_mrl(devices: &[Arc<dyn FsDevice>], mrl: &str) -> Option<Arc<dyn FsDevice>> {
        let mut best_device: Option<Arc<dyn FsDevice>> = None;
        let mut best_len: usize = 0;

        for d in devices {
            let (matched, mountpoint) = d.matches_mountpoint(mrl);
            if !matched {
                continue;
            }
            if best_device.is_none() || mountpoint.len() > best_len {
                best_len = mountpoint.len();
                best_device = Some(Arc::clone(d));
            }
        }
        best_device
    }
}

impl FileSystemFactory for SdFileSystemFactory {
    fn initialize(&mut self, ml: &dyn MediaLibrary) -> bool {
        SdFileSystemFactory::initialize(self, ml)
    }

    fn create_directory(&self, mrl: &str) -> VlcResult<Arc<dyn FsDirectory>> {
        SdFileSystemFactory::create_directory(self, mrl)
    }

    fn create_file(&self, mrl: &str) -> VlcResult<Arc<dyn FsFile>> {
        SdFileSystemFactory::create_file(self, mrl)
    }

    fn create_device(&self, uuid: &str) -> Option<Arc<dyn FsDevice>> {
        SdFileSystemFactory::create_device(self, uuid)
    }

    fn create_device_from_mrl(&self, path: &str) -> Option<Arc<dyn FsDevice>> {
        SdFileSystemFactory::create_device_from_mrl(self, path)
    }

    fn refresh_devices(&self) {
        SdFileSystemFactory::refresh_devices(self);
    }

    fn is_mrl_supported(&self, path: &str) -> bool {
        SdFileSystemFactory::is_mrl_supported(self, path)
    }

    fn is_network_file_system(&self) -> bool {
        SdFileSystemFactory::is_network_file_system(self)
    }

    fn scheme(&self) -> &str {
        SdFileSystemFactory::scheme(self)
    }

    fn start(&self, callbacks: Arc<dyn FileSystemFactoryCb>) -> bool {
        SdFileSystemFactory::start(self, callbacks)
    }

    fn stop(&self) {
        SdFileSystemFactory::stop(self);
    }

    fn wait_for_device(&self, mrl: &str, timeout_ms: u32) -> bool {
        SdFileSystemFactory::wait_for_device(self, mrl, timeout_ms)
    }
}

impl DeviceListerCb for SdFileSystemFactory {
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) {
        SdFileSystemFactory::on_device_mounted(self, uuid, mountpoint, removable);
    }

    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
        SdFileSystemFactory::on_device_unmounted(self, uuid, mountpoint);
    }

    fn is_started(&self) -> bool {
        SdFileSystemFactory::is_started(self)
    }
}

fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn extract_directory_mrl(mrl: &str) -> String {
    let trimmed = mrl.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(idx) => trimmed[..=idx].to_string(),
        None => mrl.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingCallbacks {
        events: Mutex<Vec<(String, String, bool)>>,
    }

    impl FileSystemFactoryCb for RecordingCallbacks {
        fn on_device_mounted(&self, device: &dyn FsDevice, mountpoint: &str) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push((device.uuid().to_string(), mountpoint.to_string(), true));
            }
        }

        fn on_device_unmounted(&self, device: &dyn FsDevice, mountpoint: &str) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push((device.uuid().to_string(), mountpoint.to_string(), false));
            }
        }
    }

    #[derive(Debug, Default)]
    struct MockDeviceLister {
        refreshed: Mutex<u32>,
        started: Mutex<bool>,
    }

    impl DeviceLister for MockDeviceLister {
        fn refresh(&self) {
            if let Ok(mut guard) = self.refreshed.lock() {
                *guard += 1;
            }
        }

        fn start(&self, _cb: Arc<dyn DeviceListerCb>) -> bool {
            if let Ok(mut guard) = self.started.lock() {
                *guard = true;
            }
            true
        }

        fn stop(&self) {
            if let Ok(mut guard) = self.started.lock() {
                *guard = false;
            }
        }
    }

    struct MockMediaLibrary {
        lister: Arc<MockDeviceLister>,
    }

    impl MediaLibrary for MockMediaLibrary {
        fn device_lister(&self, scheme: &str) -> Option<Arc<dyn DeviceLister>> {
            if scheme == "smb://" {
                Some(Arc::clone(&self.lister) as Arc<dyn DeviceLister>)
            } else {
                None
            }
        }
    }

    #[test]
    fn scheme_and_network_detection() {
        let obj = Arc::new(VlcObject::default());
        let smb = SdFileSystemFactory::new(Arc::clone(&obj), "smb://");
        assert!(smb.is_network_file_system());
        assert_eq!(smb.scheme(), "smb://");
        assert!(smb.is_mrl_supported("smb://nas/share/movie.mkv"));
        assert!(!smb.is_mrl_supported("ftp://nas/share/movie.mkv"));

        let local = SdFileSystemFactory::new(obj, "file://");
        assert!(!local.is_network_file_system());
        assert!(local.is_mrl_supported("file:///media/music"));
    }

    #[test]
    fn device_mount_lookup_longest_prefix_and_unmount() {
        let obj = Arc::new(VlcObject::default());
        let cb = Arc::new(RecordingCallbacks::default());
        let lister = Arc::new(MockDeviceLister::default());
        let ml = MockMediaLibrary {
            lister: Arc::clone(&lister),
        };

        let mut factory = SdFileSystemFactory::new(obj, "smb://");
        assert!(factory.initialize(&ml));
        let factory = Arc::new(factory);
        assert!(factory.start_with_self(Arc::clone(&cb) as Arc<dyn FileSystemFactoryCb>));
        assert!(factory.is_started());

        factory.on_device_mounted("uuid-root", "smb://server/", false);
        factory.on_device_mounted("uuid-sub", "smb://server/media/", true);

        let dev = factory
            .create_device_from_mrl("smb://server/media/track.flac")
            .expect("matching device");
        assert_eq!(dev.uuid(), "uuid-sub");
        assert!(dev.is_removable());

        assert!(factory.wait_for_device("smb://server/media/track.flac", 0));
        assert!(!factory.wait_for_device("smb://other/share/a.mp3", 1));

        factory.on_device_unmounted("UUID-SUB", "SMB://server/media/");
        assert!(!dev.is_present());

        factory.stop();
        assert!(!factory.is_started());
        assert!(factory.create_device("uuid-root").is_none());

        let events = cb.events.lock().expect("events lock");
        assert_eq!(events.len(), 3);
        assert_eq!(events[2], (String::from("uuid-sub"), String::from("SMB://server/media/"), false));
    }

    #[test]
    fn lazy_preparser_and_directory_file_creation() {
        let libvlc = Arc::new(LibvlcInt {
            instance_id: 42,
            name: String::from("test-vlc"),
        });
        let obj = Arc::new(VlcObject::new("sd_fs", Arc::clone(&libvlc)));
        let factory = SdFileSystemFactory::new(obj, "smb://");

        assert_eq!(factory.libvlc(), libvlc);
        assert!(factory.get_preparser().get().is_none());
        let p1 = factory.get_preparser().instance().expect("create preparser");
        let p2 = factory.get_preparser().instance().expect("reuse preparser");
        assert!(Arc::ptr_eq(&p1, &p2));
        assert_eq!(p1.cfg.timeout, vlc_tick_from_sec(15));
        assert_eq!(p1.cfg.types, VLC_PREPARSER_TYPE_PARSE);

        let file = factory
            .create_file("smb://host/share/song.mp3")
            .expect("create file");
        assert_eq!(file.mrl(), "smb://host/share/song.mp3");
        assert_eq!(file.name(), "song.mp3");
        assert!(factory.create_directory("http://host/song.mp3").is_err());
    }
}
