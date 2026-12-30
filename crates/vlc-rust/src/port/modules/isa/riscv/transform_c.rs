//! Pure-Rust port of `videolan/vlc` `modules/isa/riscv/transform.c`
//! (RISC-V V video transforms, originally Copyright (C) 2022 Rémi Denis-Courmont).
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream VLC module provenance.

use crate::prelude::*;
use std::ops::Range;

/// Maximum pixel-size order supported by `PlaneTransforms` (`8 << 3 == 64` bits).
pub const PLANE_TRANSFORM_MAX_ORDER: usize = 3;

/// VLC capability string registered by `modules/isa/riscv/transform.c`.
pub const MODULE_CAPABILITY: &str = "video transform";

/// Human-readable module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "RISC-V V optimisation for video transform";

/// Subcategory matching `SUBCAT_VIDEO_VFILTER`.
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// CPU function probe priority passed to `set_cpu_funcs("video transform", Probe, 10)`.
pub const RISC_V_TRANSFORM_PRIORITY: i32 = 10;

/// Safe Rust equivalent of `plane_transform_cb` from `modules/video_chroma/orient.h`:
/// `(out, out_stride, in, in_stride, width, height) -> VlcResult<()>`.
pub type PlaneTransformCb = fn(&mut [u8], isize, &[u8], isize, i32, i32) -> VlcResult<()>;

/// Dispatch table mirroring `struct plane_transforms` from `modules/video_chroma/orient.h`.
///
/// Array indices `0..=3` correspond to pixel element sizes of `1`, `2`, `4`, and `8` bytes
/// (`8`, `16`, `32`, and `64` bits per pixel).
#[derive(Debug, Clone, Copy, Default)]
pub struct PlaneTransforms {
    pub hflip: [Option<PlaneTransformCb>; PLANE_TRANSFORM_MAX_ORDER + 1],
    pub transpose: [Option<PlaneTransformCb>; PLANE_TRANSFORM_MAX_ORDER + 1],
}

impl PlaneTransforms {
    /// Creates an empty transform dispatch table.
    pub const fn new() -> Self {
        Self {
            hflip: [None; PLANE_TRANSFORM_MAX_ORDER + 1],
            transpose: [None; PLANE_TRANSFORM_MAX_ORDER + 1],
        }
    }

    /// Returns the horizontal-flip callback for `order` (`0..=3`), if registered.
    pub const fn hflip_for_order(&self, order: usize) -> Option<PlaneTransformCb> {
        if order <= PLANE_TRANSFORM_MAX_ORDER {
            self.hflip[order]
        } else {
            None
        }
    }

    /// Returns the transpose callback for `order` (`0..=3`), if registered.
    pub const fn transpose_for_order(&self, order: usize) -> Option<PlaneTransformCb> {
        if order <= PLANE_TRANSFORM_MAX_ORDER {
            self.transpose[order]
        } else {
            None
        }
    }
}

/// Static module descriptor mirroring the `vlc_module_begin()` block in `transform.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct RiscvTransformModuleDescriptor {
    pub subcategory: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
}

/// Returns the static module descriptor for `modules/isa/riscv/transform.c`.
pub const fn module_descriptor() -> RiscvTransformModuleDescriptor {
    RiscvTransformModuleDescriptor {
        subcategory: MODULE_SUBCATEGORY,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        priority: RISC_V_TRANSFORM_PRIORITY,
    }
}

/// Pure-Rust counterpart of `vlc_CPU_RV_V()`.
///
/// Evaluates to `true` when compiled for a RISC-V target with the `v` vector extension
/// enabled, and `false` on non-RISC-V hosts.
pub const fn vlc_cpu_rv_v() -> bool {
    #[cfg(any(target_arch = "riscv64", target_arch = "riscv32"))]
    {
        cfg!(target_feature = "v")
    }
    #[cfg(not(any(target_arch = "riscv64", target_arch = "riscv32")))]
    {
        false
    }
}

/// Populates `transforms` if `vlc_cpu_rv_v()` reports RISC-V V availability,
/// mirroring `static void Probe(void *data)` in `transform.c`.
pub fn probe(transforms: &mut PlaneTransforms) {
    probe_with_rvv(transforms, vlc_cpu_rv_v());
}

/// Populates `transforms` with the 8/16/32/64-bit `hflip` and `transpose` handlers
/// when `has_rvv` is `true`, leaving `transforms` untouched when `false`.
pub fn probe_with_rvv(transforms: &mut PlaneTransforms, has_rvv: bool) {
    if has_rvv {
        transforms.hflip[0] = Some(rvv_hflip_8);
        transforms.hflip[1] = Some(rvv_hflip_16);
        transforms.hflip[2] = Some(rvv_hflip_32);
        transforms.hflip[3] = Some(rvv_hflip_64);
        transforms.transpose[0] = Some(rvv_transpose_8);
        transforms.transpose[1] = Some(rvv_transpose_16);
        transforms.transpose[2] = Some(rvv_transpose_32);
        transforms.transpose[3] = Some(rvv_transpose_64);
    }
}

