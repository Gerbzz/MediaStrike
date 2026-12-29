//! Pure-Rust port of `videolan/vlc` `src/media_source/media_source.h`.
//!
//! Upstream source: `src/media_source/media_source.h` (and its included public
//! contract from `include/vlc_media_source.h`).
//!
//! Original C copyright & license:
//! Copyright (C) 2018 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Upstream VLC object type name passed to `vlc_custom_create` in `media_source.c`.
pub const MEDIA_SOURCE_PROVIDER_TYPE_NAME: &str = "media-source-provider";

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Lightweight safe representation of a `vlc_object_t` handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObjectHandle {
    pub id: u64,
    pub object_type: String,
    pub parent_id: Option<u64>,
}

impl VlcObjectHandle {
    /// Creates a new VLC object handle with an optional parent handle.
    pub fn new(object_type: impl Into<String>, parent: Option<&VlcObjectHandle>) -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            object_type: object_type.into(),
            parent_id: parent.map(|p| p.id),
        }
    }
}

/// Safe Rust equivalent of VLC's `VLC_OBJECT(obj)` conversion macro used by
/// `#define vlc_media_source_provider_New(obj) vlc_media_source_provider_New(VLC_OBJECT(obj))`.
pub trait AsVlcObject {
    fn as_vlc_object(&self) -> &VlcObjectHandle;
}

impl AsVlcObject for VlcObjectHandle {
    fn as_vlc_object(&self) -> &VlcObjectHandle {
        self
    }
}

impl<T: AsVlcObject + ?Sized> AsVlcObject for &T {
    fn as_vlc_object(&self) -> &VlcObjectHandle {
        (*self).as_vlc_object()
    }
}

/// Service discovery categories (`enum services_discovery_category_e` in
/// `include/vlc_services_discovery.h`, included via `vlc_media_source.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES = 1`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN = 2`).
    Lan = 2,
    /// Internet or website channels services (`SD_CAT_INTERNET = 3`).
    Internet = 3,
    /// Computer services, like discs or apps (`SD_CAT_MYCOMPUTER = 4`).
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Converts a raw C `enum services_discovery_category_e` integer (`0` = all).
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            1 => Some(Self::Devices),
            2 => Some(Self::Lan),
            3 => Some(Self::Internet),
            4 => Some(Self::MyComputer),
            _ => None,
        }
    }
}

/// Description of an available media source (`struct vlc_media_source_meta`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

/// List of media source metadata (`vlc_media_source_meta_list_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaSourceMetaList {
    items: Vec<VlcMediaSourceMeta>,
}

impl VlcMediaSourceMetaList {
    /// Creates a metadata list from collected descriptors.
    pub fn new(items: Vec<VlcMediaSourceMeta>) -> Self {
        Self { items }
    }

    /// Equivalent to `vlc_media_source_meta_list_Count()`.
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no descriptors are present.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Equivalent to `vlc_media_source_meta_list_Get()`.
    pub fn get(&self, index: usize) -> Option<&VlcMediaSourceMeta> {
        self.items.get(index)
    }

    /// Iterates over all metadata items in the list.
    pub fn iter(&self) -> std::slice::Iter<'_, VlcMediaSourceMeta> {
        self.items.iter()
    }
}

/// Node in a `VlcMediaTree` holding item metadata and child nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaTreeNode {
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
    pub children: Vec<VlcMediaTreeNode>,
}

impl VlcMediaTreeNode {
    /// Creates a new media tree node.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
            children: Vec::new(),
        }
    }
}

/// Hierarchical tree of media items owned by a `VlcMediaSource` (`vlc_media_tree_t`).
#[derive(Debug, Default)]
pub struct VlcMediaTree {
    pub root: VlcMediaTreeNode,
}

impl VlcMediaTree {
    /// Equivalent to `vlc_media_tree_New()`.
    pub fn new() -> Self {
        Self {
            root: VlcMediaTreeNode::new("", ""),
        }
    }

    /// Adds a child node directly under the root node.
    pub fn add_root_child(&mut self, child: VlcMediaTreeNode) -> usize {
        self.root.children.push(child);
        self.root.children.len() - 1
    }

