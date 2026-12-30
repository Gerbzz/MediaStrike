//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networksourcesmodel.cpp`
//! (and its companion interface `modules/gui/qt/network/networksourcesmodel.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2020 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Qt `Qt::UserRole` base offset (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Model data roles matching `NetworkSourcesModel::Role`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Role {
    SourceName = QT_USER_ROLE + 1,
    SourceLongName = QT_USER_ROLE + 2,
    SourceType = QT_USER_ROLE + 3,
    SourceArtwork = QT_USER_ROLE + 4,
}

impl Role {
    /// Convert a raw Qt role integer to `Role`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::SourceName as i32 => Some(Self::SourceName),
            x if x == Self::SourceLongName as i32 => Some(Self::SourceLongName),
            x if x == Self::SourceType as i32 => Some(Self::SourceType),
            x if x == Self::SourceArtwork as i32 => Some(Self::SourceArtwork),
            _ => None,
        }
    }

    /// QML role name string matching `NetworkSourcesModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::SourceName => "name",
            Self::SourceLongName => "long_name",
            Self::SourceType => "type",
            Self::SourceArtwork => "artwork",
        }
    }
}

/// Model item classification matching `NetworkSourcesModel::ItemType`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemType {
    /// Provided for UI entry "Add a service".
    Dummy = -1,
    /// Concrete media source entry.
    Source = 0,
}

/// Sort direction matching `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Service discovery categories matching `services_discovery_category_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ServicesDiscoveryCategory {
    Devices,
    Lan,
    #[default]
    Internet,
    MyComputer,
}

/// Metadata entry mirroring `vlc_media_source_meta`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub long_name: String,
}

impl MediaSourceMeta {
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
        }
    }
}

/// Abstraction over `vlc_media_source_provider` and QRC/local icon existence checks.
pub trait MediaSourceProvider: Send + Sync {
    /// List available media source metadata for `category`.
    /// Returning `None` mirrors `vlc_media_source_provider_List(...) == nullptr`.
    fn list(&self, category: ServicesDiscoveryCategory) -> Option<Vec<MediaSourceMeta>>;

    /// Check whether a resolved local or QRC resource path exists
    /// (mirrors `QFileInfo::exists(QQmlFile::urlToLocalFileOrQrc(iconName))`).
    fn resource_exists(&self, _local_or_qrc_path: &str) -> bool {
        false
    }
}

/// Deterministic in-memory `MediaSourceProvider` implementation.
#[derive(Debug, Clone, Default)]
pub struct StaticMediaSourceProvider {
    sources: HashMap<ServicesDiscoveryCategory, Option<Vec<MediaSourceMeta>>>,
    resources: HashSet<String>,
}

impl StaticMediaSourceProvider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a list of sources for a service discovery category.
    pub fn with_category(
        mut self,
        category: ServicesDiscoveryCategory,
        entries: Option<Vec<MediaSourceMeta>>,
    ) -> Self {
        self.sources.insert(category, entries);
        self
    }

    /// Register an existing QRC or local resource path (e.g. `":/sd/jamendo.svg"` or `"qrc:///sd/jamendo.svg"`).
    pub fn with_resource(mut self, path: impl Into<String>) -> Self {
        let raw = path.into();
        let normalized = url_to_local_file_or_qrc(&raw);
        self.resources.insert(raw);
        self.resources.insert(normalized);
        self
    }
}

impl MediaSourceProvider for StaticMediaSourceProvider {
    fn list(&self, category: ServicesDiscoveryCategory) -> Option<Vec<MediaSourceMeta>> {
        self.sources.get(&category).cloned().flatten()
    }

    fn resource_exists(&self, local_or_qrc_path: &str) -> bool {
        self.resources.contains(local_or_qrc_path)
    }
}

/// Pure-Rust representation of `MainCtx` carrying the media source provider.
#[derive(Clone)]
pub struct MainCtx {
    id: u64,
    provider: Arc<dyn MediaSourceProvider>,
}

impl MainCtx {
    pub fn new(id: u64, provider: Arc<dyn MediaSourceProvider>) -> Self {
        Self { id, provider }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn provider(&self) -> &dyn MediaSourceProvider {
        self.provider.as_ref()
    }
}

impl PartialEq for MainCtx {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && Arc::ptr_eq(&self.provider, &other.provider)
    }
}