/// Horizontally flips an 8-bit-per-pixel plane (`order = 0`).
pub fn rvv_hflip_8(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    hflip_plane::<1>(out, out_stride, inp, in_stride, width, height)
}

/// Horizontally flips a 16-bit-per-pixel plane (`order = 1`).
pub fn rvv_hflip_16(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    hflip_plane::<2>(out, out_stride, inp, in_stride, width, height)
}

/// Horizontally flips a 32-bit-per-pixel plane (`order = 2`).
pub fn rvv_hflip_32(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    hflip_plane::<4>(out, out_stride, inp, in_stride, width, height)
}

/// Horizontally flips a 64-bit-per-pixel plane (`order = 3`).
pub fn rvv_hflip_64(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    hflip_plane::<8>(out, out_stride, inp, in_stride, width, height)
}

/// Transposes an 8-bit-per-pixel plane (`order = 0`).
///
/// `width` and `height` are the input dimensions (`out` receives `height` columns by `width` rows).
pub fn rvv_transpose_8(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    transpose_plane::<1>(out, out_stride, inp, in_stride, width, height)
}

/// Transposes a 16-bit-per-pixel plane (`order = 1`).
///
/// `width` and `height` are the input dimensions (`out` receives `height` columns by `width` rows).
pub fn rvv_transpose_16(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    transpose_plane::<2>(out, out_stride, inp, in_stride, width, height)
}

/// Transposes a 32-bit-per-pixel plane (`order = 2`).
///
/// `width` and `height` are the input dimensions (`out` receives `height` columns by `width` rows).
pub fn rvv_transpose_32(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    transpose_plane::<4>(out, out_stride, inp, in_stride, width, height)
}

/// Transposes a 64-bit-per-pixel plane (`order = 3`).
///
/// `width` and `height` are the input dimensions (`out` receives `height` columns by `width` rows).
pub fn rvv_transpose_64(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    transpose_plane::<8>(out, out_stride, inp, in_stride, width, height)
}

fn validate_dims(width: i32, height: i32) -> VlcResult<(usize, usize)> {
    if width < 0 || height < 0 {
        return Err(VlcError::InvalidArg(format!(
            "plane dimensions must be non-negative (got {width}x{height})"
        )));
    }
    Ok((width as usize, height as usize))
}

fn checked_row_range(
    row: usize,
    stride: isize,
    row_bytes: usize,
    buf_len: usize,
    label: &str,
) -> VlcResult<Range<usize>> {
    let row_isize = isize::try_from(row)
        .map_err(|_| VlcError::InvalidArg(format!("{label} row index overflow")))?;
    let offset_isize = row_isize
        .checked_mul(stride)
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} stride offset overflow")))?;
    if offset_isize < 0 {
        return Err(VlcError::InvalidArg(format!(
            "{label} negative row offset ({offset_isize}) out of bounds"
        )));
    }
    let start = offset_isize as usize;
    let end = start
        .checked_add(row_bytes)
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} row end overflow")))?;
    if end > buf_len {
        return Err(VlcError::InvalidArg(format!(
            "{label} buffer too small: need {end} bytes, got {buf_len}"
        )));
    }
    Ok(start..end)
}

fn hflip_plane<const ELEM_BYTES: usize>(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    let (w, h) = validate_dims(width, height)?;
    if w == 0 || h == 0 {
        return Ok(());
    }
    let row_bytes = w
        .checked_mul(ELEM_BYTES)
        .ok_or_else(|| VlcError::InvalidArg("row byte count overflow".to_string()))?;

    // Pre-validate every row range before mutating `out`.
    for y in 0..h {
        checked_row_range(y, in_stride, row_bytes, inp.len(), "input")?;
        checked_row_range(y, out_stride, row_bytes, out.len(), "output")?;
    }

    for y in 0..h {
        let in_start = (y as isize * in_stride) as usize;
        let out_start = (y as isize * out_stride) as usize;
        let src_row = &inp[in_start..in_start + row_bytes];
        let dst_row = &mut out[out_start..out_start + row_bytes];

        for (dst, src) in dst_row
            .chunks_exact_mut(ELEM_BYTES)
            .zip(src_row.chunks_exact(ELEM_BYTES).rev())
        {
            dst.copy_from_slice(src);
        }
    }

    Ok(())
}

