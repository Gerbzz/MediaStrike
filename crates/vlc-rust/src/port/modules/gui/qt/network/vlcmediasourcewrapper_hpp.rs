//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/vlcmediasourcewrapper.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/vlcmediasourcewrapper.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   wrapping `include/vlc_media_source.h` and `include/vlc_cxx_helpers.hpp`
//!   (LGPL-2.1-or-later).
//!
//! Provides reference-counted smart pointers for media sources (`MediaSourcePtr`)
//! and media trees (`MediaTreePtr`) along with the RAII lock guard
//! `MediaTreeLocker`.

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use crate::prelude::*;

/// Safe, nullable, reference-counted shared pointer mirroring
/// `::vlc::vlc_shared_data_ptr<T, Hold, Release>`.
///
/// Cloning a non-null pointer increments the strong reference count (`Hold`),
/// and dropping it decrements the reference count (`Release`).
#[derive(Debug)]
pub struct VlcSharedDataPtr<T> {
    inner: Option<Arc<T>>,
}

impl<T> VlcSharedDataPtr<T> {
    /// Wraps a newly created shared resource (`hold = false` ownership transfer).
    pub fn new(value: T) -> Self {
        Self {
            inner: Some(Arc::new(value)),
        }
    }

    /// Wraps an existing `Arc<T>`.
    pub fn from_arc(arc: Arc<T>) -> Self {
        Self { inner: Some(arc) }
    }

    /// Creates a null shared pointer (`nullptr`).
    pub const fn null() -> Self {
        Self { inner: None }
    }

    /// Returns `true` if the pointer is null.
    pub fn is_null(&self) -> bool {
        self.inner.is_none()
    }

    /// Returns `true` if the pointer holds a non-null resource (`explicit operator bool()`).
    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    /// Returns a shared reference to the underlying resource, if non-null (`get()`).
    pub fn get(&self) -> Option<&T> {
        self.inner.as_deref()
    }

    /// Returns a reference to the underlying `Arc<T>`, if non-null.
    pub fn as_arc(&self) -> Option<&Arc<T>> {
        self.inner.as_ref()
    }

    /// Replaces the held resource, releasing any previously held reference (`reset()`).
    pub fn reset(&mut self, value: Option<Arc<T>>) {
        self.inner = value;
    }

    /// Clears this pointer to null, releasing the held reference if any.
    pub fn clear(&mut self) {
        self.inner = None;
    }

    /// Takes ownership of the inner `Arc<T>`, leaving `self` null.
    pub fn take(&mut self) -> Option<Arc<T>> {
        self.inner.take()
    }

    /// Returns the current strong reference count (`0` if null).
    pub fn ref_count(&self) -> usize {
        self.inner.as_ref().map_or(0, Arc::strong_count)
    }

    /// Returns `true` if both pointers refer to the exact same allocation or are both null.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.inner, &other.inner) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T> Default for VlcSharedDataPtr<T> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T> Clone for VlcSharedDataPtr<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T> PartialEq for VlcSharedDataPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl<T> Eq for VlcSharedDataPtr<T> {}

impl<T> From<T> for VlcSharedDataPtr<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T> From<Arc<T>> for VlcSharedDataPtr<T> {
    fn from(arc: Arc<T>) -> Self {
        Self::from_arc(arc)
    }
}

/// Node in a VLC media tree, mirroring `input_item_node_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaTreeNode {
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
    pub children: Vec<MediaTreeNode>,
}

impl MediaTreeNode {
    /// Creates a new leaf media tree node.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
            children: Vec::new(),
        }
    }

    /// Appends a child node and returns its index.
    pub fn add_child(&mut self, child: MediaTreeNode) -> usize {
        self.children.push(child);
        self.children.len() - 1
    }

    /// Recursively finds the first child node matching `uri`.
    pub fn find_by_uri(&self, uri: &str) -> Option<&MediaTreeNode> {
        for child in &self.children {
            if child.uri == uri {
                return Some(child);
            }
            if let Some(found) = child.find_by_uri(uri) {
                return Some(found);
            }
        }
        None
    }

    /// Removes direct or nested children matching `uri`, returning `true` if any were removed.
    pub fn remove_by_uri(&mut self, uri: &str) -> bool {
        let before = self.children.len();
        self.children.retain(|c| c.uri != uri);
        let mut removed = self.children.len() != before;
        for child in &mut self.children {
            if child.remove_by_uri(uri) {
                removed = true;
            }
        }
        removed
    }

    /// Returns the number of direct children on this node.
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

