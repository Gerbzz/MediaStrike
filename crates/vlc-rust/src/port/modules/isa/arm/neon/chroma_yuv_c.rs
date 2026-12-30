//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/neon/chroma_yuv.c`.
//!
//! Original C module:
//! - `chroma_yuv.c : ARM NEONv1 YUV 4:2:0 to YUV 4:2:2 chroma conversion for VLC`
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides chroma conversion probing (`ProbeChroma`), video converter filter
//! opening/dispatch (`Open`), and pure-Rust equivalents of the NEON semiplanar-to-planar
//! (`NV12`/`NV21`/`NV16`/`NV24` -> `I420`/`YV12`/`I422`/`I444`) and packed-to-planar
//! (`YUYV`/`UYVY`/`YVYU`/`VYUY` -> `I422`) conversion kernels.

use crate::prelude::*;

/// Module description string matching `set_description(N_(...))`.
pub const MODULE_DESCRIPTION: &str = "ARM NEON video chroma conversions";

/// Video converter callback priority matching `set_callback_video_converter(Open, 250)`.
pub const VIDEO_CONVERTER_PRIORITY: i32 = 250;

/// Chroma probe callback priority matching `set_callback_chroma_conv_probe(ProbeChroma)`.
pub const CHROMA_PROBE_PRIORITY: i32 = 100;

/// SIMD conversion cost factor passed to `vlc_chroma_conv_add*` (`0.75`).
pub const NEON_CHROMA_COST_FACTOR: f32 = 0.75;

/// Planar YUV 4:2:0 (`Y:U:V`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YUV 4:2:0 (`Y:V:U`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Planar YUV 4:2:2 (`Y:U:V`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// Planar YUV 4:4:4 (`Y:U:V`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

/// Semiplanar 2-plane Y/UV 4:2:0.
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Semiplanar 2-plane Y/VU 4:2:0.
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
/// Semiplanar 2-plane Y/UV 4:2:2.
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
/// Semiplanar 2-plane Y/UV 4:4:4.
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");

/// Packed YUV 4:2:2 (`Y:U:Y:V`, FourCC `'YUY2'`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
/// Packed YUV 4:2:2 (`U:Y:V:Y`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
/// Packed YUV 4:2:2 (`Y:V:Y:U`).
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
/// Packed YUV 4:2:2 (`V:Y:U:Y`).
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");

/// Packed chroma FourCCs defined by `PACKED_CHROMAS` in `chroma_yuv.c`.
pub const PACKED_CHROMAS: [VlcFourcc; 4] = [
    VLC_CODEC_YUYV,
    VLC_CODEC_UYVY,
    VLC_CODEC_YVYU,
    VLC_CODEC_VYUY,
];

/// Entry in a chroma conversion probe table (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    /// Cost factor (`0.75` for SIMD).
    pub cost_factor: f32,
    /// Input chroma FourCC.
    pub in_chroma: VlcFourcc,
    /// Output chroma FourCC.
    pub out_chroma: VlcFourcc,
}

/// Registers supported NEON chroma conversions in `vec` (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vlc_chroma_conv_add_in_outlist(
        vec,
        NEON_CHROMA_COST_FACTOR,
        VLC_CODEC_NV12,
        &[VLC_CODEC_I420, VLC_CODEC_YV12],
    );
    vlc_chroma_conv_add_in_outlist(
        vec,
        NEON_CHROMA_COST_FACTOR,
        VLC_CODEC_NV21,
        &[VLC_CODEC_I420, VLC_CODEC_YV12],
    );
    vlc_chroma_conv_add(
        vec,
        NEON_CHROMA_COST_FACTOR,
        VLC_CODEC_NV24,
        VLC_CODEC_I444,
        false,
    );
}

fn vlc_chroma_conv_add(
    vec: &mut Vec<ChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_chroma: VlcFourcc,
    twoway: bool,
) {
    vec.push(ChromaConvEntry {
        cost_factor,
        in_chroma,
        out_chroma,
    });
    if twoway {
        vec.push(ChromaConvEntry {
            cost_factor,
            in_chroma: out_chroma,
            out_chroma: in_chroma,
        });
    }
}

