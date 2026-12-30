//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/mtp.c`.
//!
//! Original upstream provenance:
//! - File: `modules/services_discovery/mtp.c`
//! - Copyright (C) 2009 the VideoLAN team
//! - Author: Fabio Ritrovato <exsephiroth87@gmail.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Discovers Media Transfer Protocol (MTP) devices and exposes each attached
//! device as a root node item containing its audio/media track sub-items.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, Once};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Module short name (`set_shortname("MTP")`).
pub const MTP_SHORTNAME: &str = "MTP";
/// Module description (`N_("MTP devices")`).
pub const MTP_DESCRIPTION: &str = "MTP devices";
/// Services discovery probe name (`VLC_SD_PROBE_HELPER("mtp", ...)`).
pub const MTP_PROBE_NAME: &str = "mtp";
/// Module capability (`"services_discovery"`).
pub const MTP_CAPABILITY: &str = "services_discovery";
/// Worker thread name (`vlc_thread_set_name("vlc-mtp")`).
pub const MTP_THREAD_NAME: &str = "vlc-mtp";
/// Polling interval in milliseconds (`VLC_TICK_FROM_MS(500)`).
pub const MTP_POLL_INTERVAL_MS: i64 = 500;
/// Polling interval in VLC ticks.
pub const MTP_POLL_INTERVAL: VlcTick = vlc_tick_from_ms(MTP_POLL_INTERVAL_MS);
/// Indefinite input item duration (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;
/// Default fallback device name when neither friendly nor model name is set.
pub const DEFAULT_DEVICE_NAME: &str = "MTP Device";

/// Services discovery category (`SD_CAT_DEVICES`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ServicesDiscoveryCategory {
    Devices,
}

/// Module subcategory (`SUBCAT_PLAYLIST_SD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleSubcategory {
    PlaylistSd,
}

/// Input item type (`ITEM_TYPE_NODE`, `ITEM_TYPE_FILE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MtpItemType {
    Node,
    File,
}

/// Module descriptor metadata mirroring `vlc_module_begin()` / `VLC_SD_PROBE_HELPER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MtpModuleDescriptor {
    pub probe_name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: ModuleSubcategory,
    pub sd_category: ServicesDiscoveryCategory,
    pub cannot_unload_broken_library: bool,
}

/// Static module descriptor matching `modules/services_discovery/mtp.c`.
pub const MTP_MODULE_DESCRIPTOR: MtpModuleDescriptor = MtpModuleDescriptor {
    probe_name: MTP_PROBE_NAME,
    shortname: MTP_SHORTNAME,
    description: MTP_DESCRIPTION,
    capability: MTP_CAPABILITY,
    score: 0,
    subcategory: ModuleSubcategory::PlaylistSd,
    sd_category: ServicesDiscoveryCategory::Devices,
    cannot_unload_broken_library: true,
};

/// Global one-time initializer guard matching `static vlc_once_t mtp_init_once`.
static MTP_INIT_ONCE: Once = Once::new();

/// Ensures `libmtp` global initialization runs at most once per process (`vlc_libmtp_init`).
pub fn ensure_libmtp_init<F>(init_fn: F)
where
    F: FnOnce(),
{
    MTP_INIT_ONCE.call_once(init_fn);
}

/// USB device entry metadata (`LIBMTP_device_entry_t` subset used by `mtp.c`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct MtpDeviceEntry {
    pub vendor_id: u16,
    pub product_id: u16,
}

/// Raw detected MTP device (`LIBMTP_raw_device_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct MtpRawDevice {
    pub bus_location: u32,
    pub devnum: u8,
    pub device_entry: MtpDeviceEntry,
}

/// Track metadata returned by libmtp (`LIBMTP_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MtpTrack {
    pub item_id: u32,
    pub filename: String,
    pub title: String,
    pub artist: Option<String>,
    pub genre: Option<String>,
    pub album: Option<String>,
    pub tracknumber: u16,
    pub rating: u16,
    pub date: Option<String>,
    pub duration_ms: u64,
}

