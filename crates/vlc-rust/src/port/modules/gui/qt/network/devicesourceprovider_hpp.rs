//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/devicesourceprovider.hpp`
//! (with lifecycle semantics matching `devicesourceprovider.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/devicesourceprovider.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::prelude::*;

/// Discovery category for network/device sources (`NetworkDeviceModel::SDCatType`,
/// mirroring `services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SdCatType {
    #[default]
    Undefined = 0,
    Devices = 1,
    Lan = 2,
    Internet = 3,
    MyComputer = 4,
}

/// Shared reference-counted media input item (`SharedInputItem` / `input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new [`InputItem`] with the given display name and URI.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Extracts the lowercased RFC 3986 URI scheme, or an empty string if absent.
    pub fn protocol(&self) -> String {
        extract_uri_scheme(&self.uri)
    }
}

impl Hash for InputItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.uri.hash(state);
    }
}

/// Shared handle mirroring `SharedInputItem`.
pub type SharedInputItem = Arc<InputItem>;

/// Extracts the lowercased scheme from an encoded URI (matching `QUrl::fromEncoded(uri).scheme()`).
pub fn extract_uri_scheme(uri: &str) -> String {
    let Some(colon_idx) = uri.find(':') else {
        return String::new();
    };
    let candidate = &uri[..colon_idx];
    let mut chars = candidate.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if !first.is_ascii_alphabetic() {
        return String::new();
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return String::new();
    }
    candidate.to_ascii_lowercase()
}

/// Computes a hash of a [`SharedInputItem`] using its name (seeded) XOR its URI protocol scheme,
/// mirroring `qHash(const SharedInputItem& item, size_t seed)`.
pub fn hash_shared_input_item(item: &SharedInputItem, seed: usize) -> usize {
    let protocol = item.protocol();
    let name_hash = hash_str_with_seed(&item.name, seed as u64);
    let proto_hash = hash_str_with_seed(&protocol, 0);
    (name_hash ^ proto_hash) as usize
}

fn hash_str_with_seed(value: &str, seed: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    value.hash(&mut hasher);
    hasher.finish()
}

/// Callback interface mirroring `MediaTreeListener::MediaTreeListenerCb`.
pub trait MediaTreeListenerCb: Send + Sync {
    fn on_item_preparse_ended(&self, _tree: &MediaTreePtr, _status: i32) {}
    fn on_item_cleared(&self, tree: &MediaTreePtr, root_children: &[SharedInputItem]);
    fn on_item_added(&self, tree: &MediaTreePtr, children: &[SharedInputItem]);
    fn on_item_removed(&self, tree: &MediaTreePtr, children: &[SharedInputItem]);
}

struct ListenerEntry {
    id: u64,
    cb: Weak<dyn MediaTreeListenerCb>,
}

/// Observable media tree (`vlc_media_tree_t` / `MediaTreePtr`).
#[derive(Default)]
pub struct MediaTree {
    next_listener_id: Mutex<u64>,
    listeners: Mutex<Vec<ListenerEntry>>,
    root_items: Mutex<Vec<SharedInputItem>>,
}

/// Shared handle to a [`MediaTree`].
pub type MediaTreePtr = Arc<MediaTree>;

impl std::fmt::Debug for MediaTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.root_items.lock().map(|items| items.len()).unwrap_or(0);
        f.debug_struct("MediaTree")
            .field("root_item_count", &count)
            .finish()
    }
}

impl MediaTree {
    /// Creates an empty [`MediaTreePtr`].
    pub fn new() -> MediaTreePtr {
        Arc::new(Self::default())
    }

    /// Registers a weak listener callback and returns its unique registration ID.
    pub fn add_listener(&self, cb: Weak<dyn MediaTreeListenerCb>) -> u64 {
        let id = {
            let mut next = self.next_listener_id.lock().expect("media tree id mutex poisoned");
            *next += 1;
            *next
        };
        let mut listeners = self.listeners.lock().expect("media tree listener mutex poisoned");
        listeners.push(ListenerEntry { id, cb });
        id
    }