fn vlc_chroma_conv_add_in_outlist(
    vec: &mut Vec<ChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_list: &[VlcFourcc],
) {
    for &out_chroma in out_list {
        vec.push(ChromaConvEntry {
            cost_factor,
            in_chroma,
            out_chroma,
        });
    }
}

/// Returns whether ARM NEON is available on the current compile target (`vlc_CPU_ARM_NEON()`).
pub const fn vlc_cpu_arm_neon() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        true
    }
    #[cfg(all(target_arch = "arm", target_feature = "neon"))]
    {
        true
    }
    #[cfg(not(any(
        target_arch = "aarch64",
        all(target_arch = "arm", target_feature = "neon")
    )))]
    {
        false
    }
}

/// Video format parameters used by `filter_t` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }
}

/// Single picture plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl PicturePlane {
    /// Allocates a zeroed plane of `pitch * lines` bytes.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            lines,
        }
    }

    /// Creates a plane from an existing buffer and pitch/line metadata.
    pub fn from_vec(pixels: Vec<u8>, pitch: usize, lines: usize) -> VlcResult<Self> {
        let required = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} < {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            lines,
        })
    }
}

/// Picture buffer with up to 3 Y/U/V planes (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    /// Plane 0 (`Y_PLANE`, or packed `YUV` plane).
    pub y: PicturePlane,
    /// Plane 1 (`U_PLANE`, or interleaved `UV`/`VU` plane for semiplanar).
    pub u: PicturePlane,
    /// Plane 2 (`V_PLANE`, unused for packed and semiplanar formats).
    pub v: PicturePlane,
}

impl Picture {
    /// Creates a picture from explicit Y, U, and V planes.
    pub fn new(y: PicturePlane, u: PicturePlane, v: PicturePlane) -> Self {
        Self { y, u, v }
    }

    /// Allocates a picture with a single packed plane (`YUYV`/`UYVY`/`YVYU`/`VYUY`).
    pub fn new_packed(pitch: usize, height: usize) -> Self {
        Self {
            y: PicturePlane::new(pitch, height),
            u: PicturePlane::default(),
            v: PicturePlane::default(),
        }
    }

    /// Allocates a semiplanar picture (`NV12`/`NV21`/`NV16`/`NV24`).
    pub fn new_semiplanar(
        y_pitch: usize,
        y_lines: usize,
        uv_pitch: usize,
        uv_lines: usize,
    ) -> Self {
        Self {
            y: PicturePlane::new(y_pitch, y_lines),
            u: PicturePlane::new(uv_pitch, uv_lines),
            v: PicturePlane::default(),
        }
    }

    /// Allocates a planar 3-plane picture (`I420`/`YV12`/`I422`/`I444`).
    pub fn new_planar(
        y_pitch: usize,
        y_lines: usize,
        uv_pitch: usize,
        uv_lines: usize,
    ) -> Self {
        Self {
            y: PicturePlane::new(y_pitch, y_lines),
            u: PicturePlane::new(uv_pitch, uv_lines),
            v: PicturePlane::new(uv_pitch, uv_lines),
        }
    }
}

/// Selected conversion operation corresponding to `filter->ops` in `chroma_yuv.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromaNeonOp {
    /// Semiplanar 4:2:0 to planar 4:2:0 (`NV12 -> I420`, `NV21 -> YV12`).
    SemiplanarPlanar420,
    /// Semiplanar 4:2:0 to planar 4:2:0 with U/V swap (`NV12 -> YV12`, `NV21 -> I420`).
    SemiplanarPlanar420Swap,
    /// Semiplanar 4:2:2 to planar 4:2:2 (`NV16 -> I422`).
    SemiplanarPlanar422,
    /// Semiplanar 4:4:4 to planar 4:4:4 (`NV24 -> I444`).
    SemiplanarPlanar444,
    /// Packed `YUYV` (`YUY2`) to planar `I422`.
    YuyvI422,
    /// Packed `YVYU` to planar `I422` (swapped U/V).
    YvyuI422,
    /// Packed `UYVY` to planar `I422`.
    UyvyI422,
    /// Packed `VYUY` to planar `I422` (swapped U/V).
    VyuyI422,
}

