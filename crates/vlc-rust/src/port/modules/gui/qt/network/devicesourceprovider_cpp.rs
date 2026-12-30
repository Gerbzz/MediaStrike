//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/devicesourceprovider.cpp`
//! (and its paired class declarations in `modules/gui/qt/network/devicesourceprovider.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//! - Upstream path: `modules/gui/qt/network/devicesourceprovider.cpp`
//!
//! Implements:
//! - `MediaSourceModel`: listens to a `MediaTree` root node for item cleared/added/removed
//!   events, deduplicates `SharedInputItem` entries, and emits `media_added` / `media_removed`
//!   notifications.
//! - `MediaSourceCache`: thread-safe weak-pointer cache keyed by media source name so shared
//!   sources are reused across models and released when no strong references remain.
//! - `DeviceSourceProvider`: enumerates VLC media source providers filtered by
//!   `SdCatType` and optional `source_name` (`"*"` for all), aggregates display names,
//!   initializes resolved `MediaSourceModel` instances, and emits `name_updated`,
//!   `items_updated`, or `failed`.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::prelude::*;

/// Services discovery category (`NetworkDeviceModel::SDCatType` / `services_discovery_category_e`).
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

/// Core representation of VLC `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Extracts the URI scheme (matching `QUrl::fromEncoded(item->psz_uri).scheme()`).
    pub fn uri_scheme(&self) -> &str {
        match self.uri.find("://") {
            Some(idx) => &self.uri[..idx],
            None => match self.uri.find(':') {
                Some(idx) if idx > 0 => &self.uri[..idx],
                _ => "",
            },
        }
    }
}

/// Shared reference-counted handle to an `InputItem` (`SharedInputItem`).
///
/// Equality compares pointer identity (`Arc::ptr_eq`), matching VLC's
/// `vlc_shared_data_ptr<input_item_t>`.
#[derive(Debug, Clone)]
pub struct SharedInputItem(pub Arc<InputItem>);

impl SharedInputItem {
    pub fn new(item: InputItem) -> Self {
        Self(Arc::new(item))
    }

    pub fn from_arc(arc: Arc<InputItem>) -> Self {
        Self(arc)
    }

    pub fn as_inner(&self) -> &InputItem {
        &self.0
    }
}

impl PartialEq for SharedInputItem {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SharedInputItem {}

/// Hashes a `SharedInputItem` by name and URI scheme, matching `qHash(const SharedInputItem&, size_t)`
/// in `devicesourceprovider.hpp`.
pub fn hash_shared_input_item(item: &SharedInputItem, seed: u64) -> u64 {
    let mut name_hasher = std::collections::hash_map::DefaultHasher::new();
    seed.hash(&mut name_hasher);
    item.0.name.hash(&mut name_hasher);

    let mut scheme_hasher = std::collections::hash_map::DefaultHasher::new();
    item.0.uri_scheme().hash(&mut scheme_hasher);

    name_hasher.finish() ^ scheme_hasher.finish()
}

/// Node in a VLC media tree (`input_item_node_t`).
#[derive(Debug)]
pub struct InputItemNode {
    pub item: Option<SharedInputItem>,
    pub children: Mutex<Vec<Arc<InputItemNode>>>,
}

impl InputItemNode {
    pub fn new(item: Option<SharedInputItem>) -> Arc<Self> {
        Arc::new(Self {
            item,
            children: Mutex::new(Vec::new()),
        })
    }

    pub fn add_child(&self, child: Arc<InputItemNode>) {
        if let Ok(mut children) = self.children.lock() {
            children.push(child);
        }
    }

    pub fn children_snapshot(&self) -> Vec<Arc<InputItemNode>> {
        self.children
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default()
    }
}

/// Callback interface matching `MediaTreeListener::MediaTreeListenerCb`.
pub trait MediaTreeListenerCb: Send + Sync {
    fn on_item_preparse_ended(
        &self,
        _tree: &MediaTreePtr,
        _node: &Arc<InputItemNode>,
        _status: i32,
    ) {
    }

    fn on_item_cleared(&self, tree: &MediaTreePtr, node: &Arc<InputItemNode>);

    fn on_item_added(
        &self,
        tree: &MediaTreePtr,
        parent: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    );

