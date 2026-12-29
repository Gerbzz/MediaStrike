//! Pure-Rust port of `videolan/vlc` `src/misc/ancillary.c` (and `include/vlc_ancillary.h`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(dead_code)]

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// ID of an ancillary (`vlc_ancillary_id`).
///
/// Each ancillary user can construct a unique ID via [`vlc_ancillary_id`].
pub type VlcAncillaryId = VlcFourcc;

/// Construct a [`VlcAncillaryId`] from four ASCII bytes (`VLC_ANCILLARY_ID(a, b, c, d)`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Dolby Vision metadata ancillary ID (`VLC_ANCILLARY_ID_DOVI`).
pub const VLC_ANCILLARY_ID_DOVI: VlcAncillaryId = vlc_ancillary_id(b'D', b'o', b'V', b'i');

/// HDR10+ dynamic metadata ancillary ID (`VLC_ANCILLARY_ID_HDR10PLUS`).
pub const VLC_ANCILLARY_ID_HDR10PLUS: VlcAncillaryId = vlc_ancillary_id(b'H', b'D', b'R', b'+');

/// Embedded ICC profile ancillary ID (`VLC_ANCILLARY_ID_ICC`).
pub const VLC_ANCILLARY_ID_ICC: VlcAncillaryId = vlc_ancillary_id(b'i', b'C', b'C', b'P');

/// VPx alpha data ancillary ID (`VLC_ANCILLARY_ID_VPX_ALPHA`).
pub const VLC_ANCILLARY_ID_VPX_ALPHA: VlcAncillaryId = vlc_ancillary_id(b'v', b'p', b'x', b'A');

type FreeCallback = Box<dyn FnOnce(Box<dyn Any + Send + Sync>) + Send>;

struct VlcAncillaryInner {
    id: VlcAncillaryId,
    data: Option<Box<dyn Any + Send + Sync>>,
    free_cb: Mutex<Option<FreeCallback>>,
}

impl Drop for VlcAncillaryInner {
    fn drop(&mut self) {
        if let Some(data) = self.data.take() {
            if let Ok(slot) = self.free_cb.get_mut() {
                if let Some(cb) = slot.take() {
                    cb(data);
                }
            }
        }
    }
}

/// Refcounted ancillary holding typed user data and an optional release callback
/// (`struct vlc_ancillary`).
#[derive(Clone)]
pub struct VlcAncillary {
    inner: Arc<VlcAncillaryInner>,
}

impl fmt::Debug for VlcAncillary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAncillary")
            .field("id", &self.inner.id)
            .field("strong_count", &Arc::strong_count(&self.inner))
            .finish()
    }
}

impl VlcAncillary {
    /// Create a refcounted ancillary with a custom release callback
    /// (`vlc_ancillary_CreateWithFreeCb`).
    ///
    /// When the final reference is released, `free_cb` is invoked with the owned `data`.
    pub fn create_with_free_cb<T, F>(data: T, id: VlcAncillaryId, free_cb: F) -> Self
    where
        T: Any + Send + Sync + 'static,
        F: FnOnce(T) + Send + 'static,
    {
        let boxed_cb: FreeCallback = Box::new(move |boxed_any: Box<dyn Any + Send + Sync>| {
            if let Ok(val) = boxed_any.downcast::<T>() {
                free_cb(*val);
            }
        });
        Self {
            inner: Arc::new(VlcAncillaryInner {
                id,
                data: Some(Box::new(data)),
                free_cb: Mutex::new(Some(boxed_cb)),
            }),
        }
    }

    /// Create a refcounted ancillary with an optional custom release callback.
    pub fn create_with_optional_free_cb<T, F>(
        data: T,
        id: VlcAncillaryId,
        free_cb: Option<F>,
    ) -> Self
    where
        T: Any + Send + Sync + 'static,
        F: FnOnce(T) + Send + 'static,
    {
        match free_cb {
            Some(cb) => Self::create_with_free_cb(data, id, cb),
            None => Self::create(data, id),
        }
    }

