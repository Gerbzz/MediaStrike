//! Pure-Rust port of `videolan/vlc` `src/misc/objres.c`: `vlc_object_t` resources.
//!
//! Upstream source: `src/misc/objres.c` (and declarations in `src/libvlc.h`,
//! `src/misc/variables.h`, and `include/vlc_objects.h`).
//! Copyright (C) 2017 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_RES_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque resource identifier corresponding to the payload pointer (`void *`)
/// returned by `vlc_objres_new` / `vlc_obj_malloc` / `vlc_obj_calloc` / `vlc_obj_strdup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcResId(pub u64);

/// Release callback invoked when an object resource is freed (`void (*release)(void *)`).
pub type VlcResRelease = Box<dyn FnOnce(&mut [u8]) + Send + 'static>;

/// Single allocated object resource (`struct vlc_res` payload + release callback).
pub struct VlcRes {
    id: VlcResId,
    payload: Vec<u8>,
    release: Option<VlcResRelease>,
}

/// C-style type alias for `VlcRes`.
#[allow(non_camel_case_types)]
pub type vlc_res = VlcRes;

impl fmt::Debug for VlcRes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRes")
            .field("id", &self.id)
            .field("payload_len", &self.payload.len())
            .field("has_release", &self.release.is_some())
            .finish()
    }
}

impl VlcRes {
    /// Returns the unique identifier of this resource.
    pub fn id(&self) -> VlcResId {
        self.id
    }

    /// Returns a shared slice of the resource payload bytes.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// Returns a mutable slice of the resource payload bytes.
    pub fn payload_mut(&mut self) -> &mut [u8] {
        &mut self.payload
    }

    /// Invokes and consumes the resource release callback once.
    fn release(&mut self) {
        if let Some(release_fn) = self.release.take() {
            release_fn(&mut self.payload);
        }
    }
}

/// Singly-linked LIFO node mirroring `struct vlc_res { struct vlc_res *prev; ... }`.
struct VlcResNode {
    res: VlcRes,
    prev: Option<Box<VlcResNode>>,
}

#[allow(dead_code)]
struct VlcResHeader {
    prev: Option<Box<VlcResNode>>,
    release: Option<VlcResRelease>,
}

/// Header byte size mirroring `sizeof(struct vlc_res)` for `ckd_add` overflow checks.
pub const VLC_RES_HEADER_SIZE: usize = std::mem::size_of::<VlcResHeader>();

/// Private LibVLC object data holding the resource stack (`struct vlc_object_internals`).
#[derive(Default)]
pub struct VlcObjectInternals {
    resources: Option<Box<VlcResNode>>,
}

/// C-style type alias for `VlcObjectInternals`.
#[allow(non_camel_case_types)]
pub type vlc_object_internals_t = VlcObjectInternals;

impl fmt::Debug for VlcObjectInternals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcObjectInternals")
            .field("resource_count", &self.len())
            .finish()
    }
}

impl VlcObjectInternals {
    /// Returns the number of resources currently attached to the object.
    pub fn len(&self) -> usize {
        let mut count = 0usize;
        let mut cur = self.resources.as_deref();
        while let Some(node) = cur {
            count += 1;
            cur = node.prev.as_deref();
        }
        count
    }

    /// Returns `true` if no resources are attached.
    pub fn is_empty(&self) -> bool {
        self.resources.is_none()
    }

    /// Releases and drops all resources iteratively in LIFO order.
    fn clear(&mut self) {
        while let Some(mut node) = self.resources.take() {
            self.resources = node.prev.take();
            node.res.release();
        }
    }
}

impl Drop for VlcObjectInternals {
    fn drop(&mut self) {
        // Iterative teardown prevents deep recursion while honoring LIFO release order.
        self.clear();
    }
}

/// Self-contained `vlc_object_t` representation owning `vlc_object_internals`.
#[derive(Debug, Default)]
pub struct VlcObject {
    priv_data: VlcObjectInternals,
}

/// C-style type alias for `VlcObject`.
#[allow(non_camel_case_types)]
pub type vlc_object_t = VlcObject;

impl VlcObject {
    /// Creates an empty `VlcObject` with no attached resources.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of currently attached resources.
    pub fn resource_count(&self) -> usize {
        self.priv_data.len()
    }