    /// Unregisters a previously added listener by ID.
    pub fn remove_listener(&self, id: u64) {
        let mut listeners = self.listeners.lock().expect("media tree listener mutex poisoned");
        listeners.retain(|entry| entry.id != id && entry.cb.strong_count() > 0);
    }

    /// Returns a snapshot of the current root items.
    pub fn root_items(&self) -> Vec<SharedInputItem> {
        self.root_items
            .lock()
            .expect("media tree root_items mutex poisoned")
            .clone()
    }

    /// Replaces the root items and notifies listeners with `on_item_cleared`.
    pub fn reset_root_items(self: &Arc<Self>, items: Vec<SharedInputItem>) {
        {
            let mut root = self.root_items.lock().expect("media tree root_items mutex poisoned");
            *root = items.clone();
        }
        for cb in self.live_listeners() {
            cb.on_item_cleared(self, &items);
        }
    }

    /// Appends items to the tree root and notifies listeners with `on_item_added`.
    pub fn notify_items_added(self: &Arc<Self>, items: Vec<SharedInputItem>) {
        if items.is_empty() {
            return;
        }
        {
            let mut root = self.root_items.lock().expect("media tree root_items mutex poisoned");
            for item in &items {
                if !root.contains(item) {
                    root.push(Arc::clone(item));
                }
            }
        }
        for cb in self.live_listeners() {
            cb.on_item_added(self, &items);
        }
    }

    /// Removes items from the tree root and notifies listeners with `on_item_removed`.
    pub fn notify_items_removed(self: &Arc<Self>, items: Vec<SharedInputItem>) {
        if items.is_empty() {
            return;
        }
        {
            let mut root = self.root_items.lock().expect("media tree root_items mutex poisoned");
            root.retain(|existing| !items.contains(existing));
        }
        for cb in self.live_listeners() {
            cb.on_item_removed(self, &items);
        }
    }

    fn live_listeners(&self) -> Vec<Arc<dyn MediaTreeListenerCb>> {
        let mut listeners = self.listeners.lock().expect("media tree listener mutex poisoned");
        let mut live = Vec::with_capacity(listeners.len());
        listeners.retain(|entry| match entry.cb.upgrade() {
            Some(cb) => {
                live.push(cb);
                true
            }
            None => false,
        });
        live
    }
}

/// Wrapper for `vlc_media_source_t` (`MediaSourcePtr`).
#[derive(Debug)]
pub struct MediaSource {
    pub name: String,
    pub description: String,
    pub tree: MediaTreePtr,
}

impl MediaSource {
    /// Creates a new [`MediaSource`] with an empty [`MediaTree`].
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> MediaSourcePtr {
        Arc::new(Self {
            name: name.into(),
            description: description.into(),
            tree: MediaTree::new(),
        })
    }

    /// Creates a new [`MediaSource`] backed by the given [`MediaTreePtr`].
    pub fn with_tree(
        name: impl Into<String>,
        description: impl Into<String>,
        tree: MediaTreePtr,
    ) -> MediaSourcePtr {
        Arc::new(Self {
            name: name.into(),
            description: description.into(),
            tree,
        })
    }
}

/// Shared handle mirroring `MediaSourcePtr`.
pub type MediaSourcePtr = Arc<MediaSource>;

/// Metadata describing an available media source (`vlc_media_source_meta_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: SdCatType,
}

/// Abstraction over `vlc_media_source_provider_t` for listing and acquiring media sources.
pub trait VlcMediaSourceProvider: Send + Sync {
    /// Lists available media sources for the requested discovery category.
    fn list_sources(&self, category: SdCatType) -> Vec<MediaSourceMeta>;

    /// Looks up or instantiates a media source by its short `name`.
    fn get_media_source(&self, name: &str) -> Option<MediaSourcePtr>;
}

/// Thread-safe registry implementing [`VlcMediaSourceProvider`].
#[derive(Debug, Default)]
pub struct MediaSourceRegistry {
    sources: Mutex<HashMap<String, (MediaSourceMeta, MediaSourcePtr)>>,
}