    /// Create a refcounted ancillary whose payload is dropped normally when the
    /// last reference is released (`vlc_ancillary_Create`).
    pub fn create<T>(data: T, id: VlcAncillaryId) -> Self
    where
        T: Any + Send + Sync + 'static,
    {
        Self {
            inner: Arc::new(VlcAncillaryInner {
                id,
                data: Some(Box::new(data)),
                free_cb: Mutex::new(None),
            }),
        }
    }

    /// Increment the reference count and return a new handle (`vlc_ancillary_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Release this handle (`vlc_ancillary_Release`).
    ///
    /// If this was the last reference, the custom `free_cb` (if any) is invoked
    /// and the payload is dropped.
    pub fn release(self) {
        drop(self);
    }

    /// Return the ancillary identifier.
    pub fn id(&self) -> VlcAncillaryId {
        self.inner.id
    }

    /// Return the current strong reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Return whether two handles point to the same underlying ancillary allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Borrow the underlying dynamically-typed payload (`vlc_ancillary_GetData`).
    pub fn data_any(&self) -> Option<&(dyn Any + Send + Sync)> {
        self.inner.data.as_deref()
    }

    /// Borrow the underlying payload downcast to `T` (`vlc_ancillary_GetData`).
    pub fn get_data<T: Any>(&self) -> Option<&T> {
        self.inner
            .data
            .as_deref()
            .and_then(|any| any.downcast_ref::<T>())
    }
}

/// Create an ancillary with a release callback (`vlc_ancillary_CreateWithFreeCb`).
pub fn vlc_ancillary_create_with_free_cb<T, F>(
    data: T,
    id: VlcAncillaryId,
    free_cb: F,
) -> VlcAncillary
where
    T: Any + Send + Sync + 'static,
    F: FnOnce(T) + Send + 'static,
{
    VlcAncillary::create_with_free_cb(data, id, free_cb)
}

/// Create an ancillary whose payload is dropped when released (`vlc_ancillary_Create`).
pub fn vlc_ancillary_create<T>(data: T, id: VlcAncillaryId) -> VlcAncillary
where
    T: Any + Send + Sync + 'static,
{
    VlcAncillary::create(data, id)
}

/// Release an ancillary handle (`vlc_ancillary_Release`).
pub fn vlc_ancillary_release(ancillary: VlcAncillary) {
    ancillary.release();
}

/// Hold an ancillary handle (`vlc_ancillary_Hold`).
pub fn vlc_ancillary_hold(ancillary: &VlcAncillary) -> VlcAncillary {
    ancillary.hold()
}

/// Get typed data stored in an ancillary (`vlc_ancillary_GetData`).
pub fn vlc_ancillary_get_data<T: Any>(ancillary: &VlcAncillary) -> Option<&T> {
    ancillary.get_data::<T>()
}

/// Array of refcounted ancillaries keyed by [`VlcAncillaryId`] (`vlc_ancillary_array`).
#[derive(Debug, Clone, Default)]
pub struct VlcAncillaryArray {
    items: Vec<VlcAncillary>,
}

impl VlcAncillaryArray {
    /// Initialize an empty ancillary array (`vlc_ancillary_array_Init`).
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Initialize an empty ancillary array (`vlc_ancillary_array_Init`).
    pub const fn init() -> Self {
        Self::new()
    }

    /// Clear all ancillaries in the array, releasing one reference to each
    /// (`vlc_ancillary_array_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Return the number of ancillaries currently stored in the array.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Return `true` if the array contains no ancillaries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Return a slice of all stored ancillaries.
    pub fn as_slice(&self) -> &[VlcAncillary] {
        &self.items
    }