/// Result of `LIBMTP_Detect_Raw_Devices`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MtpDetectResult {
    /// `LIBMTP_ERROR_NONE`: raw devices detected.
    Devices(Vec<MtpRawDevice>),
    /// `LIBMTP_ERROR_NO_DEVICE_ATTACHED`: no MTP devices currently attached.
    NoDeviceAttached,
    /// Any other libmtp error; device list is left unchanged.
    Error(String),
}

/// Represents a discovered playlist/services-discovery input item (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MtpInputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: MtpItemType,
    pub is_local: bool,
    pub meta: VlcMeta,
}

impl MtpInputItem {
    /// Mirrors `input_item_NewExt`.
    pub fn new_ext(
        id: u64,
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: MtpItemType,
        is_local: bool,
    ) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            is_local,
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `input_item_New(psz_uri, psz_name)`.
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self::new_ext(id, uri, name, INPUT_DURATION_INDEFINITE, MtpItemType::File, true)
    }
}

/// Per-device discovery state (`mtp_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MtpDevice {
    pub root: MtpInputItem,
    pub items: Vec<MtpInputItem>,
    pub name: String,
    pub bus: u32,
    pub dev: u8,
    pub product_id: u16,
}

/// Log severity emitted during MTP discovery.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MtpLogLevel {
    Debug,
    Warn,
    Error,
}

/// Services discovery notifications emitted to the VLC playlist/media library.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryEvent {
    /// `services_discovery_AddItem(p_sd, mtp_device->root)`
    ItemAdded(MtpInputItem),
    /// `services_discovery_AddSubItem(p_sd, device->root, p_input)`
    SubItemAdded {
        parent_id: u64,
        item: MtpInputItem,
    },
    /// `services_discovery_RemoveItem(p_sd, device->root)`
    ItemRemoved { item_id: u64 },
    /// Diagnostic message (`msg_Dbg`, `msg_Warn`, `msg_Err`).
    Log {
        level: MtpLogLevel,
        message: String,
    },
}

/// Trait abstracting `libmtp` device operations for pure-Rust execution & testing.
pub trait MtpBackend: Send + Sync + 'static {
    /// `LIBMTP_Init()`
    fn init(&self);

    /// `LIBMTP_Detect_Raw_Devices()`
    fn detect_raw_devices(&self) -> MtpDetectResult;

    /// `LIBMTP_Open_Raw_Device()` — returns `None` when the device cannot be opened
    /// (e.g., already mounted by another driver).
    fn open_raw_device(&self, raw: &MtpRawDevice) -> Option<Box<dyn MtpDeviceSession>>;
}

/// An opened MTP device session (`LIBMTP_mtpdevice_t`).
pub trait MtpDeviceSession {
    /// `LIBMTP_Get_Friendlyname()`
    fn friendly_name(&self) -> Option<String>;

    /// `LIBMTP_Get_Modelname()`
    fn model_name(&self) -> Option<String>;

    /// `LIBMTP_Get_Tracklisting_With_Callback()`
    fn track_listing(&self) -> Vec<MtpTrack>;
}

/// Resolves the display name of an opened MTP device (`GetDeviceName`).
///
/// Order: non-empty friendly name -> non-empty model name -> `"MTP Device"`.
pub fn get_device_name(session: &dyn MtpDeviceSession) -> String {
    if let Some(name) = session.friendly_name().filter(|n| !n.is_empty()) {
        return name;
    }
    if let Some(name) = session.model_name().filter(|n| !n.is_empty()) {
        return name;
    }
    DEFAULT_DEVICE_NAME.to_owned()
}