impl MediaSourceRegistry {
    /// Creates an empty [`MediaSourceRegistry`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a media source and its category metadata.
    pub fn register(&self, meta: MediaSourceMeta, source: MediaSourcePtr) {
        let mut guard = self.sources.lock().expect("registry mutex poisoned");
        guard.insert(meta.name.clone(), (meta, source));
    }
}

impl VlcMediaSourceProvider for MediaSourceRegistry {
    fn list_sources(&self, category: SdCatType) -> Vec<MediaSourceMeta> {
        let guard = self.sources.lock().expect("registry mutex poisoned");
        let mut metas: Vec<MediaSourceMeta> = guard
            .values()
            .filter(|(meta, _)| category == SdCatType::Undefined || meta.category == category)
            .map(|(meta, _)| meta.clone())
            .collect();
        metas.sort_by(|a, b| a.name.cmp(&b.name));
        metas
    }

    fn get_media_source(&self, name: &str) -> Option<MediaSourcePtr> {
        let guard = self.sources.lock().expect("registry mutex poisoned");
        guard.get(name).map(|(_, src)| Arc::clone(src))
    }
}

/// Events emitted by [`MediaSourceModel`] (mirroring Qt signals `mediaAdded` and `mediaRemoved`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MediaSourceEvent {
    MediaAdded(SharedInputItem),
    MediaRemoved(SharedInputItem),
}

struct MediaSourceModelState {
    listener_id: Option<u64>,
    listener_cb: Option<Arc<MediaSourceListenerCb>>,
    medias: Vec<SharedInputItem>,
    events: Vec<MediaSourceEvent>,
}

struct MediaSourceListenerCb {
    model: Weak<MediaSourceModel>,
    media_source: MediaSourcePtr,
}

impl MediaTreeListenerCb for MediaSourceListenerCb {
    fn on_item_cleared(&self, _tree: &MediaTreePtr, root_children: &[SharedInputItem]) {
        if let Some(model) = self.model.upgrade() {
            model.add_items(root_children, &self.media_source, true);
        }
    }

    fn on_item_added(&self, _tree: &MediaTreePtr, children: &[SharedInputItem]) {
        if let Some(model) = self.model.upgrade() {
            model.add_items(children, &self.media_source, false);
        }
    }

    fn on_item_removed(&self, _tree: &MediaTreePtr, children: &[SharedInputItem]) {
        if let Some(model) = self.model.upgrade() {
            model.remove_items(children, &self.media_source);
        }
    }
}

/// Model tracking items discovered by a single `vlc_media_source_t`.
///
/// Mirrors `MediaSourceModel` in `modules/gui/qt/network/devicesourceprovider.hpp`.
pub struct MediaSourceModel {
    media_source: MediaSourcePtr,
    state: Mutex<MediaSourceModelState>,
}

/// Shared handle mirroring `SharedMediaSourceModel` (`QSharedPointer<MediaSourceModel>`).
pub type SharedMediaSourceModel = Arc<MediaSourceModel>;

impl std::fmt::Debug for MediaSourceModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.state.lock().map(|s| s.medias.len()).unwrap_or(0);
        f.debug_struct("MediaSourceModel")
            .field("description", &self.media_source.description)
            .field("media_count", &count)
            .finish()
    }
}

impl MediaSourceModel {
    /// Creates a new [`SharedMediaSourceModel`] bound to `media_source`.
    pub fn new(media_source: MediaSourcePtr) -> SharedMediaSourceModel {
        Arc::new(Self {
            media_source,
            state: Mutex::new(MediaSourceModelState {
                listener_id: None,
                listener_cb: None,
                medias: Vec::new(),
                events: Vec::new(),
            }),
        })
    }