/// Reference-counted media tree mirroring `vlc_media_tree_t`.
///
/// Tree traversal and mutation must be performed while holding the
/// non-recursive tree lock (typically via [`MediaTreeLocker`]).
#[derive(Debug)]
pub struct VlcMediaTree {
    root: Mutex<MediaTreeNode>,
}

impl VlcMediaTree {
    /// Creates an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Self {
        Self {
            root: Mutex::new(MediaTreeNode::default()),
        }
    }

    /// Creates a media tree initialized with the given root node.
    pub fn with_root(root: MediaTreeNode) -> Self {
        Self {
            root: Mutex::new(root),
        }
    }

    /// Creates a new reference-counted [`MediaTreePtr`].
    pub fn new_ptr() -> MediaTreePtr {
        VlcSharedDataPtr::new(Self::new())
    }

    /// Acquires the non-recursive tree lock (`vlc_media_tree_Lock`).
    pub fn lock(&self) -> VlcResult<MutexGuard<'_, MediaTreeNode>> {
        self.root
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))
    }

    /// Attempts to acquire the tree lock without blocking.
    pub fn try_lock(&self) -> VlcResult<Option<MutexGuard<'_, MediaTreeNode>>> {
        match self.root.try_lock() {
            Ok(guard) => Ok(Some(guard)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => {
                Err(VlcError::Generic("media tree mutex poisoned".to_string()))
            }
        }
    }
}

impl Default for VlcMediaTree {
    fn default() -> Self {
        Self::new()
    }
}

/// Media source associated with a services discovery module and its media tree,
/// mirroring `vlc_media_source_t`.
#[derive(Debug)]
pub struct VlcMediaSource {
    pub tree: MediaTreePtr,
    pub description: String,
}

impl VlcMediaSource {
    /// Constructs a new `VlcMediaSource` wrapping a `MediaTreePtr` and description.
    pub fn new(tree: MediaTreePtr, description: impl Into<String>) -> Self {
        Self {
            tree,
            description: description.into(),
        }
    }

    /// Constructs a new reference-counted [`MediaSourcePtr`].
    pub fn new_ptr(tree: MediaTreePtr, description: impl Into<String>) -> MediaSourcePtr {
        VlcSharedDataPtr::new(Self::new(tree, description))
    }

    /// Returns a reference to the associated [`MediaTreePtr`].
    pub fn tree(&self) -> &MediaTreePtr {
        &self.tree
    }

    /// Returns the human-readable services discovery description.
    pub fn description(&self) -> &str {
        &self.description
    }
}

/// Upstream C alias for [`VlcMediaSource`].
pub type vlc_media_source_t = VlcMediaSource;
/// Upstream C alias for [`VlcMediaTree`].
pub type vlc_media_tree_t = VlcMediaTree;

/// Shared pointer to a [`VlcMediaSource`], mirroring C++ `MediaSourcePtr`.
pub type MediaSourcePtr = VlcSharedDataPtr<VlcMediaSource>;

/// Shared pointer to a [`VlcMediaTree`], mirroring C++ `MediaTreePtr`.
pub type MediaTreePtr = VlcSharedDataPtr<VlcMediaTree>;

/// RAII lock guard for a [`MediaTreePtr`], mirroring C++ `MediaTreeLocker`.
///
/// Acquires the underlying tree lock on construction (`vlc_media_tree_Lock`)
/// and releases it automatically when dropped (`vlc_media_tree_Unlock`).
/// This guard does not implement `Clone` or `Copy`.
#[derive(Debug)]
pub struct MediaTreeLocker<'a> {
    guard: MutexGuard<'a, MediaTreeNode>,
}

impl<'a> MediaTreeLocker<'a> {
    /// Locks `tree` and returns an RAII `MediaTreeLocker` guard.
    ///
    /// Returns [`VlcError::InvalidArg`] if `tree` is null.
    pub fn new(tree: &'a MediaTreePtr) -> VlcResult<Self> {
        let inner = tree
            .get()
            .ok_or_else(|| VlcError::InvalidArg("cannot lock null MediaTreePtr".to_string()))?;
        let guard = inner.lock()?;
        Ok(Self { guard })
    }