/// Builds the `mtp://` URI for a track (`AddTrack`).
///
/// Mirrors `mtp://%"PRIu32":%"PRIu8":%"PRIu16":%d%s` with `rindex(filename, '.')`.
/// When `filename` has no `'.'`, an empty extension suffix is used safely.
pub fn build_track_uri(device: &MtpDevice, item_id: u32, filename: &str) -> String {
    let extension = filename
        .rfind('.')
        .map(|idx| &filename[idx..])
        .unwrap_or("");
    format!(
        "mtp://{}:{}:{}:{}{}",
        device.bus, device.dev, device.product_id, item_id, extension
    )
}

/// Finds the index of a raw device matching `(bus_location, devnum)` (`FindRawDevice`).
pub fn find_raw_device(
    raw_devices: &[MtpRawDevice],
    bus_location: u32,
    devnum: u8,
) -> Option<usize> {
    raw_devices
        .iter()
        .position(|d| d.bus_location == bus_location && d.devnum == devnum)
}

/// Finds the index of a tracked `MtpDevice` matching `(bus_location, devnum)` (`FindDevice`).
pub fn find_device(devices: &[MtpDevice], bus_location: u32, devnum: u8) -> Option<usize> {
    devices
        .iter()
        .position(|d| d.bus == bus_location && d.dev == devnum)
}

/// State container mirroring `services_discovery_sys_t` + event sink for `services_discovery_t`.
#[derive(Debug)]
pub struct MtpDiscoveryState {
    pub description: &'static str,
    pub devices: Vec<MtpDevice>,
    pub events: Vec<ServicesDiscoveryEvent>,
    next_item_id: AtomicU64,
}

impl Default for MtpDiscoveryState {
    fn default() -> Self {
        Self::new()
    }
}

impl MtpDiscoveryState {
    /// Creates an empty discovery state (`Open`).
    pub fn new() -> Self {
        Self {
            description: MTP_DESCRIPTION,
            devices: Vec::new(),
            events: Vec::new(),
            next_item_id: AtomicU64::new(1),
        }
    }

    fn alloc_item_id(&self) -> u64 {
        self.next_item_id.fetch_add(1, Ordering::Relaxed)
    }

    fn push_log(&mut self, level: MtpLogLevel, message: impl Into<String>) {
        self.events.push(ServicesDiscoveryEvent::Log {
            level,
            message: message.into(),
        });
    }

    /// Creates a new `MtpDevice` (`DeviceNew`).
    pub fn device_new(&self, name: impl Into<String>, bus: u32, dev: u8, product_id: u16) -> MtpDevice {
        let name = name.into();
        let root_id = self.alloc_item_id();
        let root = MtpInputItem::new_ext(
            root_id,
            "vlc://nop",
            name.clone(),
            INPUT_DURATION_INDEFINITE,
            MtpItemType::Node,
            true,
        );
        MtpDevice {
            root,
            items: Vec::new(),
            name,
            bus,
            dev,
            product_id,
        }
    }

    /// Adds a single track to `device` and emits `SubItemAdded` (`AddTrack`).
    pub fn add_track(&mut self, device_idx: usize, track: &MtpTrack) {
        let Some(device) = self.devices.get(device_idx) else {
            return;
        };
        let uri = build_track_uri(device, track.item_id, &track.filename);
        let root_id = device.root.id;
        let item_id = self.alloc_item_id();

        let mut item = MtpInputItem::new(item_id, uri, track.title.clone());
        if let Some(ref artist) = track.artist {
            item.meta.set("artist", artist.clone());
        }
        if let Some(ref genre) = track.genre {
            item.meta.set("genre", genre.clone());
        }
        if let Some(ref album) = track.album {
            item.meta.set("album", album.clone());
        }
        item.meta.set("track_number", track.tracknumber.to_string());
        item.meta.set("rating", track.rating.to_string());
        if let Some(ref date) = track.date {
            item.meta.set("date", date.clone());
        }

        let duration_ms = i64::try_from(track.duration_ms).unwrap_or(i64::MAX);
        item.duration = vlc_tick_from_ms(duration_ms);

        self.devices[device_idx].items.push(item.clone());
        self.events.push(ServicesDiscoveryEvent::SubItemAdded {
            parent_id: root_id,
            item,
        });
    }