    /// Attaches the tree listener if not already initialized.
    pub fn init(self: &Arc<Self>) {
        let mut state = self.state.lock().expect("media source model mutex poisoned");
        if state.listener_id.is_some() {
            return;
        }
        let cb = Arc::new(MediaSourceListenerCb {
            model: Arc::downgrade(self),
            media_source: Arc::clone(&self.media_source),
        });
        let weak_cb: Weak<dyn MediaTreeListenerCb> =
            Arc::downgrade(&cb) as Weak<dyn MediaTreeListenerCb>;
        let id = self.media_source.tree.add_listener(weak_cb);
        state.listener_cb = Some(cb);
        state.listener_id = Some(id);
    }

    /// Returns a snapshot of the currently tracked media items.
    pub fn get_medias(&self) -> Vec<SharedInputItem> {
        self.state
            .lock()
            .expect("media source model mutex poisoned")
            .medias
            .clone()
    }

    /// Returns the human-readable description of the underlying media source.
    pub fn get_description(&self) -> &str {
        &self.media_source.description
    }

    /// Returns the underlying [`MediaTreePtr`].
    pub fn get_tree(&self) -> MediaTreePtr {
        Arc::clone(&self.media_source.tree)
    }

    /// Drains pending [`MediaSourceEvent`] notifications emitted since the last call.
    pub fn take_events(&self) -> Vec<MediaSourceEvent> {
        let mut state = self.state.lock().expect("media source model mutex poisoned");
        std::mem::take(&mut state.events)
    }

    /// Adds items from `input_list`, optionally clearing existing items first.
    pub fn add_items(
        &self,
        input_list: &[SharedInputItem],
        media_source: &MediaSourcePtr,
        clear: bool,
    ) {
        if !Arc::ptr_eq(media_source, &self.media_source) {
            return;
        }

        let mut state = self.state.lock().expect("media source model mutex poisoned");
        if clear {
            let removed: Vec<SharedInputItem> = state.medias.drain(..).collect();
            for media in removed {
                state.events.push(MediaSourceEvent::MediaRemoved(media));
            }
        }

        for input_item in input_list {
            if state.medias.contains(input_item) {
                continue;
            }
            state
                .events
                .push(MediaSourceEvent::MediaAdded(Arc::clone(input_item)));
            state.medias.push(Arc::clone(input_item));
        }
    }

    /// Removes matching items from the tracked media list.
    pub fn remove_items(
        &self,
        input_list: &[SharedInputItem],
        media_source: &MediaSourcePtr,
    ) {
        if !Arc::ptr_eq(media_source, &self.media_source) {
            return;
        }

        let mut state = self.state.lock().expect("media source model mutex poisoned");
        for input_item in input_list {
            if let Some(pos) = state.medias.iter().position(|m| m == input_item) {
                let removed = state.medias.remove(pos);
                state.events.push(MediaSourceEvent::MediaRemoved(removed));
            }
        }
    }
}

impl Drop for MediaSourceModel {
    fn drop(&mut self) {
        if let Ok(state) = self.state.get_mut() {
            if let Some(id) = state.listener_id.take() {
                self.media_source.tree.remove_listener(id);
            }
            state.listener_cb = None;
            for media in state.medias.drain(..) {
                state.events.push(MediaSourceEvent::MediaRemoved(media));
            }
        }
    }
}

/// Thread-safe cache of weak [`MediaSourceModel`] references keyed by source name.
///
/// Mirrors `MediaSourceCache` in `modules/gui/qt/network/devicesourceprovider.hpp`.
#[derive(Debug, Default)]
pub struct MediaSourceCache {
    cache: Mutex<BTreeMap<String, Weak<MediaSourceModel>>>,
}

impl MediaSourceCache {
    /// Creates an isolated [`MediaSourceCache`] instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the global singleton [`MediaSourceCache`] instance.
    pub fn instance() -> &'static Self {
        static INSTANCE: OnceLock<MediaSourceCache> = OnceLock::new();
        INSTANCE.get_or_init(Self::new)
    }

    /// Returns a cached [`SharedMediaSourceModel`] if still alive, or acquires and caches a new one.
    pub fn get_media_source_model(
        &self,
        provider: &dyn VlcMediaSourceProvider,
        name: &str,
    ) -> Option<SharedMediaSourceModel> {
        let mut cache = self.cache.lock().expect("media source cache mutex poisoned");
        if let Some(existing) = cache.get(name).and_then(Weak::upgrade) {
            return Some(existing);
        }

        let media_source = provider.get_media_source(name)?;
        let item = MediaSourceModel::new(media_source);
        cache.insert(name.to_owned(), Arc::downgrade(&item));
        Some(item)
    }

    /// Removes expired weak entries and returns the number of remaining live entries.
    pub fn prune_expired(&self) -> usize {
        let mut cache = self.cache.lock().expect("media source cache mutex poisoned");
        cache.retain(|_, weak| weak.strong_count() > 0);
        cache.len()
    }
}

