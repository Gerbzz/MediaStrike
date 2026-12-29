//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media_discoverer.h`.
//!
//! Upstream source: `include/vlc/libvlc_media_discoverer.h` (~217 LOC)
//! Upstream authors: Clément Stenac, Jean-Paul Saman, Pierre d'Herbemont
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!                   compatible with VideoLAN's GPL-2.0-or-later distribution terms.
//!
//! LibVLC media discovery finds available media via service discovery plugins:
//! local user directories, hardware peripherals, LAN/WAN services (UPnP, SMB, SAP),
//! or Internet podcasts/radios.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Current supported version of [`LibvlcMediaDiscovererCbs`].
///
/// Matches `struct libvlc_media_discoverer_cbs::version` (`0` in LibVLC 3.0/4.0).
pub const LIBVLC_MEDIA_DISCOVERER_CBS_VERSION: u32 = 0;

/// Category of a media discoverer (`libvlc_media_discoverer_category_t`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum LibvlcMediaDiscovererCategory {
    /// Devices, like portable music players (`libvlc_media_discoverer_devices`).
    Devices = 0,
    /// LAN/WAN services, like UPnP, SMB, or SAP (`libvlc_media_discoverer_lan`).
    Lan = 1,
    /// Podcasts (`libvlc_media_discoverer_podcasts`).
    Podcasts = 2,
    /// Local directories, like Video, Music or Pictures (`libvlc_media_discoverer_localdirs`).
    LocalDirs = 3,
}

impl LibvlcMediaDiscovererCategory {
    /// Converts a raw integer category discriminant into [`LibvlcMediaDiscovererCategory`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Devices),
            1 => Some(Self::Lan),
            2 => Some(Self::Podcasts),
            3 => Some(Self::LocalDirs),
            _ => None,
        }
    }

    /// Returns the canonical lowercase category label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Devices => "devices",
            Self::Lan => "lan",
            Self::Podcasts => "podcasts",
            Self::LocalDirs => "localdirs",
        }
    }
}

