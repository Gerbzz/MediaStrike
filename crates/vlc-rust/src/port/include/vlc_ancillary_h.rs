//! Pure-Rust port of `videolan/vlc` [`include/vlc_ancillary.h`](https://code.videolan.org/videolan/vlc/-/blob/master/include/vlc_ancillary.h)
//! (with array/refcount semantics matching `src/misc/ancillary.c`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Ancillaries are reference-counted side-data payloads (such as Dolby Vision,
//! HDR10+, embedded ICC profiles, and VPx alpha planes) that can be attached to
//! frames and pictures and automatically forwarded through filter chains.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Identifier of an ancillary payload (`vlc_ancillary_id`).
///
/// Each ancillary user can define its own unique 4-byte identifier via
/// [`vlc_ancillary_id`].
pub type VlcAncillaryId = VlcFourcc;

/// Constructs a [`VlcAncillaryId`] from four ASCII/byte components
/// (`VLC_ANCILLARY_ID(a, b, c, d)`).
pub const fn vlc_ancillary_id(a: u8, b: u8, c: u8, d: u8) -> VlcAncillaryId {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Callback invoked when the last reference to a [`VlcAncillary`] is dropped
/// (`vlc_ancillary_free_cb`).
pub type VlcAncillaryFreeCb<T> = Box<dyn FnOnce(T) + Send + Sync>;

struct VlcAncillaryInner {
    id: VlcAncillaryId,
    data: Option<Box<dyn Any + Send + Sync>>,
    free_cb: Option<Box<dyn FnOnce(Box<dyn Any + Send + Sync>) + Send + Sync>>,
}

impl Drop for VlcAncillaryInner {
    fn drop(&mut self) {
        if let Some(data) = self.data.take() {
            if let Some(free_cb) = self.free_cb.take() {
                free_cb(data);
            }
        }
    }
}

/// Reference-counted ancillary container holding an opaque typed payload and
/// an optional release callback (`struct vlc_ancillary`).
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
    /// Creates a new ancillary holding `data` with identifier `id`
    /// (`vlc_ancillary_Create`).
    pub fn new<T: Any + Send + Sync>(id: VlcAncillaryId, data: T) -> Self {
        Self {
            inner: Arc::new(VlcAncillaryInner {
                id,
                data: Some(Box::new(data)),
                free_cb: None,
            }),
        }
    }

    /// Creates a new ancillary holding `data` with identifier `id` and a custom
    /// destructor callback `free_cb` (`vlc_ancillary_CreateWithFreeCb`).
    ///
    /// `free_cb` is invoked once when the final reference is released.
    pub fn with_free_cb<T, F>(id: VlcAncillaryId, data: T, free_cb: F) -> Self
    where
        T: Any + Send + Sync,
        F: FnOnce(T) + Send + Sync + 'static,
    {
        let wrapped_cb: Box<dyn FnOnce(Box<dyn Any + Send + Sync>) + Send + Sync> =
            Box::new(move |boxed: Box<dyn Any + Send + Sync>| {
                if let Ok(typed) = boxed.downcast::<T>() {
                    free_cb(*typed);
                }
            });

        Self {
            inner: Arc::new(VlcAncillaryInner {
                id,
                data: Some(Box::new(data)),
                free_cb: Some(wrapped_cb),
            }),
        }
    }

    /// Returns the [`VlcAncillaryId`] identifying this ancillary.
    pub fn id(&self) -> VlcAncillaryId {
        self.inner.id
    }

    /// Increments the reference count and returns a handle to the same
    /// ancillary (`vlc_ancillary_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases this handle (`vlc_ancillary_Release`).
    ///
    /// If the reference count reaches 0, the payload is dropped (or passed to
    /// the registered `free_cb`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the current strong reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns a reference to the underlying payload (`vlc_ancillary_GetData`).
    pub fn data(&self) -> &(dyn Any + Send + Sync) {
        self.inner
            .data
            .as_deref()
            .expect("ancillary payload is only removed during Drop")
    }

    /// Attempts to downcast the underlying payload to concrete type `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.data().downcast_ref::<T>()
    }

    /// Returns `true` if both handles point to the same underlying ancillary
    /// allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Functional wrapper matching `vlc_ancillary_CreateWithFreeCb`.