    /// Non-blocking attempt to lock `tree`.
    ///
    /// Returns `Ok(None)` if the tree is currently locked elsewhere, or
    /// [`VlcError::InvalidArg`] if `tree` is null.
    pub fn try_new(tree: &'a MediaTreePtr) -> VlcResult<Option<Self>> {
        let inner = tree
            .get()
            .ok_or_else(|| VlcError::InvalidArg("cannot lock null MediaTreePtr".to_string()))?;
        Ok(inner.try_lock()?.map(|guard| Self { guard }))
    }

    /// Returns an immutable reference to the locked tree's root node.
    pub fn root(&self) -> &MediaTreeNode {
        &self.guard
    }

    /// Returns a mutable reference to the locked tree's root node.
    pub fn root_mut(&mut self) -> &mut MediaTreeNode {
        &mut self.guard
    }
}

impl<'a> Deref for MediaTreeLocker<'a> {
    type Target = MediaTreeNode;

    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}

impl<'a> DerefMut for MediaTreeLocker<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_data_ptr_hold_release_and_identity() {
        let null_tree = MediaTreePtr::null();
        assert!(null_tree.is_null());
        assert!(!null_tree.is_valid());
        assert_eq!(null_tree.ref_count(), 0);
        assert!(null_tree.get().is_none());

        let tree_a = VlcMediaTree::new_ptr();
        assert!(!tree_a.is_null());
        assert!(tree_a.is_valid());
        assert_eq!(tree_a.ref_count(), 1);

        let tree_a_clone = tree_a.clone();
        assert_eq!(tree_a.ref_count(), 2);
        assert_eq!(tree_a, tree_a_clone);

        let tree_b = VlcMediaTree::new_ptr();
        assert_ne!(tree_a, tree_b);

        drop(tree_a_clone);
        assert_eq!(tree_a.ref_count(), 1);

        let mut taken_holder = tree_a.clone();
        assert_eq!(tree_a.ref_count(), 2);
        let arc = taken_holder.take();
        assert!(arc.is_some());
        assert!(taken_holder.is_null());
        drop(arc);
        assert_eq!(tree_a.ref_count(), 1);
    }

    #[test]
    fn media_source_wraps_tree_and_description() {
        let tree = VlcMediaTree::new_ptr();
        let source = VlcMediaSource::new_ptr(tree.clone(), "Local Network (mDNS)");
        let source_clone = source.clone();

        assert_eq!(source.ref_count(), 2);
        assert_eq!(source, source_clone);

        let inner = source.get().expect("source should be non-null");
        assert_eq!(inner.description(), "Local Network (mDNS)");
        assert_eq!(inner.tree(), &tree);
        assert_eq!(tree.ref_count(), 2);

        drop(source_clone);
        drop(source);
        assert_eq!(tree.ref_count(), 1);
    }

    #[test]
    fn media_tree_locker_raii_lock_and_unlock() {
        let tree = VlcMediaTree::new_ptr();

        {
            let mut locker = MediaTreeLocker::new(&tree).expect("locking valid tree succeeds");
            // Non-recursive lock must report contention while held.
            assert!(MediaTreeLocker::try_new(&tree)
                .expect("try_new on non-null tree succeeds")
                .is_none());

            let mut node = MediaTreeNode::new("NAS Share", "smb://nas.local/media");
            node.meta.set("protocol", "smb");
            locker.add_child(node);
            assert_eq!(locker.child_count(), 1);
        }

        // Lock must be released when MediaTreeLocker is dropped.
        let mut locker = MediaTreeLocker::try_new(&tree)
            .expect("try_new succeeds")
            .expect("lock should be free after drop");
        let found = locker
            .find_by_uri("smb://nas.local/media")
            .expect("child added under lock persists");
        assert_eq!(found.name, "NAS Share");
        assert_eq!(found.meta.get("protocol"), Some("smb"));
        assert!(locker.remove_by_uri("smb://nas.local/media"));
        assert_eq!(locker.child_count(), 0);
    }

    #[test]
    fn media_tree_locker_rejects_null_tree() {
        let null_tree = MediaTreePtr::null();
        let err_new = MediaTreeLocker::new(&null_tree).unwrap_err();
        assert!(matches!(err_new, VlcError::InvalidArg(_)));

        let err_try = MediaTreeLocker::try_new(&null_tree).unwrap_err();
        assert!(matches!(err_try, VlcError::InvalidArg(_)));
    }
}
