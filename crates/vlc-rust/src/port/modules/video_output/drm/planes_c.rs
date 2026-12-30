//! Pure-Rust port of `videolan/vlc` `modules/video_output/drm/planes.c` (DRM planes).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/drm/planes.c`
//! - Copyright © 2022 Rémi Denis-Courmont
//! - Copyright © 2026 Alexandre Janniaux <ajanni@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Kernel ABI plane type value for overlay planes (`DRM_PLANE_TYPE_OVERLAY`).
pub const VLC_DRM_PLANE_TYPE_OVERLAY: u64 = 0;
/// Kernel ABI plane type value for primary planes (`DRM_PLANE_TYPE_PRIMARY`).
pub const VLC_DRM_PLANE_TYPE_PRIMARY: u64 = 1;
/// Kernel ABI plane type value for cursor planes (`DRM_PLANE_TYPE_CURSOR`).
pub const VLC_DRM_PLANE_TYPE_CURSOR: u64 = 2;

/// Kernel ABI object type identifier for DRM planes (`DRM_MODE_OBJECT_PLANE`).
pub const DRM_MODE_OBJECT_PLANE: u32 = 0xeeee_eeee;

/// Maximum number of CRTCs representable in the DRM `possible_crtcs` 32-bit bitmask.
pub const DRM_MAX_CRTCS: usize = 32;

/// Maximum length of a DRM property name in the kernel ABI (`DRM_PROP_NAME_LEN`).
pub const DRM_PROP_NAME_LEN: usize = 32;

/// Initial plane buffer capacity used by `vlc_drm_get_planes`.
const INITIAL_PLANE_CAPACITY: usize = 32;

/// Maximum retry iterations for `vlc_drm_get_planes` if the kernel plane count grows.
const MAX_PLANE_RESIZE_RETRIES: usize = 16;

/// DRM plane type enum matching the Linux kernel ABI.
#[repr(u64)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DrmPlaneType {
    Overlay = VLC_DRM_PLANE_TYPE_OVERLAY,
    Primary = VLC_DRM_PLANE_TYPE_PRIMARY,
    Cursor = VLC_DRM_PLANE_TYPE_CURSOR,
}

impl TryFrom<u64> for DrmPlaneType {
    type Error = VlcError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        match value {
            VLC_DRM_PLANE_TYPE_OVERLAY => Ok(Self::Overlay),
            VLC_DRM_PLANE_TYPE_PRIMARY => Ok(Self::Primary),
            VLC_DRM_PLANE_TYPE_CURSOR => Ok(Self::Cursor),
            other => Err(VlcError::InvalidArg(format!(
                "unknown DRM plane type: {other}"
            ))),
        }
    }
}

/// Response payload mirroring `struct drm_mode_card_res` (CRTC list subset).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DrmModeCardRes {
    pub crtcs: Vec<u32>,
    pub count_crtcs: u32,
}

/// Response payload mirroring `struct drm_mode_get_property`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DrmModeGetProperty {
    pub prop_id: u32,
    pub name: String,
}

/// Response payload mirroring `struct drm_mode_obj_get_properties`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DrmModeObjGetProperties {
    pub obj_id: u32,
    pub obj_type: u32,
    pub count_props: u32,
    pub prop_ids: Vec<u32>,
    pub prop_values: Vec<u64>,
}

/// Response payload mirroring `struct drm_mode_get_plane_res`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DrmModeGetPlaneRes {
    pub count_planes: u32,
    pub plane_ids: Vec<u32>,
}

/// Response payload mirroring `struct drm_mode_get_plane`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DrmModeGetPlane {
    pub plane_id: u32,
    pub possible_crtcs: u32,
    pub count_format_types: u32,
    pub format_types: Vec<u32>,
}

/// Safe abstraction over the DRM/KMS mode-setting ioctls consumed by `planes.c`.
pub trait DrmDevice {
    /// Mirrors `DRM_IOCTL_MODE_GETRESOURCES`.
    fn mode_get_resources(&self, max_crtcs: usize) -> VlcResult<DrmModeCardRes>;