pub fn vlc_ancillary_create_with_free_cb<T, F>(
    data: T,
    id: VlcAncillaryId,
    free_cb: F,
) -> VlcAncillary
where
    T: Any + Send + Sync,
    F: FnOnce(T) + Send + Sync + 'static,
{
    VlcAncillary::with_free_cb(id, data, free_cb)
}

/// Functional wrapper matching `vlc_ancillary_Create`.
pub fn vlc_ancillary_create<T: Any + Send + Sync>(data: T, id: VlcAncillaryId) -> VlcAncillary {
    VlcAncillary::new(id, data)
}

/// Functional wrapper matching `vlc_ancillary_Release`.
pub fn vlc_ancillary_release(ancillary: VlcAncillary) {
    ancillary.release();
}

/// Functional wrapper matching `vlc_ancillary_Hold`.
pub fn vlc_ancillary_hold(ancillary: &VlcAncillary) -> VlcAncillary {
    ancillary.hold()
}

/// Functional wrapper matching `vlc_ancillary_GetData`.
pub fn vlc_ancillary_get_data(ancillary: &VlcAncillary) -> &(dyn Any + Send + Sync) {
    ancillary.data()
}

/// Collection of unique-by-ID [`VlcAncillary`] entries (`vlc_ancillary_array`).
#[derive(Debug, Clone, Default)]
pub struct VlcAncillaryArray {
    items: Vec<VlcAncillary>,
}

impl VlcAncillaryArray {
    /// Creates an empty ancillary array (`VLC_ANCILLARY_ARRAY_INITIALIZER`).
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Initializes or resets the ancillary array (`vlc_ancillary_array_Init`).
    pub fn init(&mut self) {
        self.items.clear();
    }

    /// Releases all held ancillaries and empties the array
    /// (`vlc_ancillary_array_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns the number of ancillaries currently stored.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if no ancillaries are stored.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns an iterator over stored ancillaries.
    pub fn iter(&self) -> std::slice::Iter<'_, VlcAncillary> {
        self.items.iter()
    }

    /// Returns a slice of all stored ancillaries.
    pub fn as_slice(&self) -> &[VlcAncillary] {
        &self.items
    }

    /// Copies all ancillaries from `src` into `self`, preserving existing items.
    ///
    /// On [`VlcAncillaryId`] conflict, the entry from `src` takes precedence
    /// (`vlc_ancillary_array_Merge`).
    pub fn merge(&mut self, src: &VlcAncillaryArray) -> VlcResult<()> {
        if src.is_empty() {
            return Ok(());
        }
        for item in &src.items {
            self.insert(item.hold())?;
        }
        Ok(())
    }

    /// Moves or merges all ancillaries from `src` into `self`, leaving `src`
    /// empty (`vlc_ancillary_array_MergeAndClear`).
    ///
    /// Uses an O(1) swap fast path when `self` is empty.
    pub fn merge_and_clear(&mut self, src: &mut VlcAncillaryArray) -> VlcResult<()> {
        if self.items.is_empty() {
            std::mem::swap(&mut self.items, &mut src.items);
            return Ok(());
        }
        self.merge(src)?;
        src.clear();
        Ok(())
    }

    /// Inserts an ancillary into the array (`vlc_ancillary_array_Insert`).
    ///
    /// If an ancillary with the same [`VlcAncillaryId`] already exists, it is
    /// replaced in place so that the new ancillary takes precedence.
    pub fn insert(&mut self, ancillary: VlcAncillary) -> VlcResult<()> {
        let id = ancillary.id();
        if let Some(slot) = self.items.iter_mut().find(|existing| existing.id() == id) {
            *slot = ancillary;
            return Ok(());
        }
        self.items.push(ancillary);
        Ok(())
    }

    /// Retrieves the ancillary matching `id`, if present
    /// (`vlc_ancillary_array_Get`).
    pub fn get(&self, id: VlcAncillaryId) -> Option<&VlcAncillary> {
        self.items.iter().find(|existing| existing.id() == id)
    }

    /// Retrieves and downcasts the payload for `id`, if present and of type `T`.
    pub fn get_data<T: Any>(&self, id: VlcAncillaryId) -> Option<&T> {
        self.get(id).and_then(VlcAncillary::downcast_ref::<T>)
    }
}