    /// Opens a newly detected raw MTP device and enumerates its tracks (`AddDevice`).
    pub fn add_device(
        &mut self,
        backend: &dyn MtpBackend,
        raw_device: &MtpRawDevice,
    ) -> VlcResult<()> {
        let Some(session) = backend.open_raw_device(raw_device) else {
            self.push_log(
                MtpLogLevel::Debug,
                "The device seems to be mounted, unmount it first",
            );
            return Err(VlcError::Generic(
                "unable to open MTP raw device (possibly mounted)".to_owned(),
            ));
        };

        let name = get_device_name(session.as_ref());
        self.push_log(MtpLogLevel::Debug, format!("Found device: {name}"));

        let mtp_device = self.device_new(
            name,
            raw_device.bus_location,
            raw_device.devnum,
            raw_device.device_entry.product_id,
        );
        let root_item = mtp_device.root.clone();
        self.devices.push(mtp_device);
        let device_idx = self.devices.len() - 1;

        self.events.push(ServicesDiscoveryEvent::ItemAdded(root_item));

        let tracks = session.track_listing();
        if tracks.is_empty() {
            self.push_log(MtpLogLevel::Warn, "No tracks on the device");
        } else {
            for track in &tracks {
                let artist = track.artist.as_deref().unwrap_or("");
                self.push_log(
                    MtpLogLevel::Debug,
                    format!("Track found: {artist} - {}", track.title),
                );
                self.add_track(device_idx, track);
            }
        }

        drop(session);
        Ok(())
    }

    /// Removes a device and emits `ItemRemoved` for its root node (`CloseDevice`).
    pub fn close_device(&mut self, device_idx: usize) {
        if device_idx >= self.devices.len() {
            return;
        }
        let device = self.devices.remove(device_idx);
        self.events.push(ServicesDiscoveryEvent::ItemRemoved {
            item_id: device.root.id,
        });
    }

    /// Reconciles active devices against the latest raw-device snapshot (`UpdateDevices`).
    pub fn update_devices(&mut self, backend: &dyn MtpBackend, raw_devices: &[MtpRawDevice]) {
        // Remove devices that have disappeared (iterate in reverse so indices stay valid).
        let mut idx = self.devices.len();
        while idx > 0 {
            idx -= 1;
            let bus = self.devices[idx].bus;
            let dev = self.devices[idx].dev;
            if find_raw_device(raw_devices, bus, dev).is_none() {
                self.push_log(MtpLogLevel::Debug, "Device disconnected");
                self.close_device(idx);
            }
        }

        // Add newly detected devices.
        for raw_device in raw_devices {
            if find_device(&self.devices, raw_device.bus_location, raw_device.devnum).is_none() {
                self.push_log(MtpLogLevel::Debug, "New device detected");
                if self.add_device(backend, raw_device).is_err() {
                    self.push_log(MtpLogLevel::Error, "Could not add MTP device");
                }
            }
        }
    }

    /// Executes a single detection cycle matching one iteration of `Run`.
    pub fn poll_once(&mut self, backend: &dyn MtpBackend) {
        match backend.detect_raw_devices() {
            MtpDetectResult::Devices(raw_devices) => {
                self.update_devices(backend, &raw_devices);
            }
            MtpDetectResult::NoDeviceAttached => {
                self.update_devices(backend, &[]);
            }
            MtpDetectResult::Error(_) => {}
        }
    }

    /// Drains all accumulated discovery events since the previous drain.
    pub fn drain_events(&mut self) -> Vec<ServicesDiscoveryEvent> {
        std::mem::take(&mut self.events)
    }
}

/// Running MTP services-discovery instance (`Open` / `Run` / `Close`).
pub struct MtpService {
    state: Arc<Mutex<MtpDiscoveryState>>,
    stop_signal: Arc<(Mutex<bool>, Condvar)>,
    closed: AtomicBool,
    worker: Option<JoinHandle<()>>,
}