    /// Mirrors `DRM_IOCTL_MODE_GETPROPERTY`.
    fn mode_get_property(&self, prop_id: u32) -> VlcResult<DrmModeGetProperty>;

    /// Mirrors `DRM_IOCTL_MODE_OBJ_GETPROPERTIES`.
    fn mode_obj_get_properties(
        &self,
        obj_id: u32,
        obj_type: u32,
        capacity: usize,
    ) -> VlcResult<DrmModeObjGetProperties>;

    /// Mirrors `DRM_IOCTL_MODE_GETPLANERESOURCES`.
    fn mode_get_plane_resources(&self, capacity: usize) -> VlcResult<DrmModeGetPlaneRes>;

    /// Mirrors `DRM_IOCTL_MODE_GETPLANE`.
    fn mode_get_plane(&self, plane_id: u32, format_capacity: usize) -> VlcResult<DrmModeGetPlane>;
}

/// Format conversion and chroma fallback resolver mirroring `vlc_drm_fourcc`,
/// `vlc_fourcc_drm`, and `vlc_fourcc_GetFallback`.
pub trait DrmFormatResolver {
    /// Converts a VLC FourCC to a DRM FourCC, or `0` (`DRM_FORMAT_INVALID`) if unknown.
    fn drm_fourcc(&self, vlc_fourcc: VlcFourcc) -> u32;

    /// Converts a DRM FourCC to a VLC FourCC, or `VlcFourcc(0)` if unknown.
    fn vlc_fourcc_drm(&self, drm_fourcc: u32) -> VlcFourcc;

    /// Returns decreasingly optimal fallback VLC chromas for `chroma`, or `None`.
    fn vlc_fourcc_get_fallback(&self, chroma: VlcFourcc) -> Option<Vec<VlcFourcc>>;
}

/// Finds the bit index (`0..32`) of a CRTC object ID.
///
/// Mirrors `vlc_drm_get_crtc_index` from `modules/video_output/drm/planes.c`.
pub fn vlc_drm_get_crtc_index(dev: &dyn DrmDevice, crtc_id: u32) -> VlcResult<usize> {
    let res = dev.mode_get_resources(DRM_MAX_CRTCS)?;
    let count = res.count_crtcs as usize;
    if count > DRM_MAX_CRTCS {
        // The API cannot deal with more than 32 CRTCs. Buggy driver?
        return Err(VlcError::Io(format!(
            "ENOBUFS: DRM reported {count} CRTCs, exceeding limit of {DRM_MAX_CRTCS}"
        )));
    }

    let limit = count.min(res.crtcs.len());
    for (i, &id) in res.crtcs[..limit].iter().enumerate() {
        if id == crtc_id {
            return Ok(i);
        }
    }

    Err(VlcError::NotFound(format!(
        "ENXIO: CRTC ID {crtc_id} not found"
    )))
}

fn vlc_drm_prop_match(dev: &dyn DrmDevice, pid: u32, name: &str) -> bool {
    match dev.mode_get_property(pid) {
        Ok(prop) => prop.name == name,
        Err(_) => false,
    }
}

fn vlc_drm_get_prop(dev: &dyn DrmDevice, oid: u32, tid: u32, name: &str) -> VlcResult<u64> {
    let counter = dev.mode_obj_get_properties(oid, tid, 0)?;
    let count = counter.count_props as usize;

    let props = dev.mode_obj_get_properties(oid, tid, count)?;
    if count < props.count_props as usize {
        // Properties should not be created asynchronously. If the object was
        // hot-unplugged and replaced with the same ID, fail safely.
        return Err(VlcError::Io(
            "ENOBUFS: DRM object property count increased concurrently".into(),
        ));
    }

    let limit = (props.count_props as usize)
        .min(props.prop_ids.len())
        .min(props.prop_values.len());

    // NOTE: if more than one property is needed, rethink this function.
    for i in 0..limit {
        if vlc_drm_prop_match(dev, props.prop_ids[i], name) {
            return Ok(props.prop_values[i]);
        }
    }

    Err(VlcError::NotFound(format!(
        "ENXIO: property '{name}' not found on DRM object {oid}"
    )))
}