/// Functional wrapper matching `vlc_ancillary_array_Init`.
pub fn vlc_ancillary_array_init(array: &mut VlcAncillaryArray) {
    array.init();
}

/// Functional wrapper matching `vlc_ancillary_array_Clear`.
pub fn vlc_ancillary_array_clear(array: &mut VlcAncillaryArray) {
    array.clear();
}

/// Functional wrapper matching `vlc_ancillary_array_Merge`.
pub fn vlc_ancillary_array_merge(
    dst_array: &mut VlcAncillaryArray,
    src_array: &VlcAncillaryArray,
) -> VlcResult<()> {
    dst_array.merge(src_array)
}

/// Functional wrapper matching `vlc_ancillary_array_MergeAndClear`.
pub fn vlc_ancillary_array_merge_and_clear(
    dst_array: &mut VlcAncillaryArray,
    src_array: &mut VlcAncillaryArray,
) -> VlcResult<()> {
    dst_array.merge_and_clear(src_array)
}

/// Functional wrapper matching `vlc_ancillary_array_Insert`.
pub fn vlc_ancillary_array_insert(
    array: &mut VlcAncillaryArray,
    ancillary: VlcAncillary,
) -> VlcResult<()> {
    array.insert(ancillary)
}

/// Functional wrapper matching `vlc_ancillary_array_Get`.
pub fn vlc_ancillary_array_get(
    array: &VlcAncillaryArray,
    id: VlcAncillaryId,
) -> Option<&VlcAncillary> {
    array.get(id)
}

// ============================================================================
// Ancillary IDs and data payloads
// ============================================================================

/// Dolby Vision reshaping curve method (`enum vlc_dovi_reshape_method_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDoviReshapeMethod {
    #[default]
    Polynomial = 0,
    Mmr = 1,
}

impl TryFrom<u8> for VlcDoviReshapeMethod {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Polynomial),
            1 => Ok(Self::Mmr),
            other => Err(VlcError::InvalidArg(format!(
                "invalid Dolby Vision reshape method: {other}"
            ))),
        }
    }
}

/// Dolby Vision non-linear quantization method (`enum vlc_dovi_nlq_method_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDoviNlqMethod {
    #[default]
    None = -1,
    LinearDz = 0,
}

impl TryFrom<i32> for VlcDoviNlqMethod {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            -1 => Ok(Self::None),
            0 => Ok(Self::LinearDz),
            other => Err(VlcError::InvalidArg(format!(
                "invalid Dolby Vision NLQ method: {other}"
            ))),
        }
    }
}

/// Ancillary ID for Dolby Vision metadata (`VLC_ANCILLARY_ID_DOVI`).
pub const VLC_ANCILLARY_ID_DOVI: VlcAncillaryId = vlc_ancillary_id(b'D', b'o', b'V', b'i');

/// Dolby Vision reshaping curve parameters (`struct vlc_dovi_reshape_t`).
///
/// Field layout intentionally mirrors `AVDOVIReshapingCurve`.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
///
/// Field layout intentionally mirrors `AVDOVINLQParams`.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcDoviNlq {
    /// Bit depth of offset value.
    pub offset_depth: u8,
    pub offset: u16,
    pub hdr_in_max: u64,
    pub dz_slope: u64,
    pub dz_threshold: u64,
}

/// Dolby Vision metadata description (`vlc_video_dovi_metadata_t`).
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoDoviMetadata {
    // Common header fields
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub nlq_method_idc: VlcDoviNlqMethod,

    // Colorspace metadata
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    /// 12-bit PQ minimum luminance value.
    pub source_min_pq: u16,
    /// 12-bit PQ maximum luminance value.
    pub source_max_pq: u16,

    /// Reshaping curves per color component.
    pub curves: [VlcDoviReshape; 3],
    /// NLQ parameters per color component.
    pub nlq: [VlcDoviNlq; 3],
}