    fn on_item_removed(
        &self,
        tree: &MediaTreePtr,
        node: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    );
}

/// VLC media tree (`vlc_media_tree_t`) holding a root node and registered listeners.
pub struct MediaTree {
    pub root: Arc<InputItemNode>,
    next_listener_id: AtomicU64,
    listeners: Mutex<HashMap<u64, Arc<dyn MediaTreeListenerCb>>>,
}

pub type MediaTreePtr = Arc<MediaTree>;

impl Default for MediaTree {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaTree {
    pub fn new() -> Self {
        Self {
            root: InputItemNode::new(None),
            next_listener_id: AtomicU64::new(1),
            listeners: Mutex::new(HashMap::new()),
        }
    }

    pub fn add_listener(&self, cb: Arc<dyn MediaTreeListenerCb>) -> u64 {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.listeners.lock() {
            map.insert(id, cb);
        }
        id
    }

    pub fn remove_listener(&self, id: u64) {
        if let Ok(mut map) = self.listeners.lock() {
            map.remove(&id);
        }
    }

    fn snapshot_listeners(&self) -> Vec<Arc<dyn MediaTreeListenerCb>> {
        self.listeners
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn notify_item_cleared(self: &Arc<Self>, node: &Arc<InputItemNode>) {
        for cb in self.snapshot_listeners() {
            cb.on_item_cleared(self, node);
        }
    }

    pub fn notify_item_added(
        self: &Arc<Self>,
        parent: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    ) {
        for cb in self.snapshot_listeners() {
            cb.on_item_added(self, parent, children);
        }
    }

    pub fn notify_item_removed(
        self: &Arc<Self>,
        node: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    ) {
        for cb in self.snapshot_listeners() {
            cb.on_item_removed(self, node, children);
        }
    }

    pub fn notify_item_preparse_ended(
        self: &Arc<Self>,
        node: &Arc<InputItemNode>,
        status: i32,
    ) {
        for cb in self.snapshot_listeners() {
            cb.on_item_preparse_ended(self, node, status);
        }
    }
}

/// RAII handle binding a `MediaTreeListenerCb` to a `MediaTree` (`MediaTreeListener`).
pub struct MediaTreeListener {
    tree: MediaTreePtr,
    listener_id: u64,
    _cb: Arc<dyn MediaTreeListenerCb>,
}

impl MediaTreeListener {
    pub fn new(tree: MediaTreePtr, cb: Arc<dyn MediaTreeListenerCb>) -> Self {
        let listener_id = tree.add_listener(Arc::clone(&cb));
        Self {
            tree,
            listener_id,
            _cb: cb,
        }
    }
}

impl Drop for MediaTreeListener {
    fn drop(&mut self) {
        self.tree.remove_listener(self.listener_id);
    }
}

/// VLC media source (`vlc_media_source_t`).
pub struct MediaSource {
    pub description: String,
    pub tree: MediaTreePtr,
}

pub type MediaSourcePtr = Arc<MediaSource>;

impl MediaSource {
    pub fn new(description: impl Into<String>, tree: MediaTreePtr) -> MediaSourcePtr {
        Arc::new(Self {
            description: description.into(),
            tree,
        })
    }
}

/// Metadata descriptor for an available media source (`vlc_media_source_meta_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: SdCatType,
}

/// Backend abstraction mirroring `vlc_media_source_provider_t` C API calls.
pub trait MediaSourceProviderBackend: Send + Sync {
    fn list_sources(&self, category: SdCatType) -> Vec<MediaSourceMeta>;
    fn get_media_source(&self, name: &str) -> Option<MediaSourcePtr>;
}

/// Events emitted by `MediaSourceModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSourceModelEvent {
    MediaAdded(SharedInputItem),
    MediaRemoved(SharedInputItem),
    Warning(String),
}

type MediaItemHandler = Box<dyn FnMut(&SharedInputItem) + Send + Sync>;

struct MediaSourceModelInner {
    medias: Vec<SharedInputItem>,
    listener: Option<MediaTreeListener>,
    on_media_added: Vec<MediaItemHandler>,
    on_media_removed: Vec<MediaItemHandler>,
    warnings: Vec<String>,
}

/// Model wrapping a single `MediaSource` and tracking its root-level `SharedInputItem`s.
///
/// Mirrors `MediaSourceModel` in `devicesourceprovider.cpp`.
pub struct MediaSourceModel {
    media_source: MediaSourcePtr,
    inner: Mutex<MediaSourceModelInner>,
}

pub type SharedMediaSourceModel = Arc<MediaSourceModel>;

struct ModelListenerCb {
    model: Weak<MediaSourceModel>,
    media_source: MediaSourcePtr,
}

impl ModelListenerCb {
    fn collect_items(children: &[Arc<InputItemNode>]) -> Vec<SharedInputItem> {
        let mut item_list = Vec::with_capacity(children.len());
        for child in children {
            if let Some(ref item) = child.item {
                item_list.push(item.clone());
            }
        }
        item_list
    }