    /// Iterate over stored ancillaries.
    pub fn iter(&self) -> std::slice::Iter<'_, VlcAncillary> {
        self.items.iter()
    }

    /// Insert an ancillary into the array (`vlc_ancillary_array_Insert`).
    ///
    /// If an ancillary with the same ID already exists in the array, it is
    /// replaced in-place by the new ancillary (releasing the old reference and
    /// holding the new one).
    pub fn insert(&mut self, ancillary: &VlcAncillary) -> VlcResult<()> {
        let id = ancillary.id();
        for item in &mut self.items {
            if item.id() == id {
                // Hold before dropping the previous slot in case both handles
                // refer to the same underlying ancillary with refcount == 1.
                *item = ancillary.hold();
                return Ok(());
            }
        }

        self.items.try_reserve(1).map_err(|_| VlcError::NoMem)?;
        self.items.push(ancillary.hold());
        Ok(())
    }

    /// Look up an ancillary by ID (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.items.iter().find(|item| item.id() == id)
    }

    /// Look up an ancillary by ID and downcast its payload to `T`.
    pub fn get_data<T: Any>(&self, id: VlcAncillaryId) -> Option<&T> {
        self.get(id).and_then(|item| item.get_data::<T>())
    }

    /// Merge all ancillaries from `src` into `self` (`vlc_ancillary_array_Merge`).
    ///
    /// Previous ancillaries in `self` are preserved; on ID conflict, `src` takes
    /// precedence.
    pub fn merge(&mut self, src: &VlcAncillaryArray) -> VlcResult<()> {
        if src.items.is_empty() {
            return Ok(());
        }

        for item in &src.items {
            self.insert(item)?;
        }
        Ok(())
    }

    /// Merge `src` into `self` and clear `src` (`vlc_ancillary_array_MergeAndClear`).
    ///
    /// When `self` is empty, `src`'s buffer is moved into `self` directly (fast path).
    pub fn merge_and_clear(&mut self, src: &mut VlcAncillaryArray) -> VlcResult<()> {
        if self.items.is_empty() {
            self.items = std::mem::take(&mut src.items);
            return Ok(());
        }

        self.merge(src)?;
        src.clear();
        Ok(())
    }
}

/// Initialize an ancillary array (`vlc_ancillary_array_Init`).
pub fn vlc_ancillary_array_init(array: &mut VlcAncillaryArray) {
    array.clear();
}

/// Clear an ancillary array (`vlc_ancillary_array_Clear`).
pub fn vlc_ancillary_array_clear(array: &mut VlcAncillaryArray) {
    array.clear();
}

/// Merge `src_array` into `dst_array` (`vlc_ancillary_array_Merge`).
pub fn vlc_ancillary_array_merge(
    dst_array: &mut VlcAncillaryArray,
    src_array: &VlcAncillaryArray,
) -> VlcResult<()> {
    dst_array.merge(src_array)
}

/// Merge `src_array` into `dst_array` and clear `src_array`
/// (`vlc_ancillary_array_MergeAndClear`).
pub fn vlc_ancillary_array_merge_and_clear(
    dst_array: &mut VlcAncillaryArray,
    src_array: &mut VlcAncillaryArray,
) -> VlcResult<()> {
    dst_array.merge_and_clear(src_array)
}

/// Insert an ancillary into `array` (`vlc_ancillary_array_Insert`).
pub fn vlc_ancillary_array_insert(
    array: &mut VlcAncillaryArray,
    ancillary: &VlcAncillary,
) -> VlcResult<()> {
    array.insert(ancillary)
}

/// Look up an ancillary by ID in `array` (`vlc_ancillary_array_Get`).
pub fn vlc_ancillary_array_get(
    array: &VlcAncillaryArray,
    id: VlcAncillaryId,
) -> Option<&VlcAncillary> {
    array.get(id)
}

/// Dolby Vision reshaping method (`enum vlc_dovi_reshape_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcDoviReshapeMethod {
    #[default]
    Polynomial = 0,
    Mmr = 1,
}