    /// Returns `true` if the object has no attached resources.
    pub fn is_empty(&self) -> bool {
        self.priv_data.is_empty()
    }

    /// Looks up a shared view of an attached resource payload by its `VlcResId`.
    pub fn resource(&self, id: VlcResId) -> Option<&[u8]> {
        let mut cur = self.priv_data.resources.as_deref();
        while let Some(node) = cur {
            if node.res.id() == id {
                return Some(node.res.payload());
            }
            cur = node.prev.as_deref();
        }
        None
    }

    /// Looks up a mutable view of an attached resource payload by its `VlcResId`.
    pub fn resource_mut(&mut self, id: VlcResId) -> Option<&mut [u8]> {
        let mut cur = self.priv_data.resources.as_deref_mut();
        while let Some(node) = cur {
            if node.res.id() == id {
                return Some(node.res.payload_mut());
            }
            cur = node.prev.as_deref_mut();
        }
        None
    }

    /// Reads a NUL-terminated UTF-8 string from a resource allocated by `vlc_obj_strdup`.
    pub fn resource_cstr(&self, id: VlcResId) -> Option<&str> {
        let bytes = self.resource(id)?;
        let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        std::str::from_utf8(&bytes[..nul_pos]).ok()
    }
}

/// Returns a shared reference to the object's internals (`vlc_internals(obj)`).
pub fn vlc_internals(obj: &VlcObject) -> &VlcObjectInternals {
    &obj.priv_data
}

/// Returns a mutable reference to the object's internals (`vlc_internals(obj)`).
pub fn vlc_internals_mut(obj: &mut VlcObject) -> &mut VlcObjectInternals {
    &mut obj.priv_data
}

fn vlc_obj_res(obj: &mut VlcObject) -> &mut Option<Box<VlcResNode>> {
    &mut vlc_internals_mut(obj).resources
}

/// Allocates an object resource (`vlc_objres_new` in `src/misc/objres.c`).
///
/// Checks `VLC_RES_HEADER_SIZE + size` for overflow and allocates `size` bytes
/// of storage paired with `release`. Returns `Err(VlcError::NoMem)` on overflow
/// or allocation failure.
pub fn vlc_objres_new<F>(size: usize, release: F) -> VlcResult<VlcRes>
where
    F: FnOnce(&mut [u8]) + Send + 'static,
{
    if VLC_RES_HEADER_SIZE.checked_add(size).is_none() {
        return Err(VlcError::NoMem);
    }

    let mut payload = Vec::new();
    payload.try_reserve_exact(size).map_err(|_| VlcError::NoMem)?;
    payload.resize(size, 0);

    let id = VlcResId(NEXT_RES_ID.fetch_add(1, Ordering::Relaxed));
    Ok(VlcRes {
        id,
        payload,
        release: Some(Box::new(release)),
    })
}

/// Pushes an object resource onto the object's LIFO resource stack
/// (`vlc_objres_push` in `src/misc/objres.c`).
pub fn vlc_objres_push(obj: &mut VlcObject, res: VlcRes) -> VlcResId {
    let id = res.id();
    let pp = vlc_obj_res(obj);
    let prev = pp.take();
    *pp = Some(Box::new(VlcResNode { res, prev }));
    id
}

fn vlc_objres_pop(obj: &mut VlcObject) -> Option<VlcRes> {
    let pp = vlc_obj_res(obj);
    let mut node = pp.take()?;
    *pp = node.prev.take();
    Some(node.res)
}

/// Releases all resources of an object in LIFO (reverse) order and clears the list
/// (`vlc_objres_clear` in `src/misc/objres.c`).
pub fn vlc_objres_clear(obj: &mut VlcObject) {
    while let Some(mut res) = vlc_objres_pop(obj) {
        res.release();
    }
}