impl Eq for MainCtx {}

impl fmt::Debug for MainCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MainCtx").field("id", &self.id).finish_non_exhaustive()
    }
}

/// Mirrors `QQmlFile::urlToLocalFileOrQrc`.
pub fn url_to_local_file_or_qrc(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("qrc:///") {
        format!(":/{rest}")
    } else if let Some(rest) = url.strip_prefix("qrc:/") {
        format!(":/{rest}")
    } else {
        url.to_string()
    }
}

/// Resolve the artwork URL for a media source name following upstream rules.
pub fn resolve_source_artwork<F>(name: &str, resource_exists: F) -> String
where
    F: Fn(&str) -> bool,
{
    if name.starts_with("podcast") {
        "qrc:///sd/podcast.svg".to_string()
    } else if name.starts_with("radio") {
        "qrc:///sd/radio.svg".to_string()
    } else if name.starts_with("lua{") {
        if let Some(sd_pos) = name.find("sd='") {
            let head = sd_pos + 4;
            if let Some(rel_tail) = name[head..].find('\'') {
                let sd_name = &name[head..head + rel_tail];
                let icon_name = format!("qrc:///sd/{sd_name}.svg");
                let local_or_qrc = url_to_local_file_or_qrc(&icon_name);
                if resource_exists(&local_or_qrc) {
                    return icon_name;
                }
            }
        }
        "qrc:///sd/network.svg".to_string()
    } else {
        String::new()
    }
}

/// Model item mirroring anonymous-namespace `SourceItem` in `networksourcesmodel.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SourceItem {
    pub is_dummy: bool,
    pub name: String,
    pub long_name: String,
    pub artwork_url: String,
}

impl Default for SourceItem {
    fn default() -> Self {
        Self::dummy()
    }
}

impl SourceItem {
    /// Construct the leading dummy item (`isDummy = true`).
    pub fn dummy() -> Self {
        Self {
            is_dummy: true,
            name: String::new(),
            long_name: String::new(),
            artwork_url: String::new(),
        }
    }

    /// Construct a concrete source item from `MediaSourceMeta` without bundled QRC icons.
    pub fn from_meta(meta: &MediaSourceMeta) -> Self {
        Self::from_meta_with_resources(meta, |_| false)
    }

    /// Construct a concrete source item from `MediaSourceMeta` using a resource existence predicate.
    pub fn from_meta_with_resources<F>(meta: &MediaSourceMeta, resource_exists: F) -> Self
    where
        F: Fn(&str) -> bool,
    {
        let artwork_url = resolve_source_artwork(&meta.name, resource_exists);
        Self {
            is_dummy: false,
            name: meta.name.clone(),
            long_name: meta.long_name.clone(),
            artwork_url,
        }
    }
}

/// Shared pointer alias mirroring `SourceItemPtr` (`std::shared_ptr<SourceItem>`).
pub type SourceItemPtr = Arc<SourceItem>;

/// List alias mirroring `SourceItemLists` (`std::vector<SourceItemPtr>`).
pub type SourceItemLists = Vec<SourceItemPtr>;

/// Mirrors `ListCache<SourceItemPtr>::compareItems` (pointer identity comparison).
pub fn compare_list_cache_items(a: &SourceItemPtr, b: &SourceItemPtr) -> bool {
    Arc::ptr_eq(a, b)
}

fn compare_case_insensitive(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

/// Total ordering comparator matching `NetworkSourcesModelPrivate::getSortFunction()`,
/// always placing dummy items first regardless of sort order.
pub fn compare_source_items(a: &SourceItem, b: &SourceItem, sort_order: SortOrder) -> Ordering {
    match (a.is_dummy, b.is_dummy) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => {
            let ord = compare_case_insensitive(&a.name, &b.name);
            match sort_order {
                SortOrder::Ascending => ord,
                SortOrder::Descending => ord.reverse(),
            }
        }
    }
}

/// Private state mirroring `NetworkSourcesModelPrivate`.
#[derive(Debug, Clone)]
pub struct NetworkSourcesModelPrivate {
    pub sd_source: ServicesDiscoveryCategory,
    pub sort_order: SortOrder,
    pub qml_initializing: bool,
    pub loading: bool,
    pub revision: u64,
    pub items: SourceItemLists,
}