/// Signals emitted by [`DeviceSourceProvider`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DeviceSourceEvent {
    Failed,
    NameUpdated(String),
    ItemsUpdated,
}

/// Coordinates discovery and lifecycle of [`MediaSourceModel`] instances for a service-discovery
/// category and source-name filter (`"*"` selects all matching sources).
///
/// Mirrors `DeviceSourceProvider` in `modules/gui/qt/network/devicesourceprovider.hpp`.
#[derive(Debug)]
pub struct DeviceSourceProvider {
    task_id: u64,
    sd_source: SdCatType,
    source_name: String,
    name: String,
    media_sources: Vec<SharedMediaSourceModel>,
    events: Vec<DeviceSourceEvent>,
}

impl DeviceSourceProvider {
    /// Creates a new [`DeviceSourceProvider`] for `sd_source` and `source_name` (`"*"` for all).
    pub fn new(sd_source: SdCatType, source_name: impl Into<String>) -> Self {
        Self {
            task_id: 0,
            sd_source,
            source_name: source_name.into(),
            name: String::new(),
            media_sources: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Discovers matching media sources via `provider` and `cache`, initializes their listeners,
    /// updates the combined display name, and records status signals.
    pub fn init(
        &mut self,
        provider: &dyn VlcMediaSourceProvider,
        cache: &MediaSourceCache,
    ) -> VlcResult<()> {
        self.task_id = self.task_id.saturating_add(1);
        self.media_sources.clear();

        let metas = provider.list_sources(self.sd_source);
        let mut combined_name = String::new();
        let mut discovered = Vec::new();

        for meta in metas {
            if self.source_name != "*" && self.source_name != meta.name {
                continue;
            }
            let Some(media_source) = cache.get_media_source_model(provider, &meta.name) else {
                continue;
            };
            if !combined_name.is_empty() {
                combined_name.push_str(", ");
            }
            combined_name.push_str(&meta.longname);
            discovered.push(media_source);
        }

        self.name = combined_name.clone();
        self.events
            .push(DeviceSourceEvent::NameUpdated(combined_name));

        for media_source in discovered {
            media_source.init();
            self.media_sources.push(media_source);
        }

        if !self.media_sources.is_empty() {
            self.events.push(DeviceSourceEvent::ItemsUpdated);
            Ok(())
        } else {
            self.events.push(DeviceSourceEvent::Failed);
            Err(VlcError::NotFound(format!(
                "no media sources matched category {:?} and filter {:?}",
                self.sd_source, self.source_name
            )))
        }
    }

    /// Returns the discovered and initialized media source models.
    pub fn get_media_sources(&self) -> &[SharedMediaSourceModel] {
        &self.media_sources
    }

    /// Returns the discovery category configured for this provider.
    pub fn sd_source(&self) -> SdCatType {
        self.sd_source
    }

    /// Returns the source name filter (`"*"` means all sources).
    pub fn source_name(&self) -> &str {
        &self.source_name
    }

    /// Returns the comma-joined long name of discovered sources.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the current initialization task identifier.
    pub fn task_id(&self) -> u64 {
        self.task_id
    }

    /// Drains pending [`DeviceSourceEvent`] notifications.
    pub fn take_events(&mut self) -> Vec<DeviceSourceEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_item_protocol_and_hash() {
        let smb = Arc::new(InputItem::new("NAS", "SMB://server.local/share"));
        let local = Arc::new(InputItem::new("NAS", "/mnt/media"));
        assert_eq!(smb.protocol(), "smb");
        assert_eq!(local.protocol(), "");
        assert_ne!(
            hash_shared_input_item(&smb, 42),
            hash_shared_input_item(&local, 42)
        );
    }

    #[test]
    fn media_source_model_deduplicates_clears_and_removes() {
        let src = MediaSource::new("upnp", "Universal Plug'n'Play");
        let model = MediaSourceModel::new(Arc::clone(&src));
        model.init();
        model.init(); // idempotent

        let a = Arc::new(InputItem::new("A", "upnp://a"));
        let b = Arc::new(InputItem::new("B", "upnp://b"));

        src.tree
            .notify_items_added(vec![Arc::clone(&a), Arc::clone(&a), Arc::clone(&b)]);
        assert_eq!(model.get_medias().len(), 2);

        src.tree.notify_items_removed(vec![Arc::clone(&a)]);
        assert_eq!(model.get_medias(), vec![Arc::clone(&b)]);

        src.tree.reset_root_items(vec![Arc::clone(&a)]);
        assert_eq!(model.get_medias(), vec![Arc::clone(&a)]);

        let events = model.take_events();
        assert_eq!(
            events,
            vec![
                MediaSourceEvent::MediaAdded(Arc::clone(&a)),
                MediaSourceEvent::MediaAdded(Arc::clone(&b)),
                MediaSourceEvent::MediaRemoved(Arc::clone(&a)),
                MediaSourceEvent::MediaRemoved(Arc::clone(&b)),
                MediaSourceEvent::MediaAdded(Arc::clone(&a)),
            ]
        );
    }

    #[test]
    fn media_source_cache_reuses_live_and_evicts_dropped_models() {
        let registry = MediaSourceRegistry::new();
        let src = MediaSource::new("mdns", "mDNS Network Discovery");
        registry.register(
            MediaSourceMeta {
                name: "mdns".to_owned(),
                longname: "mDNS Network Discovery".to_owned(),
                category: SdCatType::Lan,
            },
            src,
        );

        let cache = MediaSourceCache::new();
        let first = cache
            .get_media_source_model(&registry, "mdns")
            .expect("source must exist");
        let second = cache
            .get_media_source_model(&registry, "mdns")
            .expect("cached source must exist");
        assert!(Arc::ptr_eq(&first, &second));
        assert!(cache.get_media_source_model(&registry, "missing").is_none());

        drop(first);
        drop(second);
        assert_eq!(cache.prune_expired(), 0);
    }

    #[test]
    fn device_source_provider_filters_and_reports_failure() {
        let registry = MediaSourceRegistry::new();
        registry.register(
            MediaSourceMeta {
                name: "smb".to_owned(),
                longname: "SMB Shares".to_owned(),
                category: SdCatType::Lan,
            },
            MediaSource::new("smb", "SMB Shares"),
        );
        registry.register(
            MediaSourceMeta {
                name: "sap".to_owned(),
                longname: "SAP Streams".to_owned(),
                category: SdCatType::Lan,
            },
            MediaSource::new("sap", "SAP Streams"),
        );

        let cache = MediaSourceCache::new();
        let mut all_lan = DeviceSourceProvider::new(SdCatType::Lan, "*");
        all_lan.init(&registry, &cache).expect("should discover LAN sources");
        assert_eq!(all_lan.name(), "SAP Streams, SMB Shares");
        assert_eq!(all_lan.get_media_sources().len(), 2);
        assert_eq!(
            all_lan.take_events(),
            vec![
                DeviceSourceEvent::NameUpdated("SAP Streams, SMB Shares".to_owned()),
                DeviceSourceEvent::ItemsUpdated,
            ]
        );

        let mut missing = DeviceSourceProvider::new(SdCatType::Devices, "nonexistent");
        assert!(matches!(
            missing.init(&registry, &cache),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(
            missing.take_events(),
            vec![
                DeviceSourceEvent::NameUpdated(String::new()),
                DeviceSourceEvent::Failed,
            ]
        );
    }
}