    fn refresh(&self, children: &[Arc<InputItemNode>], clear: bool) {
        let item_list = Self::collect_items(children);
        if let Some(model) = self.model.upgrade() {
            model.add_items(&item_list, &self.media_source, clear);
        }
    }
}

impl MediaTreeListenerCb for ModelListenerCb {
    fn on_item_preparse_ended(
        &self,
        _tree: &MediaTreePtr,
        _node: &Arc<InputItemNode>,
        _status: i32,
    ) {
    }

    fn on_item_cleared(&self, tree: &MediaTreePtr, node: &Arc<InputItemNode>) {
        if !Arc::ptr_eq(node, &tree.root) {
            return;
        }
        let children = node.children_snapshot();
        self.refresh(&children, true);
    }

    fn on_item_added(
        &self,
        tree: &MediaTreePtr,
        parent: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    ) {
        if !Arc::ptr_eq(parent, &tree.root) {
            return;
        }
        self.refresh(children, false);
    }

    fn on_item_removed(
        &self,
        tree: &MediaTreePtr,
        node: &Arc<InputItemNode>,
        children: &[Arc<InputItemNode>],
    ) {
        if !Arc::ptr_eq(node, &tree.root) {
            return;
        }
        let item_list = Self::collect_items(children);
        if let Some(model) = self.model.upgrade() {
            model.remove_items(&item_list, &self.media_source);
        }
    }
}

impl MediaSourceModel {
    pub fn new(media_source: MediaSourcePtr) -> SharedMediaSourceModel {
        Arc::new(Self {
            media_source,
            inner: Mutex::new(MediaSourceModelInner {
                medias: Vec::new(),
                listener: None,
                on_media_added: Vec::new(),
                on_media_removed: Vec::new(),
                warnings: Vec::new(),
            }),
        })
    }

    /// Initializes the `MediaTreeListener` for this model if not already initialized.
    pub fn init(self: &Arc<Self>) {
        let mut inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if inner.listener.is_some() {
            return;
        }

        let cb = Arc::new(ModelListenerCb {
            model: Arc::downgrade(self),
            media_source: Arc::clone(&self.media_source),
        });
        inner.listener = Some(MediaTreeListener::new(
            Arc::clone(&self.media_source.tree),
            cb,
        ));
    }

    pub fn medias(&self) -> Vec<SharedInputItem> {
        self.inner
            .lock()
            .map(|g| g.medias.clone())
            .unwrap_or_default()
    }

    pub fn description(&self) -> &str {
        &self.media_source.description
    }

    pub fn tree(&self) -> MediaTreePtr {
        Arc::clone(&self.media_source.tree)
    }

    pub fn warnings(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.warnings.clone())
            .unwrap_or_default()
    }

    pub fn connect_media_added<F>(&self, handler: F)
    where
        F: FnMut(&SharedInputItem) + Send + Sync + 'static,
    {
        if let Ok(mut inner) = self.inner.lock() {
            inner.on_media_added.push(Box::new(handler));
        }
    }

    pub fn connect_media_removed<F>(&self, handler: F)
    where
        F: FnMut(&SharedInputItem) + Send + Sync + 'static,
    {
        if let Ok(mut inner) = self.inner.lock() {
            inner.on_media_removed.push(Box::new(handler));
        }
    }

    /// Adds unique items from `input_list` when `media_source` matches the model's source.
    /// If `clear` is true, existing items are removed and `mediaRemoved` is emitted first.
    pub fn add_items(
        &self,
        input_list: &[SharedInputItem],
        media_source: &MediaSourcePtr,
        clear: bool,
    ) {
        let mut inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if !Arc::ptr_eq(media_source, &self.media_source) {
            inner.warnings.push("unexpected media source".to_string());
            return;
        }

        let inner_ref = &mut *inner;
        if clear {
            let removed = std::mem::take(&mut inner_ref.medias);
            for media in &removed {
                for cb in &mut inner_ref.on_media_removed {
                    cb(media);
                }
            }
        }

        for input_item in input_list {
            if inner_ref.medias.iter().any(|existing| existing == input_item) {
                continue;
            }
            for cb in &mut inner_ref.on_media_added {
                cb(input_item);
            }
            inner_ref.medias.push(input_item.clone());
        }
    }