impl Default for NetworkSourcesModelPrivate {
    fn default() -> Self {
        Self {
            sd_source: ServicesDiscoveryCategory::Internet,
            sort_order: SortOrder::Ascending,
            qml_initializing: false,
            loading: true,
            revision: 0,
            items: Vec::new(),
        }
    }
}

impl NetworkSourcesModelPrivate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `NetworkSourcesModelPrivate::getItemForRow(int row)`.
    pub fn get_item_for_row(&self, row: isize) -> Option<&SourceItem> {
        if row < 0 {
            return None;
        }
        self.items.get(row as usize).map(|item| item.as_ref())
    }

    /// Mirrors `NetworkSourcesModelPrivate::getSortFunction()`.
    pub fn get_sort_function(&self) -> impl Fn(&SourceItemPtr, &SourceItemPtr) -> Ordering {
        let sort_order = self.sort_order;
        move |a: &SourceItemPtr, b: &SourceItemPtr| compare_source_items(a, b, sort_order)
    }

    /// Mirrors `NetworkSourcesModelPrivate::initializeModel()`.
    ///
    /// Returns `(ok, loading_changed_emitted)`.
    pub fn initialize_model(&mut self, ctx: Option<&MainCtx>) -> (bool, bool) {
        if self.qml_initializing {
            return (false, false);
        }
        let Some(ctx) = ctx else {
            return (false, false);
        };

        if !self.items.is_empty() {
            self.items.clear();
        }

        // Always prepend the dummy item ("Add a service").
        self.items.push(Arc::new(SourceItem::dummy()));

        let provider = ctx.provider();
        let Some(provider_list) = provider.list(self.sd_source) else {
            return (false, false);
        };

        for meta in provider_list {
            let item = Arc::new(SourceItem::from_meta_with_resources(&meta, |p| {
                provider.resource_exists(p)
            }));
            self.items.push(item);
        }

        // Model is never updated after initialization, but revision/loading match LocalListBaseModelPrivate.
        self.revision = self.revision.saturating_add(1);
        self.loading = false;
        (true, true)
    }

    /// Mirrors `NetworkSourcesModelPrivate::getModelData(const QString& pattern)`.
    pub fn get_model_data(&self, pattern: &str) -> SourceItemLists {
        if pattern.is_empty() {
            return self.items.clone();
        }
        let needle = pattern.to_lowercase();
        self.items
            .iter()
            .filter(|item| item.name.to_lowercase().contains(&needle))
            .cloned()
            .collect()
    }

    /// Convenience helper returning `get_model_data(pattern)` sorted via `get_sort_function()`.
    pub fn get_sorted_model_data(&self, pattern: &str) -> SourceItemLists {
        let mut data = self.get_model_data(pattern);
        data.sort_by(self.get_sort_function());
        data
    }
}

/// Pure-Rust port of `NetworkSourcesModel`.
#[derive(Debug, Clone, Default)]
pub struct NetworkSourcesModel {
    ctx: Option<MainCtx>,
    d: NetworkSourcesModelPrivate,
    loading_changed_emissions: u64,
    ctx_changed_emissions: u64,
}