/// Dolby Vision NLQ method (`enum vlc_dovi_nlq_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcDoviNlqMethod {
    #[default]
    None = -1,
    LinearDz = 0,
}

/// Dolby Vision reshaping curve (`struct vlc_dovi_reshape_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDoviReshape {
    pub num_pivots: u8,
    pub pivots: [u16; 9],
    pub mapping_idc: [VlcDoviReshapeMethod; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [i64; 8],
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

/// Dolby Vision NLQ parameters (`struct vlc_dovi_nlq_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDoviNlq {
    pub offset_depth: u8,
    pub offset: u16,
    pub hdr_in_max: u64,
    pub dz_slope: u64,
    pub dz_threshold: u64,
}

/// Dolby Vision metadata description (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub nlq_method_idc: VlcDoviNlqMethod,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [VlcDoviReshape; 3],
    pub nlq: [VlcDoviNlq; 3],
}

/// HDR10+ dynamic metadata histogram sample.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcHdrDynamicHistogram {
    pub percentage: u8,
    pub percentile: f32,
}

/// HDR10+ dynamic metadata (`vlc_video_hdr_dynamic_metadata_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcVideoHdrDynamicMetadata {
    pub country_code: u8,
    pub application_version: u8,
    pub targeted_luminance: f32,
    pub maxscl: [f32; 3],
    pub average_maxrgb: f32,
    pub num_histogram: u8,
    pub histogram: [VlcHdrDynamicHistogram; 15],
    pub fraction_bright_pixels: f32,
    pub tone_mapping_flag: u8,
    pub knee_point_x: f32,
    pub knee_point_y: f32,
    pub num_bezier_anchors: u8,
    pub bezier_curve_anchors: [f32; 15],
}