    /// Removes matching items in `input_list` when `media_source` matches the model's source.
    pub fn remove_items(
        &self,
        input_list: &[SharedInputItem],
        media_source: &MediaSourcePtr,
    ) {
        let mut inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if !Arc::ptr_eq(media_source, &self.media_source) {
            inner.warnings.push("unexpected media source".to_string());
            return;
        }

        let inner_ref = &mut *inner;
        for input_item in input_list {
            if let Some(pos) = inner_ref.medias.iter().position(|m| m == input_item) {
                inner_ref.medias.remove(pos);
                for cb in &mut inner_ref.on_media_removed {
                    cb(input_item);
                }
            }
        }
    }
}

impl Drop for MediaSourceModel {
    fn drop(&mut self) {
        let inner = match self.inner.get_mut() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        // Reset the listener before tearing down stored media items.
        inner.listener = None;

        let removed = std::mem::take(&mut inner.medias);
        for media in &removed {
            for cb in &mut inner.on_media_removed {
                cb(media);
            }
        }
    }
}

/// Thread-safe cache of `MediaSourceModel` weak references keyed by source name.
///
/// Mirrors `MediaSourceCache` in `devicesourceprovider.cpp`.
pub struct MediaSourceCache {
    cache: Mutex<HashMap<String, Weak<MediaSourceModel>>>,
}