impl NetworkSourcesModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `NetworkSourcesModel::data(const QModelIndex& index, int role)`.
    pub fn data(&self, row: isize, role: i32) -> Option<VlcValue> {
        self.ctx.as_ref()?;
        let item = self.d.get_item_for_row(row)?;
        let typed_role = Role::from_i32(role)?;

        Some(match typed_role {
            Role::SourceName => VlcValue::String(item.name.clone()),
            Role::SourceLongName => VlcValue::String(item.long_name.clone()),
            Role::SourceType => VlcValue::Int(if item.is_dummy {
                ItemType::Dummy as i64
            } else {
                ItemType::Source as i64
            }),
            Role::SourceArtwork => VlcValue::String(item.artwork_url.clone()),
        })
    }

    /// Typed variant of [`Self::data`].
    pub fn data_by_role(&self, row: isize, role: Role) -> Option<VlcValue> {
        self.data(row, role as i32)
    }

    /// Mirrors `NetworkSourcesModel::roleNames()`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (Role::SourceName as i32, Role::SourceName.role_name()),
            (Role::SourceLongName as i32, Role::SourceLongName.role_name()),
            (Role::SourceType as i32, Role::SourceType.role_name()),
            (Role::SourceArtwork as i32, Role::SourceArtwork.role_name()),
        ])
    }

    /// Mirrors `NetworkSourcesModel::setCtx(MainCtx* ctx)`.
    pub fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        if ctx == self.ctx {
            return;
        }

        self.ctx = ctx;
        let (_ok, emitted_loading) = self.d.initialize_model(self.ctx.as_ref());
        if emitted_loading {
            self.loading_changed_emissions = self.loading_changed_emissions.saturating_add(1);
        }
        self.ctx_changed_emissions = self.ctx_changed_emissions.saturating_add(1);
    }

    /// Mirrors `NetworkSourcesModel::getCtx()`.
    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    pub fn set_sd_source(&mut self, sd_source: ServicesDiscoveryCategory) {
        self.d.sd_source = sd_source;
    }

    pub fn sd_source(&self) -> ServicesDiscoveryCategory {
        self.d.sd_source
    }

    pub fn set_sort_order(&mut self, sort_order: SortOrder) {
        self.d.sort_order = sort_order;
    }

    pub fn sort_order(&self) -> SortOrder {
        self.d.sort_order
    }

    pub fn set_qml_initializing(&mut self, qml_initializing: bool) {
        self.d.qml_initializing = qml_initializing;
    }

    pub fn is_loading(&self) -> bool {
        self.d.loading
    }

    pub fn revision(&self) -> u64 {
        self.d.revision
    }

    pub fn row_count(&self) -> usize {
        self.d.items.len()
    }

    pub fn filtered_items(&self, pattern: &str) -> SourceItemLists {
        self.d.get_model_data(pattern)
    }

    pub fn sorted_items(&self, pattern: &str) -> SourceItemLists {
        self.d.get_sorted_model_data(pattern)
    }

    pub fn loading_changed_emissions(&self) -> u64 {
        self.loading_changed_emissions
    }

    pub fn ctx_changed_emissions(&self) -> u64 {
        self.ctx_changed_emissions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_provider() -> Arc<StaticMediaSourceProvider> {
        Arc::new(
            StaticMediaSourceProvider::new()
                .with_resource(":/sd/jamendo.svg")
                .with_category(
                    ServicesDiscoveryCategory::Internet,
                    Some(vec![
                        MediaSourceMeta::new("podcast{foo}", "Podcasts"),
                        MediaSourceMeta::new("radio_dir", "Icecast Radio Directory"),
                        MediaSourceMeta::new("lua{sd='jamendo',longname='Jamendo'}", "Jamendo"),
                        MediaSourceMeta::new("lua{sd='missing',longname='Unknown'}", "Unknown Lua"),
                        MediaSourceMeta::new("upnp", "Universal Plug'n'Play"),
                    ]),
                ),
        )
    }

    #[test]
    fn artwork_resolution_matches_upstream_rules() {
        let provider = sample_provider();
        let check = |p: &str| provider.resource_exists(p);

        assert_eq!(
            resolve_source_artwork("podcast{x}", check),
            "qrc:///sd/podcast.svg"
        );
        assert_eq!(
            resolve_source_artwork("radio_dir", check),
            "qrc:///sd/radio.svg"
        );
        assert_eq!(
            resolve_source_artwork("lua{sd='jamendo',longname='Jamendo'}", check),
            "qrc:///sd/jamendo.svg"
        );
        assert_eq!(
            resolve_source_artwork("lua{sd='missing',longname='Unknown'}", check),
            "qrc:///sd/network.svg"
        );
        assert_eq!(resolve_source_artwork("lua{malformed}", check), "qrc:///sd/network.svg");
        assert_eq!(resolve_source_artwork("upnp", check), "");
    }

    #[test]
    fn initialize_data_roles_and_ctx_idempotency() {
        let mut model = NetworkSourcesModel::new();
        assert_eq!(model.data(0, Role::SourceName as i32), None);

        let ctx = MainCtx::new(1, sample_provider());
        model.set_ctx(Some(ctx.clone()));

        assert_eq!(model.ctx_changed_emissions(), 1);
        assert_eq!(model.loading_changed_emissions(), 1);
        assert!(!model.is_loading());
        assert_eq!(model.revision(), 1);
        assert_eq!(model.row_count(), 6);

        // Setting the exact same ctx is a no-op.
        model.set_ctx(Some(ctx));
        assert_eq!(model.ctx_changed_emissions(), 1);
        assert_eq!(model.loading_changed_emissions(), 1);

        // Row 0 is the dummy item.
        assert_eq!(
            model.data_by_role(0, Role::SourceType),
            Some(VlcValue::Int(ItemType::Dummy as i64))
        );
        assert_eq!(
            model.data_by_role(0, Role::SourceName),
            Some(VlcValue::String(String::new()))
        );

        // Row 1 is podcast.
        assert_eq!(
            model.data_by_role(1, Role::SourceName),
            Some(VlcValue::String("podcast{foo}".to_string()))
        );
        assert_eq!(
            model.data_by_role(1, Role::SourceLongName),
            Some(VlcValue::String("Podcasts".to_string()))
        );
        assert_eq!(
            model.data_by_role(1, Role::SourceType),
            Some(VlcValue::Int(ItemType::Source as i64))
        );
        assert_eq!(
            model.data_by_role(1, Role::SourceArtwork),
            Some(VlcValue::String("qrc:///sd/podcast.svg".to_string()))
        );

        // Out-of-bounds or invalid role returns None.
        assert_eq!(model.data(-1, Role::SourceName as i32), None);
        assert_eq!(model.data(99, Role::SourceName as i32), None);
        assert_eq!(model.data(1, 9999), None);

        let names = model.role_names();
        assert_eq!(names.get(&(Role::SourceName as i32)), Some(&"name"));
        assert_eq!(names.get(&(Role::SourceLongName as i32)), Some(&"long_name"));
        assert_eq!(names.get(&(Role::SourceType as i32)), Some(&"type"));
        assert_eq!(names.get(&(Role::SourceArtwork as i32)), Some(&"artwork"));
    }

    #[test]
    fn sorting_keeps_dummy_first_and_filtering_is_case_insensitive() {
        let mut model = NetworkSourcesModel::new();
        model.set_ctx(Some(MainCtx::new(1, sample_provider())));

        model.set_sort_order(SortOrder::Ascending);
        let asc = model.sorted_items("");
        assert!(asc[0].is_dummy);
        let asc_names: Vec<&str> = asc[1..].iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            asc_names,
            vec![
                "lua{sd='jamendo',longname='Jamendo'}",
                "lua{sd='missing',longname='Unknown'}",
                "podcast{foo}",
                "radio_dir",
                "upnp",
            ]
        );

        model.set_sort_order(SortOrder::Descending);
        let desc = model.sorted_items("");
        assert!(desc[0].is_dummy);
        let desc_names: Vec<&str> = desc[1..].iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            desc_names,
            vec![
                "upnp",
                "radio_dir",
                "podcast{foo}",
                "lua{sd='missing',longname='Unknown'}",
                "lua{sd='jamendo',longname='Jamendo'}",
            ]
        );

        let filtered = model.filtered_items("JAMENDO");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].long_name, "Jamendo");
    }

    #[test]
    fn failed_provider_list_and_list_cache_pointer_identity() {
        let provider = Arc::new(StaticMediaSourceProvider::new());
        let mut model = NetworkSourcesModel::new();
        model.set_ctx(Some(MainCtx::new(42, provider)));

        // Dummy item was pushed before checking provider_list == None, matching C++.
        assert_eq!(model.row_count(), 1);
        assert!(model.is_loading());
        assert_eq!(model.revision(), 0);
        assert_eq!(model.loading_changed_emissions(), 0);
        assert_eq!(model.ctx_changed_emissions(), 1);

        let items = model.filtered_items("");
        let cloned = items[0].clone();
        let distinct = Arc::new(SourceItem::dummy());
        assert!(compare_list_cache_items(&items[0], &cloned));
        assert!(!compare_list_cache_items(&items[0], &distinct));
    }
}