/// Releases one object resource explicitly using a custom predicate over `&VlcRes`.
pub fn vlc_objres_remove_by<F>(obj: &mut VlcObject, mut match_fn: F) -> VlcResult<()>
where
    F: FnMut(&VlcRes) -> bool,
{
    let mut cur = vlc_obj_res(obj);

    // Singly-linked list traversal matching C's `vlc_objres_remove`: most lists
    // are small and freed via `vlc_objres_clear()`.
    loop {
        let matched = match cur.as_ref() {
            Some(node) => match_fn(&node.res),
            None => return Err(VlcError::NotFound("object resource not found".to_string())),
        };

        if matched {
            let mut removed = cur.take().expect("node verified as Some");
            *cur = removed.prev.take();
            removed.res.release();
            return Ok(());
        }

        cur = &mut cur.as_mut().expect("node verified as Some").prev;
    }
}

/// Releases one object resource explicitly (`vlc_objres_remove` in `src/misc/objres.c`).
///
/// Traverses the resource list from most recently pushed to oldest, invokes
/// `match_fn(res.payload(), data)` on each node, and releases + removes the first match.
pub fn vlc_objres_remove<T: ?Sized>(
    obj: &mut VlcObject,
    data: &T,
    match_fn: fn(&[u8], &T) -> bool,
) -> VlcResult<()> {
    vlc_objres_remove_by(obj, |res| match_fn(res.payload(), data))
}

fn dummy_release(_data: &mut [u8]) {}

fn idcmp(res: &VlcRes, target: VlcResId) -> bool {
    res.id() == target
}

/// Allocates `size` bytes tied to `obj` (`vlc_obj_malloc` in `src/misc/objres.c`).
pub fn vlc_obj_malloc(obj: &mut VlcObject, size: usize) -> VlcResult<VlcResId> {
    let res = vlc_objres_new(size, dummy_release)?;
    Ok(vlc_objres_push(obj, res))
}

/// Allocates a zero-initialized table of `nmemb * size` bytes tied to `obj`
/// (`vlc_obj_calloc` in `src/misc/objres.c`).
pub fn vlc_obj_calloc(obj: &mut VlcObject, nmemb: usize, size: usize) -> VlcResult<VlcResId> {
    let tabsize = nmemb.checked_mul(size).ok_or(VlcError::NoMem)?;
    let id = vlc_obj_malloc(obj, tabsize)?;
    if let Some(buf) = obj.resource_mut(id) {
        buf.fill(0);
    }
    Ok(id)
}

/// Duplicates a byte slice tied to `obj` (`vlc_obj_memdup` in `src/misc/objres.c`).
pub fn vlc_obj_memdup(obj: &mut VlcObject, base: &[u8]) -> VlcResult<VlcResId> {
    let id = vlc_obj_malloc(obj, base.len())?;
    if let Some(buf) = obj.resource_mut(id) {
        buf.copy_from_slice(base);
    }
    Ok(id)
}

/// Duplicates `str` (with trailing NUL byte) tied to `obj`
/// (`vlc_obj_strdup` in `src/misc/objres.c`).
pub fn vlc_obj_strdup(obj: &mut VlcObject, s: &str) -> VlcResult<VlcResId> {
    let len = s.len().checked_add(1).ok_or(VlcError::NoMem)?;
    let id = vlc_obj_malloc(obj, len)?;
    if let Some(buf) = obj.resource_mut(id) {
        buf[..s.len()].copy_from_slice(s.as_bytes());
        buf[s.len()] = 0;
    }
    Ok(id)
}