impl Default for MediaSourceCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaSourceCache {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn instance() -> &'static Self {
        static INSTANCE: OnceLock<MediaSourceCache> = OnceLock::new();
        INSTANCE.get_or_init(MediaSourceCache::new)
    }

    pub fn get_media_source_model(
        &self,
        provider: &dyn MediaSourceProviderBackend,
        name: &str,
    ) -> Option<SharedMediaSourceModel> {
        let mut cache = match self.cache.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        if let Some(weak) = cache.get(name) {
            if let Some(strong) = weak.upgrade() {
                return Some(strong);
            }
        }

        let media_source = provider.get_media_source(name)?;
        let item = MediaSourceModel::new(media_source);
        cache.insert(name.to_string(), Arc::downgrade(&item));
        Some(item)
    }

    pub fn len(&self) -> usize {
        self.cache.lock().map(|c| c.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Discovery output produced by the worker phase of `DeviceSourceProvider::init()`.
struct InitCtx {
    name: String,
    sources: Vec<SharedMediaSourceModel>,
}

/// Signals emitted by `DeviceSourceProvider` matching Qt signals in `devicesourceprovider.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceSourceSignal {
    Failed,
    NameUpdated(String),
    ItemsUpdated,
}

/// Discovers, filters, and initializes `MediaSourceModel` instances for a given
/// services-discovery category and source-name filter (`"*"` for all sources).
///
/// Mirrors `DeviceSourceProvider` in `devicesourceprovider.cpp`.
pub struct DeviceSourceProvider {
    sd_source: SdCatType,
    source_name: String,
    name: String,
    task_id: u64,
    next_task_id: AtomicU64,
    cancelled_tasks: Vec<u64>,
    media_sources: Vec<SharedMediaSourceModel>,
    signals: Vec<DeviceSourceSignal>,
}

impl DeviceSourceProvider {
    pub fn new(sd_source: SdCatType, source_name: impl Into<String>) -> Self {
        Self {
            sd_source,
            source_name: source_name.into(),
            name: String::new(),
            task_id: 0,
            next_task_id: AtomicU64::new(1),
            cancelled_tasks: Vec::new(),
            media_sources: Vec::new(),
            signals: Vec::new(),
        }
    }

    /// Initializes the provider synchronously using the given backend and global cache.
    pub fn init(&mut self, provider: &dyn MediaSourceProviderBackend) -> VlcResult<()> {
        self.init_with_cache(provider, MediaSourceCache::instance())
    }

    /// Initializes the provider using an explicit `MediaSourceCache`, executing the worker
    /// discovery phase followed by the UI initialization phase.
    pub fn init_with_cache(
        &mut self,
        provider: &dyn MediaSourceProviderBackend,
        cache: &MediaSourceCache,
    ) -> VlcResult<()> {
        if self.sd_source == SdCatType::Undefined {
            return Err(VlcError::InvalidArg(
                "sd_source category must not be Undefined".to_string(),
            ));
        }

        let task_id = self.next_task_id.fetch_add(1, Ordering::Relaxed);
        self.task_id = task_id;

        // Worker phase
        let provider_list = provider.list_sources(self.sd_source);
        let mut ctx = InitCtx {
            name: String::new(),
            sources: Vec::new(),
        };

        for meta in provider_list {
            if self.source_name != "*" && self.source_name != meta.name {
                continue;
            }

            let Some(media_source) = cache.get_media_source_model(provider, &meta.name) else {
                continue;
            };

            if ctx.name.is_empty() {
                ctx.name.push_str(&meta.longname);
            } else {
                ctx.name.push_str(", ");
                ctx.name.push_str(&meta.longname);
            }
            ctx.sources.push(media_source);
        }

        // UI phase
        self.name = ctx.name.clone();
        self.signals.push(DeviceSourceSignal::NameUpdated(ctx.name));

        for media_source in ctx.sources {
            media_source.init();
            self.media_sources.push(media_source);
        }

        if !self.media_sources.is_empty() {
            self.signals.push(DeviceSourceSignal::ItemsUpdated);
        } else {
            self.signals.push(DeviceSourceSignal::Failed);
        }

        self.task_id = 0;
        Ok(())
    }

    pub fn cancel_pending(&mut self) {
        if self.task_id != 0 {
            self.cancelled_tasks.push(self.task_id);
            self.task_id = 0;
        }
    }

    pub fn sd_source(&self) -> SdCatType {
        self.sd_source
    }

    pub fn source_name(&self) -> &str {
        &self.source_name
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn media_sources(&self) -> &[SharedMediaSourceModel] {
        &self.media_sources
    }

    pub fn take_signals(&mut self) -> Vec<DeviceSourceSignal> {
        std::mem::take(&mut self.signals)
    }

    pub fn cancelled_tasks(&self) -> &[u64] {
        &self.cancelled_tasks
    }
}

impl Drop for DeviceSourceProvider {
    fn drop(&mut self) {
        self.cancel_pending();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockBackend {
        metas: Vec<MediaSourceMeta>,
        sources: HashMap<String, MediaSourcePtr>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                metas: Vec::new(),
                sources: HashMap::new(),
            }
        }

        fn register(&mut self, name: &str, longname: &str, cat: SdCatType) -> MediaSourcePtr {
            let tree = Arc::new(MediaTree::new());
            let source = MediaSource::new(longname, tree);
            self.metas.push(MediaSourceMeta {
                name: name.to_string(),
                longname: longname.to_string(),
                category: cat,
            });
            self.sources.insert(name.to_string(), Arc::clone(&source));
            source
        }
    }

    impl MediaSourceProviderBackend for MockBackend {
        fn list_sources(&self, category: SdCatType) -> Vec<MediaSourceMeta> {
            self.metas
                .iter()
                .filter(|m| m.category == category)
                .cloned()
                .collect()
        }

        fn get_media_source(&self, name: &str) -> Option<MediaSourcePtr> {
            self.sources.get(name).cloned()
        }
    }

    #[test]
    fn media_source_model_dedups_clears_and_validates_source() {
        let tree = Arc::new(MediaTree::new());
        let source = MediaSource::new("LAN Discovery", Arc::clone(&tree));
        let other_source = MediaSource::new("Other", Arc::new(MediaTree::new()));
        let model = MediaSourceModel::new(Arc::clone(&source));

        let added = Arc::new(AtomicUsize::new(0));
        let removed = Arc::new(AtomicUsize::new(0));
        {
            let added = Arc::clone(&added);
            model.connect_media_added(move |_| {
                added.fetch_add(1, Ordering::Relaxed);
            });
        }
        {
            let removed = Arc::clone(&removed);
            model.connect_media_removed(move |_| {
                removed.fetch_add(1, Ordering::Relaxed);
            });
        }
        model.init();

        let item_a = SharedInputItem::new(InputItem::new("NAS", "smb://nas.local"));
        let item_b = SharedInputItem::new(InputItem::new("Printer", "ipp://printer.local"));

        // Mismatched source must be ignored with a warning.
        model.add_items(&[item_a.clone()], &other_source, false);
        assert_eq!(model.warnings().len(), 1);
        assert!(model.medias().is_empty());

        // Root node itemAdded delivers deduplicated items.
        let node_a = InputItemNode::new(Some(item_a.clone()));
        let node_a_dup = InputItemNode::new(Some(item_a.clone()));
        let node_b = InputItemNode::new(Some(item_b.clone()));
        tree.notify_item_added(&tree.root, &[node_a.clone(), node_a_dup, node_b.clone()]);
        assert_eq!(model.medias().len(), 2);
        assert_eq!(added.load(Ordering::Relaxed), 2);

        // Non-root node events are ignored.
        tree.notify_item_removed(&node_a, &[node_b.clone()]);
        assert_eq!(model.medias().len(), 2);

        // Root node removal removes only matching item.
        tree.notify_item_removed(&tree.root, &[node_a]);
        assert_eq!(model.medias(), vec![item_b.clone()]);
        assert_eq!(removed.load(Ordering::Relaxed), 1);

        // Root node clear replaces existing items with root's current children.
        tree.root.add_child(InputItemNode::new(Some(item_a.clone())));
        tree.notify_item_cleared(&tree.root);
        assert_eq!(model.medias(), vec![item_a]);
        assert_eq!(removed.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn media_source_cache_reuses_strong_and_evicts_dropped() {
        let mut backend = MockBackend::new();
        backend.register("upnp", "Universal Plug'n'Play", SdCatType::Lan);

        let cache = MediaSourceCache::new();
        let first = cache.get_media_source_model(&backend, "upnp").unwrap();
        let second = cache.get_media_source_model(&backend, "upnp").unwrap();
        assert!(Arc::ptr_eq(&first, &second));

        drop(first);
        drop(second);

        let third = cache.get_media_source_model(&backend, "upnp").unwrap();
        assert_eq!(third.description(), "Universal Plug'n'Play");
        assert!(cache.get_media_source_model(&backend, "missing").is_none());
    }

    #[test]
    fn device_source_provider_filters_concatenates_names_and_signals_status() {
        let mut backend = MockBackend::new();
        let smb_src = backend.register("smb", "SMB", SdCatType::Lan);
        backend.register("mdns", "mDNS", SdCatType::Lan);
        backend.register("podcast", "Podcasts", SdCatType::Internet);

        let cache = MediaSourceCache::new();

        // Wildcard '*' selects all providers in the category and joins longnames with ", ".
        let mut all_lan = DeviceSourceProvider::new(SdCatType::Lan, "*");
        all_lan.init_with_cache(&backend, &cache).unwrap();
        assert_eq!(all_lan.name(), "SMB, mDNS");
        assert_eq!(all_lan.media_sources().len(), 2);
        assert_eq!(
            all_lan.take_signals(),
            vec![
                DeviceSourceSignal::NameUpdated("SMB, mDNS".to_string()),
                DeviceSourceSignal::ItemsUpdated,
            ]
        );

        // Exact filter selects only "smb" and reuses the cached MediaSourceModel.
        let mut only_smb = DeviceSourceProvider::new(SdCatType::Lan, "smb");
        only_smb.init_with_cache(&backend, &cache).unwrap();
        assert_eq!(only_smb.name(), "SMB");
        assert_eq!(only_smb.media_sources().len(), 1);
        assert!(Arc::ptr_eq(
            &only_smb.media_sources()[0],
            &all_lan.media_sources()[0]
        ));

        // Verify listener was initialized on the returned source model.
        let item = SharedInputItem::new(InputItem::new("Share", "smb://host/share"));
        smb_src
            .tree
            .notify_item_added(&smb_src.tree.root, &[InputItemNode::new(Some(item.clone()))]);
        assert_eq!(only_smb.media_sources()[0].medias(), vec![item]);

        // Unmatched filter emits NameUpdated("") + Failed.
        let mut none_found = DeviceSourceProvider::new(SdCatType::Devices, "nonexistent");
        none_found.init_with_cache(&backend, &cache).unwrap();
        assert!(none_found.media_sources().is_empty());
        assert_eq!(
            none_found.take_signals(),
            vec![
                DeviceSourceSignal::NameUpdated(String::new()),
                DeviceSourceSignal::Failed,
            ]
        );

        // Undefined category returns InvalidArg.
        let mut invalid = DeviceSourceProvider::new(SdCatType::Undefined, "*");
        assert!(matches!(
            invalid.init_with_cache(&backend, &cache),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn shared_input_item_hash_uses_name_and_uri_scheme() {
        let a = SharedInputItem::new(InputItem::new("Server", "smb://192.168.1.10/media"));
        let b = SharedInputItem::new(InputItem::new("Server", "smb://other-host/share"));
        let c = SharedInputItem::new(InputItem::new("Server", "http://192.168.1.10/media"));

        assert_ne!(a, b);
        assert_eq!(hash_shared_input_item(&a, 42), hash_shared_input_item(&b, 42));
        assert_ne!(hash_shared_input_item(&a, 42), hash_shared_input_item(&c, 42));
    }
}