/// Embedded ICC profile (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// VPx alpha plane payload (`vlc_vpx_alpha_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVpxAlpha {
    pub data: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn test_ancillary_refcount_hold_release_and_free_cb() {
        let freed = Arc::new(AtomicUsize::new(0));
        let freed_cb = Arc::clone(&freed);

        let anc = vlc_ancillary_create_with_free_cb(42_u32, VLC_ANCILLARY_ID_DOVI, move |val| {
            freed_cb.fetch_add(val as usize, Ordering::SeqCst);
        });
        assert_eq!(anc.strong_count(), 1);
        assert_eq!(vlc_ancillary_get_data::<u32>(&anc), Some(&42));

        let held = vlc_ancillary_hold(&anc);
        assert_eq!(anc.strong_count(), 2);
        assert!(anc.ptr_eq(&held));

        vlc_ancillary_release(anc);
        assert_eq!(freed.load(Ordering::SeqCst), 0);
        assert_eq!(held.strong_count(), 1);

        vlc_ancillary_release(held);
        assert_eq!(freed.load(Ordering::SeqCst), 42);
    }

    #[test]
    fn test_ancillary_array_insert_replace_and_get() {
        let released_old = Arc::new(AtomicUsize::new(0));
        let released_old_cb = Arc::clone(&released_old);

        let id_a = vlc_ancillary_id(b'T', b'E', b'S', b'A');
        let id_b = vlc_ancillary_id(b'T', b'E', b'S', b'B');

        let mut array = VlcAncillaryArray::init();
        let a1 = vlc_ancillary_create_with_free_cb(10_usize, id_a, move |v| {
            released_old_cb.fetch_add(v, Ordering::SeqCst);
        });
        let b1 = vlc_ancillary_create("hello".to_string(), id_b);
        let a2 = vlc_ancillary_create(20_usize, id_a);

        vlc_ancillary_array_insert(&mut array, &a1).unwrap();
        vlc_ancillary_array_insert(&mut array, &b1).unwrap();
        assert_eq!(array.len(), 2);
        assert_eq!(a1.strong_count(), 2);

        // Drop external reference to a1 so replacing it in the array triggers free_cb.
        vlc_ancillary_release(a1);
        assert_eq!(released_old.load(Ordering::SeqCst), 0);

        vlc_ancillary_array_insert(&mut array, &a2).unwrap();
        assert_eq!(released_old.load(Ordering::SeqCst), 10);
        assert_eq!(array.len(), 2);
        assert_eq!(
            vlc_ancillary_array_get(&array, id_a).and_then(|a| a.get_data::<usize>()),
            Some(&20)
        );
        assert_eq!(
            array.get_data::<String>(id_b).map(String::as_str),
            Some("hello")
        );
        assert!(vlc_ancillary_array_get(&array, VLC_ANCILLARY_ID_ICC).is_none());
    }

    #[test]
    fn test_ancillary_array_merge_and_clear() {
        let id1 = vlc_ancillary_id(b'A', b'N', b'C', b'1');
        let id2 = vlc_ancillary_id(b'A', b'N', b'C', b'2');
        let id3 = vlc_ancillary_id(b'A', b'N', b'C', b'3');

        let mut dst = VlcAncillaryArray::new();
        let mut src = VlcAncillaryArray::new();

        dst.insert(&vlc_ancillary_create(1_i32, id1)).unwrap();
        dst.insert(&vlc_ancillary_create(2_i32, id2)).unwrap();
        src.insert(&vlc_ancillary_create(20_i32, id2)).unwrap();
        src.insert(&vlc_ancillary_create(30_i32, id3)).unwrap();

        // Fast path into empty array.
        let mut fast_dst = VlcAncillaryArray::new();
        let mut fast_src = src.clone();
        vlc_ancillary_array_merge_and_clear(&mut fast_dst, &mut fast_src).unwrap();
        assert!(fast_src.is_empty());
        assert_eq!(fast_dst.len(), 2);
        assert_eq!(fast_dst.get_data::<i32>(id2), Some(&20));

        // Slow path into non-empty array: dst keeps id1, src overrides id2, adds id3.
        vlc_ancillary_array_merge_and_clear(&mut dst, &mut src).unwrap();
        assert!(src.is_empty());
        assert_eq!(dst.len(), 3);
        assert_eq!(dst.get_data::<i32>(id1), Some(&1));
        assert_eq!(dst.get_data::<i32>(id2), Some(&20));
        assert_eq!(dst.get_data::<i32>(id3), Some(&30));

        vlc_ancillary_array_clear(&mut dst);
        assert!(dst.is_empty());
    }

    #[test]
    fn test_self_reinsert_and_well_known_ids() {
        assert_eq!(VLC_ANCILLARY_ID_DOVI.to_bytes(), *b"DoVi");
        assert_eq!(VLC_ANCILLARY_ID_HDR10PLUS.to_bytes(), *b"HDR+");
        assert_eq!(VLC_ANCILLARY_ID_ICC.to_bytes(), *b"iCCP");
        assert_eq!(VLC_ANCILLARY_ID_VPX_ALPHA.to_bytes(), *b"vpxA");

        let freed = Arc::new(AtomicUsize::new(0));
        let freed_cb = Arc::clone(&freed);

        let mut array = VlcAncillaryArray::new();
        let item = vlc_ancillary_create_with_free_cb(99_usize, VLC_ANCILLARY_ID_ICC, move |_| {
            freed_cb.fetch_add(1, Ordering::SeqCst);
        });
        array.insert(&item).unwrap();
        vlc_ancillary_release(item);

        // Only the array holds the ancillary now; reinserting a clone from the array
        // must keep it alive.
        let cloned = array.get(VLC_ANCILLARY_ID_ICC).unwrap().hold();
        array.insert(&cloned).unwrap();
        vlc_ancillary_release(cloned);

        assert_eq!(freed.load(Ordering::SeqCst), 0);
        assert_eq!(array.get_data::<usize>(VLC_ANCILLARY_ID_ICC), Some(&99));

        array.clear();
        assert_eq!(freed.load(Ordering::SeqCst), 1);
    }
}