/// Video chroma conversion filter corresponding to `filter_t` opened via `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ChromaYuvFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub op: ChromaNeonOp,
}

impl ChromaYuvFilter {
    /// Opens a chroma conversion filter checking `vlc_cpu_arm_neon()`.
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        Self::open_with_neon(fmt_in, fmt_out, vlc_cpu_arm_neon())
    }

    /// Opens a chroma conversion filter with an explicit NEON capability flag (`Open()`).
    pub fn open_with_neon(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        has_neon: bool,
    ) -> VlcResult<Self> {
        if !has_neon {
            return Err(VlcError::Unsupported(
                "ARM NEON capability is required".into(),
            ));
        }
        if fmt_in.width != fmt_out.width || fmt_in.height != fmt_out.height {
            return Err(VlcError::InvalidArg(format!(
                "dimension mismatch: {}x{} != {}x{}",
                fmt_in.width, fmt_in.height, fmt_out.width, fmt_out.height
            )));
        }

        let op = select_chroma_op(fmt_in.chroma, fmt_out.chroma)?;
        Ok(Self {
            fmt_in,
            fmt_out,
            op,
        })
    }

    /// Returns the selected conversion operation.
    pub const fn op(&self) -> ChromaNeonOp {
        self.op
    }

    /// Runs the configured video filter conversion from `src` into `dst`.
    pub fn filter(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let width = self.fmt_in.width as usize;
        let height = self.fmt_in.height as usize;
        match self.op {
            ChromaNeonOp::SemiplanarPlanar420 => semiplanar_planar_420(width, height, src, dst),
            ChromaNeonOp::SemiplanarPlanar420Swap => {
                semiplanar_planar_420_swap(width, height, src, dst)
            }
            ChromaNeonOp::SemiplanarPlanar422 => semiplanar_planar_422(width, height, src, dst),
            ChromaNeonOp::SemiplanarPlanar444 => semiplanar_planar_444(width, height, src, dst),
            ChromaNeonOp::YuyvI422 => yuyv_i422(width, height, src, dst),
            ChromaNeonOp::YvyuI422 => yvyu_i422(width, height, src, dst),
            ChromaNeonOp::UyvyI422 => uyvy_i422(width, height, src, dst),
            ChromaNeonOp::VyuyI422 => vyuy_i422(width, height, src, dst),
        }
    }
}