fn transpose_plane<const ELEM_BYTES: usize>(
    out: &mut [u8],
    out_stride: isize,
    inp: &[u8],
    in_stride: isize,
    width: i32,
    height: i32,
) -> VlcResult<()> {
    let (w, h) = validate_dims(width, height)?;
    if w == 0 || h == 0 {
        return Ok(());
    }
    let in_row_bytes = w
        .checked_mul(ELEM_BYTES)
        .ok_or_else(|| VlcError::InvalidArg("input row byte count overflow".to_string()))?;
    let out_row_bytes = h
        .checked_mul(ELEM_BYTES)
        .ok_or_else(|| VlcError::InvalidArg("output row byte count overflow".to_string()))?;

    // Pre-validate all input and output row ranges before mutating `out`.
    for y in 0..h {
        checked_row_range(y, in_stride, in_row_bytes, inp.len(), "input")?;
    }
    for x in 0..w {
        checked_row_range(x, out_stride, out_row_bytes, out.len(), "output")?;
    }

    for y in 0..h {
        let in_start = (y as isize * in_stride) as usize;
        let dst_col_off = y * ELEM_BYTES;
        for x in 0..w {
            let out_start = (x as isize * out_stride) as usize;
            let src_off = in_start + x * ELEM_BYTES;
            let dst_off = out_start + dst_col_off;
            out[dst_off..dst_off + ELEM_BYTES].copy_from_slice(&inp[src_off..src_off + ELEM_BYTES]);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_populates_all_orders_only_when_rvv_enabled() {
        let mut t = PlaneTransforms::new();
        probe_with_rvv(&mut t, false);
        assert!(t.hflip.iter().all(|cb| cb.is_none()));
        assert!(t.transpose.iter().all(|cb| cb.is_none()));

        probe_with_rvv(&mut t, true);
        assert!(t.hflip.iter().all(|cb| cb.is_some()));
        assert!(t.transpose.iter().all(|cb| cb.is_some()));

        let desc = module_descriptor();
        assert_eq!(desc.capability, "video transform");
        assert_eq!(desc.priority, 10);
    }

    #[test]
    fn hflip_8_and_32_with_stride_padding() {
        // 3x2 8-bit plane with padded input stride 4 and output stride 5.
        let inp_8 = [
            1, 2, 3, 0xFF, // row 0
            4, 5, 6, 0xEE, // row 1
        ];
        let mut out_8 = [0u8; 10];
        rvv_hflip_8(&mut out_8, 5, &inp_8, 4, 3, 2).unwrap();
        assert_eq!(&out_8[0..3], &[3, 2, 1]);
        assert_eq!(&out_8[5..8], &[6, 5, 4]);

        // 2x2 32-bit pixels (4 bytes each).
        let inp_32: [u8; 16] = [
            10, 11, 12, 13, 20, 21, 22, 23, // row 0: [P0, P1]
            30, 31, 32, 33, 40, 41, 42, 43, // row 1: [P2, P3]
        ];
        let mut out_32 = [0u8; 16];
        rvv_hflip_32(&mut out_32, 8, &inp_32, 8, 2, 2).unwrap();
        assert_eq!(
            out_32,
            [
                20, 21, 22, 23, 10, 11, 12, 13, // [P1, P0]
                40, 41, 42, 43, 30, 31, 32, 33, // [P3, P2]
            ]
        );
    }

    #[test]
    fn transpose_16_and_64_rectangular() {
        // 3x2 16-bit plane -> 2x3 transposed plane.
        let inp_16: [u8; 12] = [
            1, 10, 2, 20, 3, 30, // row 0
            4, 40, 5, 50, 6, 60, // row 1
        ];
        let mut out_16 = [0u8; 12];
        rvv_transpose_16(&mut out_16, 4, &inp_16, 6, 3, 2).unwrap();
        assert_eq!(
            out_16,
            [
                1, 10, 4, 40, // col 0 -> row 0
                2, 20, 5, 50, // col 1 -> row 1
                3, 30, 6, 60, // col 2 -> row 2
            ]
        );

        // 2x1 64-bit plane -> 1x2 transposed plane.
        let inp_64: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut out_64 = [0u8; 16];
        rvv_transpose_64(&mut out_64, 8, &inp_64, 16, 2, 1).unwrap();
        assert_eq!(out_64, inp_64);
    }

    #[test]
    fn validation_rejects_invalid_dimensions_and_short_buffers() {
        let inp = [1u8; 8];
        let mut out = [0u8; 8];
        assert!(matches!(
            rvv_hflip_8(&mut out, 4, &inp, 4, -1, 2),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            rvv_transpose_32(&mut out, 8, &inp, 8, 2, 2),
            Err(VlcError::InvalidArg(_))
        ));
        // Zero-sized plane is a safe no-op.
        assert!(rvv_hflip_64(&mut out, 0, &inp, 0, 0, 2).is_ok());
    }
}