impl MtpService {
    /// Opens the MTP services discovery module using the standard 500 ms poll interval (`Open`).
    pub fn open<B: MtpBackend>(backend: Arc<B>) -> VlcResult<Self> {
        Self::open_with_interval(
            backend,
            Duration::from_millis(MTP_POLL_INTERVAL_MS as u64),
        )
    }

    /// Opens the MTP services discovery module with a configurable poll interval.
    pub fn open_with_interval<B: MtpBackend>(
        backend: Arc<B>,
        poll_interval: Duration,
    ) -> VlcResult<Self> {
        ensure_libmtp_init(|| backend.init());

        let state = Arc::new(Mutex::new(MtpDiscoveryState::new()));
        let stop_signal = Arc::new((Mutex::new(false), Condvar::new()));

        let thread_state = Arc::clone(&state);
        let thread_stop = Arc::clone(&stop_signal);
        let thread_backend = Arc::clone(&backend);

        let handle = thread::Builder::new()
            .name(MTP_THREAD_NAME.to_owned())
            .spawn(move || {
                run_loop(thread_backend.as_ref(), &thread_state, &thread_stop, poll_interval);
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn {MTP_THREAD_NAME}: {e}")))?;

        Ok(Self {
            state,
            stop_signal,
            closed: AtomicBool::new(false),
            worker: Some(handle),
        })
    }

    /// Returns a snapshot of the currently tracked devices.
    pub fn devices_snapshot(&self) -> Vec<MtpDevice> {
        self.state
            .lock()
            .map(|g| g.devices.clone())
            .unwrap_or_default()
    }

    /// Drains all emitted events (`ItemAdded`, `SubItemAdded`, `ItemRemoved`, `Log`).
    pub fn drain_events(&self) -> Vec<ServicesDiscoveryEvent> {
        self.state
            .lock()
            .map(|mut g| g.drain_events())
            .unwrap_or_default()
    }

    /// Cancels the worker thread, joins it, and clears tracked devices (`Close`).
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return;
        }
        let (lock, cvar) = &*self.stop_signal;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.devices.clear();
        }
    }
}