/// Ancillary ID for HDR10+ dynamic metadata (`VLC_ANCILLARY_ID_HDR10PLUS`).
pub const VLC_ANCILLARY_ID_HDR10PLUS: VlcAncillaryId = vlc_ancillary_id(b'H', b'D', b'R', b'+');

/// Maximum number of HDR10+ histogram bins.
pub const VLC_HDR_DYNAMIC_MAX_HISTOGRAM: usize = 15;

/// Maximum number of HDR10+ Bezier curve anchors.
pub const VLC_HDR_DYNAMIC_MAX_BEZIER_ANCHORS: usize = 15;

/// Single luminance distribution histogram entry in [`VlcVideoHdrDynamicMetadata`].
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcVideoHdrHistogram {
    /// Percentage in range `[1, 100]`.
    pub percentage: u8,
    /// Percentile luminance in linearized range `[0, 1]`.
    pub percentile: f32,
}

/// HDR10+ Dynamic metadata based on ATSC A/341 Amendment 2094-40
/// (`vlc_video_hdr_dynamic_metadata_t`).
///
/// Similar to SMPTE ST2094-40:2016, omitting mastering/target display actual
/// peak luminance LUTs, rectangular boundaries, ellipse coefficients, and
/// multiple processing windows.
#[repr(C)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoHdrDynamicMetadata {
    /// ITU-T T.35 Annex A country code.
    pub country_code: u8,
    pub application_version: u8,
    /// Targeted display peak luminance in cd/m².
    pub targeted_luminance: f32,

    // Parameters for the first processing window (encompassing the frame)
    /// Maximum RGB component values in linearized range `[0, 1]`.
    pub maxscl: [f32; 3],
    /// Average maxRGB in linearized range `[0, 1]`.
    pub average_maxrgb: f32,
    /// Number of populated histogram entries, in range `[0, 15]`.
    pub num_histogram: u8,
    pub histogram: [VlcVideoHdrHistogram; VLC_HDR_DYNAMIC_MAX_HISTOGRAM],
    /// Fraction of bright pixels in range `[0, 1]`.
    pub fraction_bright_pixels: f32,
    pub tone_mapping_flag: u8,
    /// Knee point X in OOTF range `[0, 1]`.
    pub knee_point_x: f32,
    /// Knee point Y in OOTF range `[0, 1]`.
    pub knee_point_y: f32,
    /// Number of populated Bezier anchors, in range `[1, 15]`.
    pub num_bezier_anchors: u8,
    /// Bezier curve anchors in range `[0, 1]`.
    pub bezier_curve_anchors: [f32; VLC_HDR_DYNAMIC_MAX_BEZIER_ANCHORS],
}

impl VlcVideoHdrDynamicMetadata {
    /// Returns the active slice of [`Self::histogram`] clamped to
    /// [`VLC_HDR_DYNAMIC_MAX_HISTOGRAM`].
    pub fn histogram_entries(&self) -> &[VlcVideoHdrHistogram] {
        let count = usize::from(self.num_histogram).min(VLC_HDR_DYNAMIC_MAX_HISTOGRAM);
        &self.histogram[..count]
    }

    /// Returns the active slice of [`Self::bezier_curve_anchors`] clamped to
    /// [`VLC_HDR_DYNAMIC_MAX_BEZIER_ANCHORS`].
    pub fn bezier_anchors(&self) -> &[f32] {
        let count = usize::from(self.num_bezier_anchors).min(VLC_HDR_DYNAMIC_MAX_BEZIER_ANCHORS);
        &self.bezier_curve_anchors[..count]
    }
}

/// Ancillary ID for embedded ICC color profiles (`VLC_ANCILLARY_ID_ICC`).
pub const VLC_ANCILLARY_ID_ICC: VlcAncillaryId = vlc_ancillary_id(b'i', b'C', b'C', b'P');