/// Maps `(in_chroma, out_chroma)` to the corresponding `ChromaNeonOp` (`Open()` switch table).
pub fn select_chroma_op(in_chroma: VlcFourcc, out_chroma: VlcFourcc) -> VlcResult<ChromaNeonOp> {
    match in_chroma {
        c if c == VLC_CODEC_NV12 => match out_chroma {
            o if o == VLC_CODEC_I420 => Ok(ChromaNeonOp::SemiplanarPlanar420),
            o if o == VLC_CODEC_YV12 => Ok(ChromaNeonOp::SemiplanarPlanar420Swap),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_NV21 => match out_chroma {
            o if o == VLC_CODEC_I420 => Ok(ChromaNeonOp::SemiplanarPlanar420Swap),
            o if o == VLC_CODEC_YV12 => Ok(ChromaNeonOp::SemiplanarPlanar420),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_NV16 => match out_chroma {
            o if o == VLC_CODEC_I422 => Ok(ChromaNeonOp::SemiplanarPlanar422),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_NV24 => match out_chroma {
            o if o == VLC_CODEC_I444 => Ok(ChromaNeonOp::SemiplanarPlanar444),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_YUYV => match out_chroma {
            o if o == VLC_CODEC_I422 => Ok(ChromaNeonOp::YuyvI422),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_UYVY => match out_chroma {
            o if o == VLC_CODEC_I422 => Ok(ChromaNeonOp::UyvyI422),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_YVYU => match out_chroma {
            o if o == VLC_CODEC_I422 => Ok(ChromaNeonOp::YvyuI422),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        c if c == VLC_CODEC_VYUY => match out_chroma {
            o if o == VLC_CODEC_I422 => Ok(ChromaNeonOp::VyuyI422),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {in_chroma} -> {out_chroma}"
            ))),
        },
        _ => Err(VlcError::Unsupported(format!(
            "unsupported input chroma: {in_chroma}"
        ))),
    }
}

/// Copies the luma plane from `src` to `dst` (`copy_y_plane()`).
pub fn copy_y_plane(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    if height == 0 {
        return Ok(());
    }
    if src.y.pitch < width || dst.y.pitch < width {
        return Err(VlcError::InvalidArg(format!(
            "Y pitch smaller than width ({width}): src={}, dst={}",
            src.y.pitch, dst.y.pitch
        )));
    }
    if src.y.pitch == dst.y.pitch {
        let len = dst
            .y
            .pitch
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("Y plane size overflow".into()))?;
        if src.y.pixels.len() < len || dst.y.pixels.len() < len {
            return Err(VlcError::InvalidArg(
                "Y plane buffer smaller than pitch * height".into(),
            ));
        }
        dst.y.pixels[..len].copy_from_slice(&src.y.pixels[..len]);
    } else {
        let src_req = src
            .y
            .pitch
            .checked_mul(height - 1)
            .and_then(|v| v.checked_add(width))
            .ok_or_else(|| VlcError::InvalidArg("source Y plane size overflow".into()))?;
        let dst_req = dst
            .y
            .pitch
            .checked_mul(height - 1)
            .and_then(|v| v.checked_add(width))
            .ok_or_else(|| VlcError::InvalidArg("destination Y plane size overflow".into()))?;
        if src.y.pixels.len() < src_req || dst.y.pixels.len() < dst_req {
            return Err(VlcError::InvalidArg(
                "Y plane buffer smaller than required rows".into(),
            ));
        }
        for row in 0..height {
            let s_off = row * src.y.pitch;
            let d_off = row * dst.y.pitch;
            dst.y.pixels[d_off..d_off + width]
                .copy_from_slice(&src.y.pixels[s_off..s_off + width]);
        }
    }
    Ok(())
}

/// Deinterleaves packed `UV` chroma pairs into separate `U` and `V` planes (`deinterleave_chroma_neon()`).
pub fn deinterleave_chroma_neon(
    u_out: &mut [u8],
    v_out: &mut [u8],
    out_u_pitch: usize,
    out_v_pitch: usize,
    uv_in: &[u8],
    in_pitch: usize,
    chroma_width: usize,
    chroma_height: usize,
) -> VlcResult<()> {
    if chroma_height == 0 || chroma_width == 0 {
        return Ok(());
    }
    let in_row_bytes = chroma_width
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("chroma row byte width overflow".into()))?;
    if in_pitch < in_row_bytes || out_u_pitch < chroma_width || out_v_pitch < chroma_width {
        return Err(VlcError::InvalidArg(
            "chroma pitch smaller than chroma row width".into(),
        ));
    }

    let in_req = in_pitch
        .checked_mul(chroma_height - 1)
        .and_then(|v| v.checked_add(in_row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("input chroma buffer size overflow".into()))?;
    let u_req = out_u_pitch
        .checked_mul(chroma_height - 1)
        .and_then(|v| v.checked_add(chroma_width))
        .ok_or_else(|| VlcError::InvalidArg("output U buffer size overflow".into()))?;
    let v_req = out_v_pitch
        .checked_mul(chroma_height - 1)
        .and_then(|v| v.checked_add(chroma_width))
        .ok_or_else(|| VlcError::InvalidArg("output V buffer size overflow".into()))?;

    if uv_in.len() < in_req || u_out.len() < u_req || v_out.len() < v_req {
        return Err(VlcError::InvalidArg(
            "chroma buffer smaller than required dimensions".into(),
        ));
    }

    for row in 0..chroma_height {
        let in_off = row * in_pitch;
        let u_off = row * out_u_pitch;
        let v_off = row * out_v_pitch;
        let in_row = &uv_in[in_off..in_off + in_row_bytes];
        let u_row = &mut u_out[u_off..u_off + chroma_width];
        let v_row = &mut v_out[v_off..v_off + chroma_width];

        for (x, pair) in in_row.chunks_exact(2).enumerate() {
            u_row[x] = pair[0];
            v_row[x] = pair[1];
        }
    }
    Ok(())
}

/// Converts semiplanar 4:2:0 (`NV12` -> `I420`, `NV21` -> `YV12`).
pub fn semiplanar_planar_420(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    semiplanar_to_planar_impl(width, height, 2, 2, false, src, dst)
}

/// Converts semiplanar 4:2:0 with U/V swap (`NV12` -> `YV12`, `NV21` -> `I420`).
pub fn semiplanar_planar_420_swap(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    semiplanar_to_planar_impl(width, height, 2, 2, true, src, dst)
}

/// Converts semiplanar 4:2:2 (`NV16` -> `I422`).
pub fn semiplanar_planar_422(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    semiplanar_to_planar_impl(width, height, 2, 1, false, src, dst)
}

/// Converts semiplanar 4:4:4 (`NV24` -> `I444`).
pub fn semiplanar_planar_444(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    semiplanar_to_planar_impl(width, height, 1, 1, false, src, dst)
}

fn semiplanar_to_planar_impl(
    width: usize,
    height: usize,
    h_subsamp: usize,
    v_subsamp: usize,
    swap_uv: bool,
    src: &Picture,
    dst: &mut Picture,
) -> VlcResult<()> {
    copy_y_plane(width, height, src, dst)?;
    let chroma_w = width / h_subsamp;
    let chroma_h = height / v_subsamp;
    if swap_uv {
        deinterleave_chroma_neon(
            &mut dst.v.pixels,
            &mut dst.u.pixels,
            dst.v.pitch,
            dst.u.pitch,
            &src.u.pixels,
            src.u.pitch,
            chroma_w,
            chroma_h,
        )
    } else {
        deinterleave_chroma_neon(
            &mut dst.u.pixels,
            &mut dst.v.pixels,
            dst.u.pitch,
            dst.v.pitch,
            &src.u.pixels,
            src.u.pitch,
            chroma_w,
            chroma_h,
        )
    }
}

/// Converts packed `YUYV` (`Y0 U0 Y1 V0`) into planar `I422` (`yuyv_i422_neon()`).
pub fn yuyv_i422_neon(
    y_out: &mut [u8],
    u_out: &mut [u8],
    v_out: &mut [u8],
    y_pitch: usize,
    yuyv_in: &[u8],
    in_pitch: usize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    packed_422_to_planar(
        y_out,
        u_out,
        v_out,
        y_pitch,
        y_pitch / 2,
        y_pitch / 2,
        yuyv_in,
        in_pitch,
        width,
        height,
        true,
    )
}

/// Converts packed `UYVY` (`U0 Y0 V0 Y1`) into planar `I422` (`uyvy_i422_neon()`).
pub fn uyvy_i422_neon(
    y_out: &mut [u8],
    u_out: &mut [u8],
    v_out: &mut [u8],
    y_pitch: usize,
    uyvy_in: &[u8],
    in_pitch: usize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    packed_422_to_planar(
        y_out,
        u_out,
        v_out,
        y_pitch,
        y_pitch / 2,
        y_pitch / 2,
        uyvy_in,
        in_pitch,
        width,
        height,
        false,
    )
}

/// Converts `YUYV` picture to planar `I422` (`YUYV_I422`).
pub fn yuyv_i422(width: usize, height: usize, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    packed_422_picture(width, height, src, dst, true, false)
}

/// Converts `YVYU` picture to planar `I422` (`YVYU_I422`).
pub fn yvyu_i422(width: usize, height: usize, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    packed_422_picture(width, height, src, dst, true, true)
}

/// Converts `UYVY` picture to planar `I422` (`UYVY_I422`).
pub fn uyvy_i422(width: usize, height: usize, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    packed_422_picture(width, height, src, dst, false, false)
}

/// Converts `VYUY` picture to planar `I422` (`VYUY_I422`).
pub fn vyuy_i422(width: usize, height: usize, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    packed_422_picture(width, height, src, dst, false, true)
}

fn packed_422_picture(
    width: usize,
    height: usize,
    src: &Picture,
    dst: &mut Picture,
    luma_first: bool,
    swap_uv: bool,
) -> VlcResult<()> {
    if swap_uv {
        packed_422_to_planar(
            &mut dst.y.pixels,
            &mut dst.v.pixels,
            &mut dst.u.pixels,
            dst.y.pitch,
            dst.v.pitch,
            dst.u.pitch,
            &src.y.pixels,
            src.y.pitch,
            width,
            height,
            luma_first,
        )
    } else {
        packed_422_to_planar(
            &mut dst.y.pixels,
            &mut dst.u.pixels,
            &mut dst.v.pixels,
            dst.y.pitch,
            dst.u.pitch,
            dst.v.pitch,
            &src.y.pixels,
            src.y.pitch,
            width,
            height,
            luma_first,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn packed_422_to_planar(
    y_out: &mut [u8],
    u_out: &mut [u8],
    v_out: &mut [u8],
    y_pitch: usize,
    u_pitch: usize,
    v_pitch: usize,
    packed_in: &[u8],
    in_pitch: usize,
    width: usize,
    height: usize,
    luma_first: bool,
) -> VlcResult<()> {
    if height == 0 || width == 0 {
        return Ok(());
    }
    if width % 2 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "packed YUV 4:2:2 requires even width, got {width}"
        )));
    }
    let chroma_w = width / 2;
    let in_row_bytes = width
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("packed 4:2:2 row byte width overflow".into()))?;
    if in_pitch < in_row_bytes || y_pitch < width || u_pitch < chroma_w || v_pitch < chroma_w {
        return Err(VlcError::InvalidArg(
            "packed 4:2:2 pitch smaller than active row width".into(),
        ));
    }

    let in_req = in_pitch
        .checked_mul(height - 1)
        .and_then(|v| v.checked_add(in_row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("packed input buffer size overflow".into()))?;
    let y_req = y_pitch
        .checked_mul(height - 1)
        .and_then(|v| v.checked_add(width))
        .ok_or_else(|| VlcError::InvalidArg("Y output buffer size overflow".into()))?;
    let u_req = u_pitch
        .checked_mul(height - 1)
        .and_then(|v| v.checked_add(chroma_w))
        .ok_or_else(|| VlcError::InvalidArg("U output buffer size overflow".into()))?;
    let v_req = v_pitch
        .checked_mul(height - 1)
        .and_then(|v| v.checked_add(chroma_w))
        .ok_or_else(|| VlcError::InvalidArg("V output buffer size overflow".into()))?;

    if packed_in.len() < in_req
        || y_out.len() < y_req
        || u_out.len() < u_req
        || v_out.len() < v_req
    {
        return Err(VlcError::InvalidArg(
            "packed 4:2:2 buffer smaller than required dimensions".into(),
        ));
    }

    for row in 0..height {
        let in_off = row * in_pitch;
        let y_off = row * y_pitch;
        let u_off = row * u_pitch;
        let v_off = row * v_pitch;

        let in_row = &packed_in[in_off..in_off + in_row_bytes];
        let y_row = &mut y_out[y_off..y_off + width];
        let u_row = &mut u_out[u_off..u_off + chroma_w];
        let v_row = &mut v_out[v_off..v_off + chroma_w];

        if luma_first {
            for (x, macro_px) in in_row.chunks_exact(4).enumerate() {
                y_row[2 * x] = macro_px[0];
                u_row[x] = macro_px[1];
                y_row[2 * x + 1] = macro_px[2];
                v_row[x] = macro_px[3];
            }
        } else {
            for (x, macro_px) in in_row.chunks_exact(4).enumerate() {
                u_row[x] = macro_px[0];
                y_row[2 * x] = macro_px[1];
                v_row[x] = macro_px[2];
                y_row[2 * x + 1] = macro_px[3];
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_probe_chroma_entries_and_fourccs() {
        let mut vec = Vec::new();
        probe_chroma(&mut vec);

        assert_eq!(vec.len(), 5);
        assert_eq!(
            vec,
            vec![
                ChromaConvEntry {
                    cost_factor: 0.75,
                    in_chroma: VLC_CODEC_NV12,
                    out_chroma: VLC_CODEC_I420,
                },
                ChromaConvEntry {
                    cost_factor: 0.75,
                    in_chroma: VLC_CODEC_NV12,
                    out_chroma: VLC_CODEC_YV12,
                },
                ChromaConvEntry {
                    cost_factor: 0.75,
                    in_chroma: VLC_CODEC_NV21,
                    out_chroma: VLC_CODEC_I420,
                },
                ChromaConvEntry {
                    cost_factor: 0.75,
                    in_chroma: VLC_CODEC_NV21,
                    out_chroma: VLC_CODEC_YV12,
                },
                ChromaConvEntry {
                    cost_factor: 0.75,
                    in_chroma: VLC_CODEC_NV24,
                    out_chroma: VLC_CODEC_I444,
                },
            ]
        );
        assert_eq!(VLC_CODEC_YUYV.to_bytes(), *b"YUY2");
        assert_eq!(PACKED_CHROMAS.len(), 4);
    }

    #[test]
    fn test_open_routing_and_validation() {
        let nv12 = VideoFormat::new(VLC_CODEC_NV12, 16, 16);
        let i420 = VideoFormat::new(VLC_CODEC_I420, 16, 16);

        assert!(ChromaYuvFilter::open_with_neon(nv12, i420, false).is_err());
        assert!(
            ChromaYuvFilter::open_with_neon(nv12, VideoFormat::new(VLC_CODEC_I420, 32, 16), true)
                .is_err()
        );
        assert!(
            ChromaYuvFilter::open_with_neon(nv12, VideoFormat::new(VLC_CODEC_I444, 16, 16), true)
                .is_err()
        );

        let expected = [
            (VLC_CODEC_NV12, VLC_CODEC_I420, ChromaNeonOp::SemiplanarPlanar420),
            (VLC_CODEC_NV12, VLC_CODEC_YV12, ChromaNeonOp::SemiplanarPlanar420Swap),
            (VLC_CODEC_NV21, VLC_CODEC_I420, ChromaNeonOp::SemiplanarPlanar420Swap),
            (VLC_CODEC_NV21, VLC_CODEC_YV12, ChromaNeonOp::SemiplanarPlanar420),
            (VLC_CODEC_NV16, VLC_CODEC_I422, ChromaNeonOp::SemiplanarPlanar422),
            (VLC_CODEC_NV24, VLC_CODEC_I444, ChromaNeonOp::SemiplanarPlanar444),
            (VLC_CODEC_YUYV, VLC_CODEC_I422, ChromaNeonOp::YuyvI422),
            (VLC_CODEC_YVYU, VLC_CODEC_I422, ChromaNeonOp::YvyuI422),
            (VLC_CODEC_UYVY, VLC_CODEC_I422, ChromaNeonOp::UyvyI422),
            (VLC_CODEC_VYUY, VLC_CODEC_I422, ChromaNeonOp::VyuyI422),
        ];

        for (in_c, out_c, op) in expected {
            let f = ChromaYuvFilter::open_with_neon(
                VideoFormat::new(in_c, 16, 8),
                VideoFormat::new(out_c, 16, 8),
                true,
            )
            .unwrap();
            assert_eq!(f.op(), op);
        }
    }

    #[test]
    fn test_semiplanar_420_nv12_and_nv21_with_different_pitches() {
        let width = 4usize;
        let height = 2usize;

        let mut src = Picture::new_semiplanar(6, height, 6, 1);
        src.y.pixels[0..4].copy_from_slice(&[10, 11, 12, 13]);
        src.y.pixels[6..10].copy_from_slice(&[20, 21, 22, 23]);
        src.u.pixels[0..4].copy_from_slice(&[100, 200, 101, 201]);

        let filter_nv12_i420 = ChromaYuvFilter::open_with_neon(
            VideoFormat::new(VLC_CODEC_NV12, width as u32, height as u32),
            VideoFormat::new(VLC_CODEC_I420, width as u32, height as u32),
            true,
        )
        .unwrap();
        let mut dst = Picture::new_planar(4, height, 2, 1);
        filter_nv12_i420.filter(&src, &mut dst).unwrap();
        assert_eq!(dst.y.pixels, vec![10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(dst.u.pixels, vec![100, 101]);
        assert_eq!(dst.v.pixels, vec![200, 201]);

        let filter_nv21_i420 = ChromaYuvFilter::open_with_neon(
            VideoFormat::new(VLC_CODEC_NV21, width as u32, height as u32),
            VideoFormat::new(VLC_CODEC_I420, width as u32, height as u32),
            true,
        )
        .unwrap();
        let mut dst_swapped = Picture::new_planar(4, height, 2, 1);
        filter_nv21_i420.filter(&src, &mut dst_swapped).unwrap();
        assert_eq!(dst_swapped.u.pixels, vec![200, 201]);
        assert_eq!(dst_swapped.v.pixels, vec![100, 101]);
    }

    #[test]
    fn test_semiplanar_422_and_444() {
        let mut src_422 = Picture::new_semiplanar(4, 2, 4, 2);
        src_422.y.pixels.copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        src_422.u.pixels.copy_from_slice(&[10, 20, 11, 21, 12, 22, 13, 23]);

        let mut dst_422 = Picture::new_planar(4, 2, 2, 2);
        let f_422 = ChromaYuvFilter::open_with_neon(
            VideoFormat::new(VLC_CODEC_NV16, 4, 2),
            VideoFormat::new(VLC_CODEC_I422, 4, 2),
            true,
        )
        .unwrap();
        f_422.filter(&src_422, &mut dst_422).unwrap();
        assert_eq!(dst_422.y.pixels, src_422.y.pixels);
        assert_eq!(dst_422.u.pixels, vec![10, 11, 12, 13]);
        assert_eq!(dst_422.v.pixels, vec![20, 21, 22, 23]);

        let mut src_444 = Picture::new_semiplanar(2, 2, 4, 2);
        src_444.y.pixels.copy_from_slice(&[50, 51, 52, 53]);
        src_444.u.pixels.copy_from_slice(&[60, 70, 61, 71, 62, 72, 63, 73]);

        let mut dst_444 = Picture::new_planar(2, 2, 2, 2);
        let f_444 = ChromaYuvFilter::open_with_neon(
            VideoFormat::new(VLC_CODEC_NV24, 2, 2),
            VideoFormat::new(VLC_CODEC_I444, 2, 2),
            true,
        )
        .unwrap();
        f_444.filter(&src_444, &mut dst_444).unwrap();
        assert_eq!(dst_444.y.pixels, vec![50, 51, 52, 53]);
        assert_eq!(dst_444.u.pixels, vec![60, 61, 62, 63]);
        assert_eq!(dst_444.v.pixels, vec![70, 71, 72, 73]);
    }

    #[test]
    fn test_packed_422_variants_to_i422() {
        let cases = [
            (VLC_CODEC_YUYV, [1, 10, 2, 20, 3, 11, 4, 21]),
            (VLC_CODEC_YVYU, [1, 20, 2, 10, 3, 21, 4, 11]),
            (VLC_CODEC_UYVY, [10, 1, 20, 2, 11, 3, 21, 4]),
            (VLC_CODEC_VYUY, [20, 1, 10, 2, 21, 3, 11, 4]),
        ];

        for (chroma, row) in cases {
            let mut src = Picture::new_packed(8, 2);
            src.y.pixels[0..8].copy_from_slice(&row);
            src.y.pixels[8..16].copy_from_slice(&row);

            let mut dst = Picture::new_planar(4, 2, 2, 2);
            let filter = ChromaYuvFilter::open_with_neon(
                VideoFormat::new(chroma, 4, 2),
                VideoFormat::new(VLC_CODEC_I422, 4, 2),
                true,
            )
            .unwrap();
            filter.filter(&src, &mut dst).unwrap();

            assert_eq!(dst.y.pixels, vec![1, 2, 3, 4, 1, 2, 3, 4]);
            assert_eq!(dst.u.pixels, vec![10, 11, 10, 11]);
            assert_eq!(dst.v.pixels, vec![20, 21, 20, 21]);
        }
    }
}