fn vlc_drm_get_plane_prop(dev: &dyn DrmDevice, plane: u32, name: &str) -> VlcResult<u64> {
    vlc_drm_get_prop(dev, plane, DRM_MODE_OBJECT_PLANE, name)
}

fn vlc_drm_get_planes(dev: &dyn DrmDevice) -> VlcResult<Vec<u32>> {
    let mut count = INITIAL_PLANE_CAPACITY;

    for _ in 0..MAX_PLANE_RESIZE_RETRIES {
        let mut res = dev.mode_get_plane_resources(count)?;
        let actual = res.count_planes as usize;
        if count >= actual {
            res.plane_ids.truncate(actual);
            return Ok(res.plane_ids);
        }
        // Re-allocate the correct number of planes this time.
        count = actual;
    }

    Err(VlcError::Io(
        "ENOBUFS: DRM plane count failed to stabilize".into(),
    ))
}

/// Finds the primary plane of a CRTC given its bit index (`0..32`).
///
/// Returns `(plane_id, format_count)` on success.
/// Mirrors `vlc_drm_get_crtc_primary_plane` from `modules/video_output/drm/planes.c`.
pub fn vlc_drm_get_crtc_primary_plane(dev: &dyn DrmDevice, idx: u32) -> VlcResult<(u32, usize)> {
    if idx >= DRM_MAX_CRTCS as u32 {
        return Err(VlcError::InvalidArg(format!(
            "CRTC index {idx} out of range (must be < {DRM_MAX_CRTCS})"
        )));
    }

    let planes = vlc_drm_get_planes(dev)?;
    for plane_id in planes {
        if let Ok(plane) = dev.mode_get_plane(plane_id, 0) {
            if ((plane.possible_crtcs >> idx) & 1) != 0
                && vlc_drm_get_plane_prop(dev, plane_id, "type").ok()
                    == Some(VLC_DRM_PLANE_TYPE_PRIMARY)
            {
                return Ok((plane_id, plane.count_format_types as usize));
            }
        }
    }

    Err(VlcError::NotFound(format!(
        "ENXIO: no primary plane found for CRTC index {idx}"
    )))
}

/// Finds a matching DRM format code in `drm_fourccs` for `vlc_fourcc`, or `0` if none matches.
///
/// Performs a direct match for `vlc_drm_fourcc(vlc_fourcc)` first, then falls back
/// to checking `vlc_fourcc_drm(drm_fourcc) == vlc_fourcc` across `drm_fourccs`.
/// Mirrors `vlc_drm_find_format` from `modules/video_output/drm/planes.c`.
pub fn vlc_drm_find_format(
    vlc_fourcc: VlcFourcc,
    drm_fourccs: &[u32],
    resolver: &dyn DrmFormatResolver,
) -> u32 {
    if vlc_fourcc.0 == 0 {
        return 0;
    }

    let drm_fourcc = resolver.drm_fourcc(vlc_fourcc);
    if drm_fourcc != 0 {
        // Linear search for YUV(A) and RGBA formats.
        for &candidate in drm_fourccs {
            if candidate == drm_fourcc {
                return drm_fourcc;
            }
        }
    }

    // Quadratic search for RGB formats.
    for &candidate in drm_fourccs {
        if resolver.vlc_fourcc_drm(candidate) == vlc_fourcc {
            return candidate;
        }
    }

    0
}