    /// Removes the first root child whose URI matches `uri`, returning `true` if found.
    pub fn remove_by_uri(&mut self, uri: &str) -> bool {
        if let Some(pos) = self.root.children.iter().position(|n| n.uri == uri) {
            self.root.children.remove(pos);
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
struct MediaSourceEntry {
    name: String,
    source: Weak<VlcMediaSource>,
}

#[derive(Debug, Default)]
struct ProviderInner {
    descriptors: Vec<VlcMediaSourceMeta>,
    active_sources: Vec<MediaSourceEntry>,
}

/// Media source (`vlc_media_source_t`) associated with a services discovery entry.
///
/// Clients hold `Arc<VlcMediaSource>` (matching `vlc_media_source_Hold()` /
/// `vlc_media_source_Release()`). Dropping the last `Arc` automatically unregisters
/// the active source from its owning provider.
#[derive(Debug)]
pub struct VlcMediaSource {
    name: String,
    description: String,
    tree: Arc<Mutex<VlcMediaTree>>,
    provider_inner: Weak<Mutex<ProviderInner>>,
}

impl VlcMediaSource {
    /// Returns the service discovery module name identifying this media source.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the human-readable description (`vlc_media_source_t::description`).
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns the shared media tree (`vlc_media_source_t::tree`).
    pub fn tree(&self) -> &Arc<Mutex<VlcMediaTree>> {
        &self.tree
    }
}

impl Drop for VlcMediaSource {
    fn drop(&mut self) {
        if let Some(inner_arc) = self.provider_inner.upgrade() {
            if let Ok(mut inner) = inner_arc.lock() {
                inner.active_sources.retain(|entry| {
                    entry.name != self.name && entry.source.strong_count() > 0
                });
            }
        }
    }
}

/// Media source provider (`vlc_media_source_provider_t`).
///
/// Declared in `src/media_source/media_source.h` via:
/// - `vlc_media_source_provider_New(vlc_object_t *parent)`
/// - `vlc_media_source_provider_Delete(vlc_media_source_provider_t *msp)`
#[derive(Debug)]
pub struct VlcMediaSourceProvider {
    obj: VlcObjectHandle,
    inner: Arc<Mutex<ProviderInner>>,
}

impl AsVlcObject for VlcMediaSourceProvider {
    fn as_vlc_object(&self) -> &VlcObjectHandle {
        &self.obj
    }
}

impl VlcMediaSourceProvider {
    /// Creates a new media source provider attached to an optional parent `vlc_object_t`.
    ///
    /// Mirrors `vlc_media_source_provider_New(parent)`.
    pub fn new(parent: Option<&dyn AsVlcObject>) -> Self {
        let parent_handle = parent.map(AsVlcObject::as_vlc_object);
        Self {
            obj: VlcObjectHandle::new(MEDIA_SOURCE_PROVIDER_TYPE_NAME, parent_handle),
            inner: Arc::new(Mutex::new(ProviderInner::default())),
        }
    }

    /// Deletes and consumes the media source provider (`vlc_media_source_provider_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Returns the underlying VLC object handle for this provider.
    pub fn object(&self) -> &VlcObjectHandle {
        &self.obj
    }

    /// Returns `"media-source-provider"`.
    pub fn type_name(&self) -> &str {
        &self.obj.object_type
    }

    /// Registers an available services discovery descriptor with this provider.
    pub fn register_descriptor(&self, meta: VlcMediaSourceMeta) -> VlcResult<()> {
        if meta.name.is_empty() {
            return Err(VlcError::InvalidArg(
                "media source name must not be empty".to_string(),
            ));
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("provider lock poisoned".to_string()))?;
        if let Some(existing) = inner.descriptors.iter_mut().find(|d| d.name == meta.name) {
            *existing = meta;
        } else {
            inner.descriptors.push(meta);
        }
        Ok(())
    }

    /// Returns the active, refcounted `VlcMediaSource` identified by `name`,
    /// creating it if not already open (`vlc_media_source_provider_GetMediaSource`).
    pub fn get_media_source(&self, name: &str) -> VlcResult<Arc<VlcMediaSource>> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "media source name must not be empty".to_string(),
            ));
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("provider lock poisoned".to_string()))?;

        inner
            .active_sources
            .retain(|entry| entry.source.strong_count() > 0);

        if let Some(existing) = inner
            .active_sources
            .iter()
            .find(|entry| entry.name == name)
            .and_then(|entry| entry.source.upgrade())
        {
            return Ok(existing);
        }

        let description = inner
            .descriptors
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.longname.clone())
            .unwrap_or_else(|| name.to_string());

        let ms = Arc::new(VlcMediaSource {
            name: name.to_string(),
            description,
            tree: Arc::new(Mutex::new(VlcMediaTree::new())),
            provider_inner: Arc::downgrade(&self.inner),
        });

        inner.active_sources.push(MediaSourceEntry {
            name: name.to_string(),
            source: Arc::downgrade(&ms),
        });

        Ok(ms)
    }

    /// Returns the number of currently active (open) media sources.
    pub fn active_count(&self) -> VlcResult<usize> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("provider lock poisoned".to_string()))?;
        inner
            .active_sources
            .retain(|entry| entry.source.strong_count() > 0);
        Ok(inner.active_sources.len())
    }

    /// Lists available media source descriptors, optionally filtered by `category`
    /// (`vlc_media_source_provider_List`). Returns `None` when empty, matching
    /// upstream C behavior (`NULL` on empty list).
    pub fn list(
        &self,
        category: Option<ServicesDiscoveryCategory>,
    ) -> VlcResult<Option<VlcMediaSourceMetaList>> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("provider lock poisoned".to_string()))?;
        let filtered: Vec<VlcMediaSourceMeta> = inner
            .descriptors
            .iter()
            .filter(|meta| category.is_none_or(|cat| meta.category == cat))
            .cloned()
            .collect();
        if filtered.is_empty() {
            Ok(None)
        } else {
            Ok(Some(VlcMediaSourceMetaList::new(filtered)))
        }
    }
}