/// Manually frees a resource previously allocated on `obj`
/// (`vlc_obj_free` in `src/misc/objres.c`).
pub fn vlc_obj_free(obj: &mut VlcObject, id: VlcResId) -> VlcResult<()> {
    vlc_objres_remove_by(obj, |res| idcmp(res, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn objres_lifo_release_order_and_clear() {
        let log = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let mut obj = VlcObject::new();

        for label in ["first", "second", "third"] {
            let log_ref = Arc::clone(&log);
            let res = vlc_objres_new(4, move |_| {
                log_ref.lock().expect("lock poisoned").push(label);
            })
            .expect("allocation should succeed");
            vlc_objres_push(&mut obj, res);
        }

        assert_eq!(obj.resource_count(), 3);
        vlc_objres_clear(&mut obj);
        assert!(obj.is_empty());
        assert_eq!(obj.resource_count(), 0);
        assert_eq!(
            *log.lock().expect("lock poisoned"),
            vec!["third", "second", "first"]
        );

        // Clearing an already-empty object must be a no-op.
        vlc_objres_clear(&mut obj);
        assert_eq!(log.lock().expect("lock poisoned").len(), 3);
    }

    #[test]
    fn obj_malloc_calloc_strdup_and_free() {
        let mut obj = VlcObject::new();

        let mem_id = vlc_obj_malloc(&mut obj, 4).expect("malloc");
        obj.resource_mut(mem_id)
            .expect("resource present")
            .copy_from_slice(&[1, 2, 3, 4]);
        assert_eq!(obj.resource(mem_id), Some(&[1u8, 2, 3, 4][..]));

        let tab_id = vlc_obj_calloc(&mut obj, 3, 2).expect("calloc");
        assert_eq!(obj.resource(tab_id), Some(&[0u8; 6][..]));

        let empty_tab = vlc_obj_calloc(&mut obj, 0, 16).expect("zero calloc");
        assert_eq!(obj.resource(empty_tab), Some(&[][..]));

        let str_id = vlc_obj_strdup(&mut obj, "mediastrike").expect("strdup");
        assert_eq!(obj.resource(str_id), Some(b"mediastrike\0".as_slice()));
        assert_eq!(obj.resource_cstr(str_id), Some("mediastrike"));
        assert_eq!(obj.resource_count(), 4);

        // Freeing one resource leaves the others intact; double-free returns NotFound.
        vlc_obj_free(&mut obj, tab_id).expect("free tab_id");
        assert!(obj.resource(tab_id).is_none());
        assert_eq!(obj.resource_count(), 3);
        assert_eq!(
            vlc_obj_free(&mut obj, tab_id),
            Err(VlcError::NotFound("object resource not found".to_string()))
        );
        assert_eq!(obj.resource_cstr(str_id), Some("mediastrike"));
    }

    #[test]
    fn objres_remove_by_payload_matcher() {
        let released = Arc::new(Mutex::new(Vec::<u8>::new()));
        let mut obj = VlcObject::new();

        for tag in [10u8, 20u8, 30u8] {
            let released_ref = Arc::clone(&released);
            let mut res = vlc_objres_new(1, move |buf| {
                released_ref.lock().expect("lock poisoned").push(buf[0]);
            })
            .expect("alloc");
            res.payload_mut()[0] = tag;
            vlc_objres_push(&mut obj, res);
        }

        fn matches_slice(payload: &[u8], target: &[u8]) -> bool {
            payload == target
        }

        vlc_objres_remove(&mut obj, &[20u8][..], matches_slice).expect("remove middle");
        assert_eq!(*released.lock().expect("lock poisoned"), vec![20]);
        assert_eq!(obj.resource_count(), 2);

        vlc_objres_clear(&mut obj);
        assert_eq!(*released.lock().expect("lock poisoned"), vec![20, 30, 10]);
    }

    #[test]
    fn overflow_checks_return_no_mem() {
        let mut obj = VlcObject::new();

        assert_eq!(
            vlc_objres_new(usize::MAX, |_| {}).unwrap_err(),
            VlcError::NoMem
        );
        assert_eq!(
            vlc_objres_new(usize::MAX - VLC_RES_HEADER_SIZE + 1, |_| {}).unwrap_err(),
            VlcError::NoMem
        );
        assert_eq!(
            vlc_obj_calloc(&mut obj, usize::MAX, 2).unwrap_err(),
            VlcError::NoMem
        );
        assert!(obj.is_empty());
    }

    #[test]
    fn object_drop_releases_remaining_resources() {
        let released = Arc::new(Mutex::new(Vec::<u32>::new()));
        {
            let mut obj = VlcObject::new();
            for n in 1..=3 {
                let released_ref = Arc::clone(&released);
                let res = vlc_objres_new(0, move |_| {
                    released_ref.lock().expect("lock poisoned").push(n);
                })
                .expect("alloc");
                vlc_objres_push(&mut obj, res);
            }
            let _ = vlc_obj_memdup(&mut obj, b"abc").expect("memdup");
        }
        assert_eq!(*released.lock().expect("lock poisoned"), vec![3, 2, 1]);
    }
}