/// Finds the best matching DRM pixel format supported by `plane_id` for `chroma`.
///
/// Checks for an exact match first, then walks the fallback list from
/// `resolver.vlc_fourcc_get_fallback(chroma)`.
/// Mirrors `vlc_drm_find_best_format` from `modules/video_output/drm/planes.c`.
pub fn vlc_drm_find_best_format(
    dev: &dyn DrmDevice,
    plane_id: u32,
    nfmt: usize,
    chroma: VlcFourcc,
    resolver: &dyn DrmFormatResolver,
) -> VlcResult<u32> {
    let plane = dev.mode_get_plane(plane_id, nfmt)?;
    let count = nfmt
        .min(plane.count_format_types as usize)
        .min(plane.format_types.len());
    let fmts = &plane.format_types[..count];

    // Look for an exact match first.
    let exact = vlc_drm_find_format(chroma, fmts, resolver);
    if exact != 0 {
        return Ok(exact);
    }

    // Fallback to decreasingly optimal formats.
    if let Some(list) = resolver.vlc_fourcc_get_fallback(chroma) {
        for fallback in list {
            if fallback.0 == 0 {
                break;
            }
            let matched = vlc_drm_find_format(fallback, fmts, resolver);
            if matched != 0 {
                return Ok(matched);
            }
        }
    }

    Err(VlcError::Unsupported(format!(
        "ENOTSUP: no compatible DRM format for chroma {chroma}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockPlane {
        possible_crtcs: u32,
        formats: Vec<u32>,
        props: Vec<(u32, u64)>,
    }

    #[derive(Default)]
    struct MockDrmDevice {
        crtcs: Vec<u32>,
        reported_crtc_count: Option<u32>,
        prop_names: HashMap<u32, String>,
        planes: HashMap<u32, MockPlane>,
        plane_order: Vec<u32>,
        grow_props_on_second_call: bool,
        obj_prop_calls: Cell<usize>,
    }

    impl DrmDevice for MockDrmDevice {
        fn mode_get_resources(&self, max_crtcs: usize) -> VlcResult<DrmModeCardRes> {
            let count_crtcs = self.reported_crtc_count.unwrap_or(self.crtcs.len() as u32);
            let copied = self.crtcs.iter().copied().take(max_crtcs).collect();
            Ok(DrmModeCardRes {
                crtcs: copied,
                count_crtcs,
            })
        }

        fn mode_get_property(&self, prop_id: u32) -> VlcResult<DrmModeGetProperty> {
            self.prop_names
                .get(&prop_id)
                .map(|name| DrmModeGetProperty {
                    prop_id,
                    name: name.clone(),
                })
                .ok_or_else(|| VlcError::NotFound(format!("missing prop {prop_id}")))
        }

        fn mode_obj_get_properties(
            &self,
            obj_id: u32,
            obj_type: u32,
            capacity: usize,
        ) -> VlcResult<DrmModeObjGetProperties> {
            if obj_type != DRM_MODE_OBJECT_PLANE {
                return Err(VlcError::InvalidArg("unsupported object type".into()));
            }
            let plane = self
                .planes
                .get(&obj_id)
                .ok_or_else(|| VlcError::NotFound(format!("missing plane {obj_id}")))?;

            let calls = self.obj_prop_calls.get();
            self.obj_prop_calls.set(calls + 1);

            let reported = if self.grow_props_on_second_call && capacity > 0 {
                plane.props.len() as u32 + 1
            } else {
                plane.props.len() as u32
            };

            let taken = plane.props.len().min(capacity);
            let prop_ids = plane.props[..taken].iter().map(|p| p.0).collect();
            let prop_values = plane.props[..taken].iter().map(|p| p.1).collect();

            Ok(DrmModeObjGetProperties {
                obj_id,
                obj_type,
                count_props: reported,
                prop_ids,
                prop_values,
            })
        }

        fn mode_get_plane_resources(&self, capacity: usize) -> VlcResult<DrmModeGetPlaneRes> {
            let count_planes = self.plane_order.len() as u32;
            let taken = self.plane_order.len().min(capacity);
            Ok(DrmModeGetPlaneRes {
                count_planes,
                plane_ids: self.plane_order[..taken].to_vec(),
            })
        }

        fn mode_get_plane(
            &self,
            plane_id: u32,
            format_capacity: usize,
        ) -> VlcResult<DrmModeGetPlane> {
            let plane = self
                .planes
                .get(&plane_id)
                .ok_or_else(|| VlcError::NotFound(format!("missing plane {plane_id}")))?;
            let taken = plane.formats.len().min(format_capacity);
            Ok(DrmModeGetPlane {
                plane_id,
                possible_crtcs: plane.possible_crtcs,
                count_format_types: plane.formats.len() as u32,
                format_types: plane.formats[..taken].to_vec(),
            })
        }
    }

    struct TestFormatResolver;

    impl DrmFormatResolver for TestFormatResolver {
        fn drm_fourcc(&self, vlc_fourcc: VlcFourcc) -> u32 {
            let i420 = VlcFourcc::from_bytes(*b"I420");
            let nv12 = VlcFourcc::from_bytes(*b"NV12");
            let bgra = VlcFourcc::from_bytes(*b"BGRA");
            if vlc_fourcc == i420 {
                u32::from_le_bytes(*b"YU12")
            } else if vlc_fourcc == nv12 {
                u32::from_le_bytes(*b"NV12")
            } else if vlc_fourcc == bgra {
                u32::from_le_bytes(*b"AR24")
            } else {
                0
            }
        }

        fn vlc_fourcc_drm(&self, drm_fourcc: u32) -> VlcFourcc {
            if drm_fourcc == u32::from_le_bytes(*b"XR24") {
                VlcFourcc::from_bytes(*b"RV32")
            } else if drm_fourcc == u32::from_le_bytes(*b"AR24") {
                VlcFourcc::from_bytes(*b"BGRA")
            } else {
                VlcFourcc(0)
            }
        }

        fn vlc_fourcc_get_fallback(&self, chroma: VlcFourcc) -> Option<Vec<VlcFourcc>> {
            if chroma == VlcFourcc::from_bytes(*b"I420") {
                Some(vec![
                    VlcFourcc::from_bytes(*b"YV12"),
                    VlcFourcc::from_bytes(*b"NV12"),
                    VlcFourcc::from_bytes(*b"RV32"),
                ])
            } else {
                None
            }
        }
    }

    #[test]
    fn plane_type_abi_constants_and_conversion() {
        assert_eq!(VLC_DRM_PLANE_TYPE_OVERLAY, 0);
        assert_eq!(VLC_DRM_PLANE_TYPE_PRIMARY, 1);
        assert_eq!(VLC_DRM_PLANE_TYPE_CURSOR, 2);
        assert_eq!(DrmPlaneType::try_from(0), Ok(DrmPlaneType::Overlay));
        assert_eq!(DrmPlaneType::try_from(1), Ok(DrmPlaneType::Primary));
        assert_eq!(DrmPlaneType::try_from(2), Ok(DrmPlaneType::Cursor));
        assert!(matches!(
            DrmPlaneType::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn crtc_index_lookup_and_overflow_guard() {
        let mut dev = MockDrmDevice {
            crtcs: vec![31, 42, 55],
            ..Default::default()
        };

        assert_eq!(vlc_drm_get_crtc_index(&dev, 31), Ok(0));
        assert_eq!(vlc_drm_get_crtc_index(&dev, 55), Ok(2));
        assert!(matches!(
            vlc_drm_get_crtc_index(&dev, 999),
            Err(VlcError::NotFound(_))
        ));

        dev.reported_crtc_count = Some(33);
        assert!(matches!(
            vlc_drm_get_crtc_index(&dev, 31),
            Err(VlcError::Io(_))
        ));
    }

    #[test]
    fn get_crtc_primary_plane_resizes_plane_list_and_checks_type() {
        let mut dev = MockDrmDevice::default();
        dev.prop_names.insert(1, "zpos".into());
        dev.prop_names.insert(2, "type".into());

        // Populate 35 planes to force vlc_drm_get_planes to re-allocate beyond 32.
        for id in 100..135 {
            dev.plane_order.push(id);
            let (possible_crtcs, plane_type, formats) = match id {
                100 => (0b0010, VLC_DRM_PLANE_TYPE_OVERLAY, vec![1, 2]),
                101 => (0b0010, VLC_DRM_PLANE_TYPE_CURSOR, vec![1]),
                133 => (0b0001, VLC_DRM_PLANE_TYPE_PRIMARY, vec![10, 20]),
                134 => (0b0010, VLC_DRM_PLANE_TYPE_PRIMARY, vec![10, 20, 30, 40]),
                _ => (0b0000, VLC_DRM_PLANE_TYPE_OVERLAY, vec![]),
            };
            dev.planes.insert(
                id,
                MockPlane {
                    possible_crtcs,
                    formats,
                    props: vec![(1, 0), (2, plane_type)],
                },
            );
        }

        // CRTC index 1 matches overlay 100, cursor 101, and primary 134 (4 formats).
        assert_eq!(vlc_drm_get_crtc_primary_plane(&dev, 1), Ok((134, 4)));
        // CRTC index 2 has no primary plane.
        assert!(matches!(
            vlc_drm_get_crtc_primary_plane(&dev, 2),
            Err(VlcError::NotFound(_))
        ));
        // CRTC index >= 32 is rejected.
        assert!(matches!(
            vlc_drm_get_crtc_primary_plane(&dev, 32),
            Err(VlcError::InvalidArg(_))
        ));

        // Concurrent property growth triggers ENOBUFS safety failure in vlc_drm_get_prop.
        dev.grow_props_on_second_call = true;
        assert!(matches!(
            vlc_drm_get_plane_prop(&dev, 134, "type"),
            Err(VlcError::Io(_))
        ));
    }

    #[test]
    fn find_format_and_best_format_exact_reverse_and_fallback() {
        let resolver = TestFormatResolver;
        let xr24 = u32::from_le_bytes(*b"XR24");
        let nv12 = u32::from_le_bytes(*b"NV12");
        let yu12 = u32::from_le_bytes(*b"YU12");

        // Reverse lookup when drm_fourcc returns 0 (e.g. RV32 -> XR24).
        assert_eq!(
            vlc_drm_find_format(VlcFourcc::from_bytes(*b"RV32"), &[nv12, xr24], &resolver),
            xr24
        );
        // Zero FourCC returns 0 safely.
        assert_eq!(vlc_drm_find_format(VlcFourcc(0), &[xr24], &resolver), 0);

        let mut dev = MockDrmDevice::default();
        dev.plane_order.push(10);
        dev.planes.insert(
            10,
            MockPlane {
                possible_crtcs: 1,
                formats: vec![xr24, nv12, yu12],
                props: vec![],
            },
        );

        // Exact match takes precedence over fallback.
        let best_exact = vlc_drm_find_best_format(
            &dev,
            10,
            3,
            VlcFourcc::from_bytes(*b"I420"),
            &resolver,
        );
        assert_eq!(best_exact, Ok(yu12));

        // With only XR24 and NV12 available, I420 falls back to NV12 before RV32.
        dev.planes.get_mut(&10).unwrap().formats = vec![xr24, nv12];
        let best_fallback = vlc_drm_find_best_format(
            &dev,
            10,
            2,
            VlcFourcc::from_bytes(*b"I420"),
            &resolver,
        );
        assert_eq!(best_fallback, Ok(nv12));

        // Unsupported chroma with no matching fallback returns Unsupported.
        let unsupported = vlc_drm_find_best_format(
            &dev,
            10,
            2,
            VlcFourcc::from_bytes(*b"RGBA"),
            &resolver,
        );
        assert!(matches!(unsupported, Err(VlcError::Unsupported(_))));
    }
}