impl fmt::Display for LibvlcMediaDiscovererCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Media discoverer description (`libvlc_media_discoverer_description_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaDiscovererDescription {
    /// Short service name (`psz_name`), passed to [`libvlc_media_discoverer_new`].
    pub name: String,
    /// Human-readable service name (`psz_longname`).
    pub long_name: String,
    /// Service category (`i_cat`).
    pub category: LibvlcMediaDiscovererCategory,
}

impl LibvlcMediaDiscovererDescription {
    /// Creates a new media discoverer service description.
    pub fn new(
        name: impl Into<String>,
        long_name: impl Into<String>,
        category: LibvlcMediaDiscovererCategory,
    ) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
            category,
        }
    }
}

/// Self-contained representation of `libvlc_media_t` for media discovery events.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMedia {
    /// Media resource locator (MRL / URI).
    pub mrl: String,
    /// Optional human-readable media title.
    pub title: Option<String>,
    /// Associated media metadata.
    pub meta: VlcMeta,
}

impl LibvlcMedia {
    /// Creates a discovered media item from an MRL.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            title: None,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a discovered media item with an MRL and display title.
    pub fn with_title(mrl: impl Into<String>, title: impl Into<String>) -> Self {
        let title = title.into();
        let mut meta = VlcMeta::new();
        meta.set("title", title.clone());
        Self {
            mrl: mrl.into(),
            title: Some(title),
            meta,
        }
    }
}

/// Callback invoked when the discoverer adds a media item (`on_media_added`).
///
/// Arguments are `(parent, media)`, where `parent` is `None` for top-level items.
pub type OnMediaAddedCallback = Arc<dyn Fn(Option<&LibvlcMedia>, &LibvlcMedia) + Send + Sync>;

/// Callback invoked when the discoverer removes a media item (`on_media_removed`).
pub type OnMediaRemovedCallback = Arc<dyn Fn(&LibvlcMedia) + Send + Sync>;

/// Callbacks for [`libvlc_media_discoverer_new`] (`struct libvlc_media_discoverer_cbs`).
#[derive(Clone)]
pub struct LibvlcMediaDiscovererCbs {
    /// Version of the callback struct (`LIBVLC_MEDIA_DISCOVERER_CBS_VERSION`).
    pub version: u32,
    /// Optional notification invoked when a media item is discovered.
    pub on_media_added: Option<OnMediaAddedCallback>,
    /// Optional notification invoked when a media item is removed.
    pub on_media_removed: Option<OnMediaRemovedCallback>,
}

impl Default for LibvlcMediaDiscovererCbs {
    fn default() -> Self {
        Self {
            version: LIBVLC_MEDIA_DISCOVERER_CBS_VERSION,
            on_media_added: None,
            on_media_removed: None,
        }
    }
}

impl fmt::Debug for LibvlcMediaDiscovererCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcMediaDiscovererCbs")
            .field("version", &self.version)
            .field("on_media_added", &self.on_media_added.is_some())
            .field("on_media_removed", &self.on_media_removed.is_some())
            .finish()
    }
}

/// Registered service entry inside [`LibvlcInstance`].
#[derive(Debug, Clone)]
struct RegisteredDiscovererService {
    description: LibvlcMediaDiscovererDescription,
    seed_media: Vec<(Option<LibvlcMedia>, LibvlcMedia)>,
}

/// Pure-Rust representation of `libvlc_instance_t` hosting registered service discoverers.
#[derive(Debug, Clone)]
pub struct LibvlcInstance {
    services: BTreeMap<String, RegisteredDiscovererService>,
}

impl Default for LibvlcInstance {
    fn default() -> Self {
        Self::with_builtin_services()
    }
}

impl LibvlcInstance {
    /// Creates an empty `LibvlcInstance` with no registered discovery services.
    pub fn empty() -> Self {
        Self {
            services: BTreeMap::new(),
        }
    }

    /// Creates a `LibvlcInstance` populated with standard VLC service discovery descriptors.
    pub fn with_builtin_services() -> Self {
        let mut inst = Self::empty();
        let builtins = [
            LibvlcMediaDiscovererDescription::new(
                "disc",
                "Discs",
                LibvlcMediaDiscovererCategory::Devices,
            ),
            LibvlcMediaDiscovererDescription::new(
                "mtp",
                "MTP devices",
                LibvlcMediaDiscovererCategory::Devices,
            ),
            LibvlcMediaDiscovererDescription::new(
                "upnp",
                "Universal Plug'n'Play",
                LibvlcMediaDiscovererCategory::Lan,
            ),
            LibvlcMediaDiscovererDescription::new(
                "sap",
                "Network streams (SAP)",
                LibvlcMediaDiscovererCategory::Lan,
            ),
            LibvlcMediaDiscovererDescription::new(
                "podcast",
                "Podcasts",
                LibvlcMediaDiscovererCategory::Podcasts,
            ),
            LibvlcMediaDiscovererDescription::new(
                "mediadir",
                "My Videos",
                LibvlcMediaDiscovererCategory::LocalDirs,
            ),
        ];
        for desc in builtins {
            inst.register_service(desc);
        }
        inst
    }

    /// Registers (or replaces) a media discoverer service description.
    pub fn register_service(&mut self, description: LibvlcMediaDiscovererDescription) {
        let name = description.name.clone();
        self.services.insert(
            name,
            RegisteredDiscovererService {
                description,
                seed_media: Vec::new(),
            },
        );
    }

    /// Registers a service along with initial media entries emitted when started.
    pub fn register_service_with_media(
        &mut self,
        description: LibvlcMediaDiscovererDescription,
        seed_media: Vec<(Option<LibvlcMedia>, LibvlcMedia)>,
    ) {
        let name = description.name.clone();
        self.services.insert(
            name,
            RegisteredDiscovererService {
                description,
                seed_media,
            },
        );
    }

    /// Looks up a registered service description by exact name.
    pub fn get_service(&self, name: &str) -> Option<&LibvlcMediaDiscovererDescription> {
        self.services.get(name).map(|s| &s.description)
    }

    /// Lists all service descriptions matching `category`.
    pub fn list_services_by_category(
        &self,
        category: LibvlcMediaDiscovererCategory,
    ) -> Vec<LibvlcMediaDiscovererDescription> {
        self.services
            .values()
            .filter(|entry| entry.description.category == category)
            .map(|entry| entry.description.clone())
            .collect()
    }
}

/// Media discoverer instance (`libvlc_media_discoverer_t`).
///
/// Created via [`libvlc_media_discoverer_new`] and controlled via
/// [`libvlc_media_discoverer_start`], [`libvlc_media_discoverer_stop`],
/// and [`libvlc_media_discoverer_destroy`].
#[derive(Debug)]
pub struct LibvlcMediaDiscoverer {
    name: String,
    long_name: String,
    category: LibvlcMediaDiscovererCategory,
    callbacks: Option<LibvlcMediaDiscovererCbs>,
    seed_media: Vec<(Option<LibvlcMedia>, LibvlcMedia)>,
    discovered: Vec<LibvlcMedia>,
    running: bool,
}

impl LibvlcMediaDiscoverer {
    /// Returns the service short name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the service long human-readable name.
    pub fn long_name(&self) -> &str {
        &self.long_name
    }

    /// Returns the service category.
    pub fn category(&self) -> LibvlcMediaDiscovererCategory {
        self.category
    }

    /// Returns `true` if media discovery is currently running.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Returns the slice of currently discovered media items.
    pub fn discovered_media(&self) -> &[LibvlcMedia] {
        &self.discovered
    }

    /// Starts media discovery.
    ///
    /// Returns `Err` if discovery is already running.
    pub fn start(&mut self) -> VlcResult<()> {
        if self.running {
            return Err(VlcError::Generic(format!(
                "media discoverer '{}' is already running",
                self.name
            )));
        }
        self.running = true;

        let initial: Vec<(Option<LibvlcMedia>, LibvlcMedia)> = self.seed_media.clone();
        for (parent, media) in initial {
            self.emit_media_added(parent.as_ref(), media);
        }
        Ok(())
    }

    /// Stops media discovery if currently running.
    pub fn stop(&mut self) {
        if !self.running {
            return;
        }
        self.running = false;
    }

    /// Records a newly discovered media item and invokes `on_media_added` if running.
    ///
    /// Returns `true` if the item was accepted (discoverer is running), `false` otherwise.
    pub fn emit_media_added(&mut self, parent: Option<&LibvlcMedia>, media: LibvlcMedia) -> bool {
        if !self.running {
            return false;
        }
        if let Some(cbs) = &self.callbacks {
            if let Some(on_added) = &cbs.on_media_added {
                on_added(parent, &media);
            }
        }
        self.discovered.push(media);
        true
    }

    /// Removes a discovered media item by MRL and invokes `on_media_removed` if found and running.
    pub fn emit_media_removed(&mut self, mrl: &str) -> bool {
        if !self.running {
            return false;
        }
        let Some(pos) = self.discovered.iter().position(|m| m.mrl == mrl) else {
            return false;
        };
        let removed = self.discovered.remove(pos);
        if let Some(cbs) = &self.callbacks {
            if let Some(on_removed) = &cbs.on_media_removed {
                on_removed(&removed);
            }
        }
        true
    }

    /// Destroys the media discoverer, stopping discovery first if running.
    pub fn destroy(mut self) {
        self.stop();
        self.callbacks = None;
        self.discovered.clear();
    }
}

impl Drop for LibvlcMediaDiscoverer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Create a media discoverer object by service name (`libvlc_media_discoverer_new`).
///
/// You need to call [`libvlc_media_discoverer_start`] in order to start discovery.
///
/// Matches LibVLC 3.0.0+.
pub fn libvlc_media_discoverer_new(
    inst: &LibvlcInstance,
    name: &str,
    cbs: Option<LibvlcMediaDiscovererCbs>,
) -> VlcResult<LibvlcMediaDiscoverer> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg(
            "media discoverer service name must not be empty".to_string(),
        ));
    }

    if let Some(ref callbacks) = cbs {
        if callbacks.version > LIBVLC_MEDIA_DISCOVERER_CBS_VERSION {
            return Err(VlcError::Unsupported(format!(
                "unsupported libvlc_media_discoverer_cbs version {}",
                callbacks.version
            )));
        }
    }

    let service = inst.services.get(name).ok_or_else(|| {
        VlcError::NotFound(format!("media discoverer service '{name}' not found"))
    })?;

    Ok(LibvlcMediaDiscoverer {
        name: service.description.name.clone(),
        long_name: service.description.long_name.clone(),
        category: service.description.category,
        callbacks: cbs,
        seed_media: service.seed_media.clone(),
        discovered: Vec::new(),
        running: false,
    })
}

/// Start media discovery (`libvlc_media_discoverer_start`).
///
/// Matches LibVLC 3.0.0+.
pub fn libvlc_media_discoverer_start(mdis: &mut LibvlcMediaDiscoverer) -> VlcResult<()> {
    mdis.start()
}

/// Stop media discovery (`libvlc_media_discoverer_stop`).
///
/// Matches LibVLC 3.0.0+.
pub fn libvlc_media_discoverer_stop(mdis: &mut LibvlcMediaDiscoverer) {
    mdis.stop();
}

/// Destroy a media discoverer object (`libvlc_media_discoverer_destroy`).
///
/// If discovery is running, it is stopped first.
///
/// Matches LibVLC 4.0.0+.
pub fn libvlc_media_discoverer_destroy(mdis: LibvlcMediaDiscoverer) {
    mdis.destroy();
}

/// Query whether a media discoverer object is running (`libvlc_media_discoverer_is_running`).
pub fn libvlc_media_discoverer_is_running(mdis: &LibvlcMediaDiscoverer) -> bool {
    mdis.is_running()
}

/// Get media discoverer services by category (`libvlc_media_discoverer_list_get`).
///
/// Matches LibVLC 3.0.0+.
pub fn libvlc_media_discoverer_list_get(
    inst: &LibvlcInstance,
    cat: LibvlcMediaDiscovererCategory,
) -> Vec<LibvlcMediaDiscovererDescription> {
    inst.list_services_by_category(cat)
}

/// Release a list of media discoverer services (`libvlc_media_discoverer_list_release`).
///
/// Matches LibVLC 3.0.0+.
pub fn libvlc_media_discoverer_list_release(services: Vec<LibvlcMediaDiscovererDescription>) {
    drop(services);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn category_roundtrip_and_display() {
        assert_eq!(
            LibvlcMediaDiscovererCategory::from_raw(0),
            Some(LibvlcMediaDiscovererCategory::Devices)
        );
        assert_eq!(
            LibvlcMediaDiscovererCategory::from_raw(1),
            Some(LibvlcMediaDiscovererCategory::Lan)
        );
        assert_eq!(
            LibvlcMediaDiscovererCategory::from_raw(2),
            Some(LibvlcMediaDiscovererCategory::Podcasts)
        );
        assert_eq!(
            LibvlcMediaDiscovererCategory::from_raw(3),
            Some(LibvlcMediaDiscovererCategory::LocalDirs)
        );
        assert_eq!(LibvlcMediaDiscovererCategory::from_raw(4), None);
        assert_eq!(LibvlcMediaDiscovererCategory::from_raw(-1), None);
        assert_eq!(LibvlcMediaDiscovererCategory::Lan.to_string(), "lan");
        assert_eq!(
            LibvlcMediaDiscovererCategory::LocalDirs.to_string(),
            "localdirs"
        );
    }

    #[test]
    fn list_get_filters_by_category_and_releases() {
        let inst = LibvlcInstance::default();
        let lan = libvlc_media_discoverer_list_get(&inst, LibvlcMediaDiscovererCategory::Lan);
        assert_eq!(lan.len(), 2);
        assert!(lan.iter().any(|d| d.name == "upnp"));
        assert!(lan.iter().any(|d| d.name == "sap"));
        libvlc_media_discoverer_list_release(lan);

        let empty_inst = LibvlcInstance::empty();
        let none =
            libvlc_media_discoverer_list_get(&empty_inst, LibvlcMediaDiscovererCategory::Devices);
        assert!(none.is_empty());
    }

    #[test]
    fn discoverer_lifecycle_state_transitions() {
        let inst = LibvlcInstance::default();
        let mut mdis = libvlc_media_discoverer_new(&inst, "upnp", None).unwrap();

        assert!(!libvlc_media_discoverer_is_running(&mdis));
        assert_eq!(mdis.category(), LibvlcMediaDiscovererCategory::Lan);

        libvlc_media_discoverer_start(&mut mdis).unwrap();
        assert!(libvlc_media_discoverer_is_running(&mdis));

        // Starting while already running must fail.
        assert!(libvlc_media_discoverer_start(&mut mdis).is_err());

        libvlc_media_discoverer_stop(&mut mdis);
        assert!(!libvlc_media_discoverer_is_running(&mdis));

        // Idempotent stop followed by restart + destroy while running.
        libvlc_media_discoverer_stop(&mut mdis);
        libvlc_media_discoverer_start(&mut mdis).unwrap();
        assert!(libvlc_media_discoverer_is_running(&mdis));
        libvlc_media_discoverer_destroy(mdis);
    }

    #[test]
    fn discoverer_callbacks_fire_for_added_and_removed_media() {
        let mut inst = LibvlcInstance::empty();
        let folder = LibvlcMedia::with_title("upnp://server/root", "Media Server");
        let track = LibvlcMedia::with_title("upnp://server/root/1.flac", "Track 1");
        inst.register_service_with_media(
            LibvlcMediaDiscovererDescription::new(
                "upnp",
                "Universal Plug'n'Play",
                LibvlcMediaDiscovererCategory::Lan,
            ),
            vec![(None, folder.clone()), (Some(folder.clone()), track.clone())],
        );

        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let added_log = Arc::clone(&events);
        let removed_log = Arc::clone(&events);

        let cbs = LibvlcMediaDiscovererCbs {
            version: LIBVLC_MEDIA_DISCOVERER_CBS_VERSION,
            on_media_added: Some(Arc::new(move |parent, media| {
                let p = parent.map(|m| m.mrl.as_str()).unwrap_or("<none>");
                added_log
                    .lock()
                    .unwrap()
                    .push(format!("add:{p}->{}", media.mrl));
            })),
            on_media_removed: Some(Arc::new(move |media| {
                removed_log
                    .lock()
                    .unwrap()
                    .push(format!("rem:{}", media.mrl));
            })),
        };

        let mut mdis = libvlc_media_discoverer_new(&inst, "upnp", Some(cbs)).unwrap();
        // Events before start must not be accepted.
        assert!(!mdis.emit_media_added(None, LibvlcMedia::new("upnp://ignored")));

        libvlc_media_discoverer_start(&mut mdis).unwrap();
        assert_eq!(mdis.discovered_media().len(), 2);
        assert!(mdis.emit_media_removed("upnp://server/root/1.flac"));
        assert!(!mdis.emit_media_removed("upnp://server/root/missing.flac"));
        assert_eq!(mdis.discovered_media().len(), 1);

        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                "add:<none>->upnp://server/root",
                "add:upnp://server/root->upnp://server/root/1.flac",
                "rem:upnp://server/root/1.flac",
            ]
        );
    }

    #[test]
    fn new_rejects_empty_unknown_and_unsupported_callback_version() {
        let inst = LibvlcInstance::default();

        assert!(matches!(
            libvlc_media_discoverer_new(&inst, "", None),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            libvlc_media_discoverer_new(&inst, "nonexistent", None),
            Err(VlcError::NotFound(_))
        ));

        let bad_cbs = LibvlcMediaDiscovererCbs {
            version: 99,
            ..Default::default()
        };
        assert!(matches!(
            libvlc_media_discoverer_new(&inst, "upnp", Some(bad_cbs)),
            Err(VlcError::Unsupported(_))
        ));
    }
}