/// Exact C-API equivalent of `vlc_media_source_provider_New(vlc_object_t *parent)`
/// and its `VLC_OBJECT(obj)` convenience macro in `src/media_source/media_source.h`.
pub fn vlc_media_source_provider_new(
    parent: Option<&dyn AsVlcObject>,
) -> VlcResult<Box<VlcMediaSourceProvider>> {
    Ok(Box::new(VlcMediaSourceProvider::new(parent)))
}

/// Exact C-API equivalent of `vlc_media_source_provider_Delete(vlc_media_source_provider_t *msp)`
/// in `src/media_source/media_source.h`.
pub fn vlc_media_source_provider_delete(msp: Option<Box<VlcMediaSourceProvider>>) {
    if let Some(provider) = msp {
        provider.delete();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_new_and_delete_lifecycle() {
        let root_obj = VlcObjectHandle::new("libvlc", None);
        let provider = vlc_media_source_provider_new(Some(&root_obj))
            .expect("provider creation must succeed");

        assert_eq!(provider.type_name(), MEDIA_SOURCE_PROVIDER_TYPE_NAME);
        assert_eq!(provider.object().parent_id, Some(root_obj.id));
        assert_eq!(provider.active_count().unwrap(), 0);

        vlc_media_source_provider_delete(Some(provider));
        // Deleting None must be a safe no-op.
        vlc_media_source_provider_delete(None);
    }

    #[test]
    fn media_source_refcounting_and_release_cleanup() {
        let provider = vlc_media_source_provider_new(None).unwrap();
        provider
            .register_descriptor(VlcMediaSourceMeta {
                name: "upnp".to_string(),
                longname: "Universal Plug'n'Play".to_string(),
                category: ServicesDiscoveryCategory::Lan,
            })
            .unwrap();

        let ms1 = provider.get_media_source("upnp").unwrap();
        let ms2 = provider.get_media_source("upnp").unwrap();

        assert!(Arc::ptr_eq(&ms1, &ms2));
        assert_eq!(ms1.description(), "Universal Plug'n'Play");
        assert_eq!(provider.active_count().unwrap(), 1);

        drop(ms1);
        assert_eq!(provider.active_count().unwrap(), 1);

        drop(ms2);
        assert_eq!(provider.active_count().unwrap(), 0);
    }

    #[test]
    fn provider_list_filters_by_category() {
        let provider = vlc_media_source_provider_new(None).unwrap();
        assert!(provider.list(None).unwrap().is_none());

        provider
            .register_descriptor(VlcMediaSourceMeta {
                name: "mtp".to_string(),
                longname: "MTP devices".to_string(),
                category: ServicesDiscoveryCategory::Devices,
            })
            .unwrap();
        provider
            .register_descriptor(VlcMediaSourceMeta {
                name: "sap".to_string(),
                longname: "Network streams (SAP)".to_string(),
                category: ServicesDiscoveryCategory::Lan,
            })
            .unwrap();
        provider
            .register_descriptor(VlcMediaSourceMeta {
                name: "podcast".to_string(),
                longname: "Podcasts".to_string(),
                category: ServicesDiscoveryCategory::Internet,
            })
            .unwrap();

        let all = provider.list(None).unwrap().expect("expected non-empty list");
        assert_eq!(all.count(), 3);
        assert_eq!(all.get(0).map(|m| m.name.as_str()), Some("mtp"));

        let lan_only = provider
            .list(Some(ServicesDiscoveryCategory::Lan))
            .unwrap()
            .expect("expected LAN descriptor");
        assert_eq!(lan_only.count(), 1);
        assert_eq!(lan_only.get(0).map(|m| m.name.as_str()), Some("sap"));

        assert!(
            provider
                .list(Some(ServicesDiscoveryCategory::MyComputer))
                .unwrap()
                .is_none()
        );
        assert_eq!(ServicesDiscoveryCategory::from_raw(0), None);
        assert_eq!(
            ServicesDiscoveryCategory::from_raw(4),
            Some(ServicesDiscoveryCategory::MyComputer)
        );
    }

    #[test]
    fn media_tree_node_metadata_and_children() {
        let provider = vlc_media_source_provider_new(None).unwrap();
        let ms = provider.get_media_source("disc").unwrap();

        {
            let mut tree = ms.tree().lock().unwrap();
            let mut node = VlcMediaTreeNode::new("Track 1", "cdda:///dev/sr0#1");
            node.meta.set("artist", "Test Artist");
            let idx = tree.add_root_child(node);
            assert_eq!(idx, 0);
            assert_eq!(
                tree.root.children[0].meta.get("artist"),
                Some("Test Artist")
            );
            assert!(tree.remove_by_uri("cdda:///dev/sr0#1"));
            assert!(!tree.remove_by_uri("cdda:///dev/sr0#1"));
        }
    }
}