impl Drop for MtpService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_loop(
    backend: &dyn MtpBackend,
    state: &Mutex<MtpDiscoveryState>,
    stop_signal: &(Mutex<bool>, Condvar),
    poll_interval: Duration,
) {
    let (lock, cvar) = stop_signal;
    loop {
        if lock.lock().map(|stopped| *stopped).unwrap_or(true) {
            break;
        }

        if let Ok(mut guard) = state.lock() {
            guard.poll_once(backend);
        }

        let Ok(guard) = lock.lock() else {
            break;
        };
        if *guard {
            break;
        }
        let (guard_after, _) = match cvar.wait_timeout(guard, poll_interval) {
            Ok(res) => res,
            Err(_) => break,
        };
        if *guard_after {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockSession {
        friendly: Option<String>,
        model: Option<String>,
        tracks: Vec<MtpTrack>,
    }

    impl MtpDeviceSession for MockSession {
        fn friendly_name(&self) -> Option<String> {
            self.friendly.clone()
        }

        fn model_name(&self) -> Option<String> {
            self.model.clone()
        }

        fn track_listing(&self) -> Vec<MtpTrack> {
            self.tracks.clone()
        }
    }

    struct MockBackend {
        init_calls: AtomicUsize,
        poll_calls: AtomicUsize,
        detect_result: Mutex<MtpDetectResult>,
        sessions: Mutex<Vec<(u32, u8, Option<MockSessionData>)>>,
    }

    #[derive(Clone)]
    struct MockSessionData {
        friendly: Option<String>,
        model: Option<String>,
        tracks: Vec<MtpTrack>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                init_calls: AtomicUsize::new(0),
                poll_calls: AtomicUsize::new(0),
                detect_result: Mutex::new(MtpDetectResult::NoDeviceAttached),
                sessions: Mutex::new(Vec::new()),
            }
        }

        fn set_detect(&self, res: MtpDetectResult) {
            *self.detect_result.lock().unwrap() = res;
        }

        fn set_session(&self, bus: u32, dev: u8, data: Option<MockSessionData>) {
            let mut guard = self.sessions.lock().unwrap();
            guard.retain(|(b, d, _)| !(*b == bus && *d == dev));
            guard.push((bus, dev, data));
        }
    }

    impl MtpBackend for MockBackend {
        fn init(&self) {
            self.init_calls.fetch_add(1, Ordering::Relaxed);
        }

        fn detect_raw_devices(&self) -> MtpDetectResult {
            self.poll_calls.fetch_add(1, Ordering::Relaxed);
            self.detect_result.lock().unwrap().clone()
        }

        fn open_raw_device(&self, raw: &MtpRawDevice) -> Option<Box<dyn MtpDeviceSession>> {
            let guard = self.sessions.lock().unwrap();
            let entry = guard
                .iter()
                .find(|(b, d, _)| *b == raw.bus_location && *d == raw.devnum)?;
            let data = entry.2.as_ref()?.clone();
            Some(Box::new(MockSession {
                friendly: data.friendly,
                model: data.model,
                tracks: data.tracks,
            }))
        }
    }

    #[test]
    fn test_get_device_name_fallback() {
        let friendly = MockSession {
            friendly: Some("Pixel 9".into()),
            model: Some("MTP Model".into()),
            tracks: vec![],
        };
        assert_eq!(get_device_name(&friendly), "Pixel 9");

        let model_only = MockSession {
            friendly: Some(String::new()),
            model: Some("Walkman NW".into()),
            tracks: vec![],
        };
        assert_eq!(get_device_name(&model_only), "Walkman NW");

        let fallback = MockSession {
            friendly: None,
            model: Some(String::new()),
            tracks: vec![],
        };
        assert_eq!(get_device_name(&fallback), DEFAULT_DEVICE_NAME);
    }

    #[test]
    fn test_build_track_uri_and_add_track_metadata() {
        let mut state = MtpDiscoveryState::new();
        let dev = state.device_new("Player", 2, 7, 0x1234);
        state.devices.push(dev);

        let track = MtpTrack {
            item_id: 42,
            filename: "01.track.flac".into(),
            title: "Track One".into(),
            artist: Some("Artist".into()),
            genre: Some("Electronic".into()),
            album: Some("Album".into()),
            tracknumber: 1,
            rating: 5,
            date: Some("2025".into()),
            duration_ms: 12_345,
        };
        state.add_track(0, &track);

        let added = &state.devices[0].items[0];
        assert_eq!(added.uri, "mtp://2:7:4660:42.flac");
        assert_eq!(added.name, "Track One");
        assert_eq!(added.duration, vlc_tick_from_ms(12_345));
        assert_eq!(added.meta.get("artist"), Some("Artist"));
        assert_eq!(added.meta.get("genre"), Some("Electronic"));
        assert_eq!(added.meta.get("album"), Some("Album"));
        assert_eq!(added.meta.get("track_number"), Some("1"));
        assert_eq!(added.meta.get("rating"), Some("5"));
        assert_eq!(added.meta.get("date"), Some("2025"));

        // Filename without '.' produces empty extension safely.
        let no_ext_uri = build_track_uri(&state.devices[0], 99, "noext");
        assert_eq!(no_ext_uri, "mtp://2:7:4660:99");
    }

    #[test]
    fn test_update_devices_add_and_remove_lifecycle() {
        let backend = MockBackend::new();
        let raw1 = MtpRawDevice {
            bus_location: 1,
            devnum: 3,
            device_entry: MtpDeviceEntry {
                vendor_id: 0x18d1,
                product_id: 0x4ee1,
            },
        };
        let raw2 = MtpRawDevice {
            bus_location: 1,
            devnum: 4,
            device_entry: MtpDeviceEntry {
                vendor_id: 0x054c,
                product_id: 0x0abc,
            },
        };
        backend.set_session(
            1,
            3,
            Some(MockSessionData {
                friendly: Some("Phone".into()),
                model: None,
                tracks: vec![MtpTrack {
                    item_id: 10,
                    filename: "song.mp3".into(),
                    title: "Song".into(),
                    duration_ms: 1000,
                    ..Default::default()
                }],
            }),
        );
        backend.set_session(
            1,
            4,
            Some(MockSessionData {
                friendly: None,
                model: Some("DAP".into()),
                tracks: vec![],
            }),
        );

        let mut state = MtpDiscoveryState::new();
        backend.set_detect(MtpDetectResult::Devices(vec![raw1]));
        state.poll_once(&backend);
        assert_eq!(state.devices.len(), 1);
        assert_eq!(state.devices[0].name, "Phone");
        assert_eq!(state.devices[0].items.len(), 1);
        let root1_id = state.devices[0].root.id;

        // Re-polling with identical device does not duplicate it.
        let _ = state.drain_events();
        state.poll_once(&backend);
        assert_eq!(state.devices.len(), 1);
        assert!(state.drain_events().is_empty());

        // Detach raw1, attach raw2.
        backend.set_detect(MtpDetectResult::Devices(vec![raw2]));
        state.poll_once(&backend);
        assert_eq!(state.devices.len(), 1);
        assert_eq!(state.devices[0].name, "DAP");

        let events = state.drain_events();
        assert!(events.iter().any(|e| matches!(
            e,
            ServicesDiscoveryEvent::ItemRemoved { item_id } if *item_id == root1_id
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            ServicesDiscoveryEvent::ItemAdded(item) if item.name == "DAP"
        )));

        // NoDeviceAttached clears remaining devices.
        backend.set_detect(MtpDetectResult::NoDeviceAttached);
        state.poll_once(&backend);
        assert!(state.devices.is_empty());
        assert_eq!(backend.poll_calls.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn test_mounted_device_error_and_detect_error_preserves_state() {
        let backend = MockBackend::new();
        let raw_ok = MtpRawDevice {
            bus_location: 2,
            devnum: 1,
            device_entry: MtpDeviceEntry {
                vendor_id: 1,
                product_id: 2,
            },
        };
        let raw_mounted = MtpRawDevice {
            bus_location: 2,
            devnum: 2,
            device_entry: MtpDeviceEntry {
                vendor_id: 1,
                product_id: 3,
            },
        };
        backend.set_session(
            2,
            1,
            Some(MockSessionData {
                friendly: Some("MountedOk".into()),
                model: None,
                tracks: vec![],
            }),
        );
        backend.set_session(2, 2, None);

        let mut state = MtpDiscoveryState::new();
        backend.set_detect(MtpDetectResult::Devices(vec![raw_ok, raw_mounted]));
        state.poll_once(&backend);
        assert_eq!(state.devices.len(), 1);
        assert_eq!(state.devices[0].name, "MountedOk");

        // Error in detection keeps previously tracked devices intact.
        backend.set_detect(MtpDetectResult::Error("usb reset".into()));
        state.poll_once(&backend);
        assert_eq!(state.devices.len(), 1);
    }

    #[test]
    fn test_service_open_and_close_fast() {
        let backend = Arc::new(MockBackend::new());
        let service = MtpService::open_with_interval(
            Arc::clone(&backend),
            Duration::from_millis(1),
        )
        .expect("MtpService::open_with_interval");

        assert!(service.devices_snapshot().is_empty());
        assert_eq!(MTP_POLL_INTERVAL, 500_000);
        assert_eq!(MTP_MODULE_DESCRIPTOR.probe_name, "mtp");
        let _ = backend.init_calls.load(Ordering::Relaxed);
        let _ = service.drain_events();

        service.close();
    }
}