/// Embedded ICC profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcIccProfile {
    /// Binary profile data (see ICC.1:2022 or later).
    pub data: Vec<u8>,
}

impl VlcIccProfile {
    /// Creates an embedded ICC profile from raw bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Returns the byte length of the ICC profile (`size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns the raw profile bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Ancillary ID for VPx alpha plane data (`VLC_ANCILLARY_ID_VPX_ALPHA`).
pub const VLC_ANCILLARY_ID_VPX_ALPHA: VlcAncillaryId = vlc_ancillary_id(b'v', b'p', b'x', b'A');

/// VPx alpha channel payload (`vlc_vpx_alpha_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVpxAlpha {
    pub data: Vec<u8>,
}

impl VlcVpxAlpha {
    /// Creates a VPx alpha payload from raw bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Returns the byte length of the VPx alpha payload (`size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns the raw alpha bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn ancillary_ids_match_fourcc_constants() {
        assert_eq!(VLC_ANCILLARY_ID_DOVI, VlcFourcc::from_bytes(*b"DoVi"));
        assert_eq!(VLC_ANCILLARY_ID_HDR10PLUS, VlcFourcc::from_bytes(*b"HDR+"));
        assert_eq!(VLC_ANCILLARY_ID_ICC, VlcFourcc::from_bytes(*b"iCCP"));
        assert_eq!(VLC_ANCILLARY_ID_VPX_ALPHA, VlcFourcc::from_bytes(*b"vpxA"));
        assert_eq!(
            vlc_ancillary_id(b't', b'e', b's', b't'),
            VlcFourcc::from_bytes(*b"test")
        );
    }

    #[test]
    fn ancillary_refcount_hold_release_and_free_cb() {
        let freed_sum = Arc::new(AtomicUsize::new(0));
        let freed_sum_cb = Arc::clone(&freed_sum);

        let id = vlc_ancillary_id(b'U', b'S', b'E', b'R');
        let a1 = vlc_ancillary_create_with_free_cb(42usize, id, move |val| {
            freed_sum_cb.fetch_add(val, Ordering::SeqCst);
        });
        assert_eq!(a1.id(), id);
        assert_eq!(a1.strong_count(), 1);
        assert_eq!(a1.downcast_ref::<usize>(), Some(&42));
        assert_eq!(vlc_ancillary_get_data(&a1).downcast_ref::<usize>(), Some(&42));

        let a2 = vlc_ancillary_hold(&a1);
        assert!(a1.ptr_eq(&a2));
        assert_eq!(a1.strong_count(), 2);

        vlc_ancillary_release(a1);
        assert_eq!(freed_sum.load(Ordering::SeqCst), 0);
        assert_eq!(a2.strong_count(), 1);

        vlc_ancillary_release(a2);
        assert_eq!(freed_sum.load(Ordering::SeqCst), 42);
    }

    #[test]
    fn ancillary_array_insert_replace_and_get() {
        let mut arr = VlcAncillaryArray::new();
        vlc_ancillary_array_init(&mut arr);
        assert!(arr.is_empty());

        let id_a = vlc_ancillary_id(b'A', b'A', b'A', b'A');
        let id_b = vlc_ancillary_id(b'B', b'B', b'B', b'B');

        let first = vlc_ancillary_create("first".to_string(), id_a);
        let second = vlc_ancillary_create("second".to_string(), id_b);
        let replacement = vlc_ancillary_create("replaced".to_string(), id_a);

        vlc_ancillary_array_insert(&mut arr, first).unwrap();
        vlc_ancillary_array_insert(&mut arr, second).unwrap();
        assert_eq!(arr.len(), 2);

        vlc_ancillary_array_insert(&mut arr, replacement).unwrap();
        assert_eq!(arr.len(), 2);

        assert_eq!(
            vlc_ancillary_array_get(&arr, id_a).and_then(|a| a.downcast_ref::<String>()),
            Some(&"replaced".to_string())
        );
        assert_eq!(arr.get_data::<String>(id_b).map(String::as_str), Some("second"));

        vlc_ancillary_array_clear(&mut arr);
        assert!(arr.is_empty());
    }

    #[test]
    fn ancillary_array_merge_and_clear_semantics() {
        let id_1 = vlc_ancillary_id(b'0', b'0', b'0', b'1');
        let id_2 = vlc_ancillary_id(b'0', b'0', b'0', b'2');
        let id_3 = vlc_ancillary_id(b'0', b'0', b'0', b'3');

        // Fast path when dst is empty
        let mut dst_empty = VlcAncillaryArray::new();
        let mut src = VlcAncillaryArray::new();
        src.insert(VlcAncillary::new(id_1, 10i32)).unwrap();
        src.insert(VlcAncillary::new(id_2, 20i32)).unwrap();

        vlc_ancillary_array_merge_and_clear(&mut dst_empty, &mut src).unwrap();
        assert!(src.is_empty());
        assert_eq!(dst_empty.len(), 2);
        assert_eq!(dst_empty.get_data::<i32>(id_1), Some(&10));
        assert_eq!(dst_empty.get_data::<i32>(id_2), Some(&20));

        // Conflict path: src takes precedence over dst, non-conflicting preserved
        let mut src2 = VlcAncillaryArray::new();
        src2.insert(VlcAncillary::new(id_2, 200i32)).unwrap();
        src2.insert(VlcAncillary::new(id_3, 300i32)).unwrap();

        vlc_ancillary_array_merge_and_clear(&mut dst_empty, &mut src2).unwrap();
        assert!(src2.is_empty());
        assert_eq!(dst_empty.len(), 3);
        assert_eq!(dst_empty.get_data::<i32>(id_1), Some(&10));
        assert_eq!(dst_empty.get_data::<i32>(id_2), Some(&200));
        assert_eq!(dst_empty.get_data::<i32>(id_3), Some(&300));
    }

    #[test]
    fn dovi_hdr10plus_icc_vpx_metadata_structures() {
        assert_eq!(VlcDoviReshapeMethod::try_from(0), Ok(VlcDoviReshapeMethod::Polynomial));
        assert_eq!(VlcDoviReshapeMethod::try_from(1), Ok(VlcDoviReshapeMethod::Mmr));
        assert!(VlcDoviReshapeMethod::try_from(2).is_err());

        assert_eq!(VlcDoviNlqMethod::try_from(-1), Ok(VlcDoviNlqMethod::None));
        assert_eq!(VlcDoviNlqMethod::try_from(0), Ok(VlcDoviNlqMethod::LinearDz));
        assert!(VlcDoviNlqMethod::try_from(1).is_err());

        let dovi = VlcVideoDoviMetadata {
            coef_log2_denom: 13,
            bl_bit_depth: 10,
            el_bit_depth: 10,
            nlq_method_idc: VlcDoviNlqMethod::LinearDz,
            source_min_pq: 62,
            source_max_pq: 3696,
            ..Default::default()
        };
        assert_eq!(dovi.curves.len(), 3);
        assert_eq!(dovi.nlq.len(), 3);

        let mut hdr = VlcVideoHdrDynamicMetadata {
            country_code: 0xB5,
            application_version: 4,
            targeted_luminance: 400.0,
            num_histogram: 20, // deliberately exceeds 15 to verify clamping
            num_bezier_anchors: 2,
            ..Default::default()
        };
        hdr.bezier_curve_anchors[0] = 0.25;
        hdr.bezier_curve_anchors[1] = 0.75;
        assert_eq!(hdr.histogram_entries().len(), VLC_HDR_DYNAMIC_MAX_HISTOGRAM);
        assert_eq!(hdr.bezier_anchors(), &[0.25, 0.75]);

        let icc = VlcIccProfile::new(vec![0, 0, 2, 0]);
        assert_eq!(icc.size(), 4);
        assert_eq!(icc.as_bytes(), &[0, 0, 2, 0]);

        let vpx = VlcVpxAlpha::new(vec![0xFF, 0x80]);
        assert_eq!(vpx.size(), 2);
        assert_eq!(vpx.as_bytes(), &[0xFF, 0x80]);
    }
}
