//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d9/dxa9.c`
//! (DXVA2 / Direct3D 9 GPU surface conversion module).
//!
//! Upstream provenance:
//! - Source: `modules/hw/d3d9/dxa9.c`
//! - Copyright (C) 2015 VLC authors, VideoLAN and VideoLabs (Author: Steve Lhomme)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Planar YUV 4:2:0 Y:U:V 8-bit (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YUV 4:2:0 Y:V:U 8-bit (`YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Planar YUV 4:2:0 Y:U:V 10-bit stored in 16-bit LSB (`I0AL`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// Semi-planar 2-plane Y/UV 4:2:0 8-bit (`NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Semi-planar 2-plane Y/UV 4:2:0 10-bit MSB little-endian (`P010`).
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
/// DXVA2 opaque D3D9 8-bit 4:2:0 video surface (`DXA9`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
/// DXVA2 opaque D3D9 10-bit 4:2:0 video surface (`DXA0`).
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// D3D9 `D3DFMT_UNKNOWN` sentinel.
pub const D3DFMT_UNKNOWN: VlcFourcc = VlcFourcc(0);
/// D3D9 `MAKEFOURCC('I','M','C','3')` planar format (Y, U, V with full pitch).
pub const D3DFMT_IMC3: VlcFourcc = VlcFourcc::from_bytes(*b"IMC3");
/// D3D9 `MAKEFOURCC('Y','V','1','2')`.
pub const D3DFMT_YV12: VlcFourcc = VLC_CODEC_YV12;
/// D3D9 `MAKEFOURCC('I','4','2','0')`.
pub const D3DFMT_I420: VlcFourcc = VLC_CODEC_I420;
/// D3D9 `MAKEFOURCC('N','V','1','2')`.
pub const D3DFMT_NV12: VlcFourcc = VLC_CODEC_NV12;
/// D3D9 `MAKEFOURCC('P','0','1','0')`.
pub const D3DFMT_P010: VlcFourcc = VLC_CODEC_P010;

/// Decoder device identifier matching `VLC_DECODER_DEVICE_DXVA2`.
pub const VLC_DECODER_DEVICE_DXVA2: u32 = 0x4458_5632;
/// Video context identifier matching `VLC_VIDEO_CONTEXT_DXVA2`.
pub const VLC_VIDEO_CONTEXT_DXVA2: u32 = 0x4458_5632;

/// Candidate D3D9 surface formats probed for 8-bit CPU-to-GPU uploads.
pub const OUTPUT_FORMATS_8: [VlcFourcc; 4] = [
    D3DFMT_I420,
    D3DFMT_YV12,
    D3DFMT_NV12,
    D3DFMT_UNKNOWN,
];

/// Candidate D3D9 surface formats probed for 10-bit CPU-to-GPU uploads.
pub const OUTPUT_FORMATS_10: [VlcFourcc; 5] = [
    D3DFMT_P010,
    D3DFMT_I420,
    D3DFMT_YV12,
    D3DFMT_NV12,
    D3DFMT_UNKNOWN,
];

/// Rectangle in surface coordinates (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d9Rect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// Surface descriptor (`D3DSURFACE_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9SurfaceDesc {
    pub format: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
struct D3d9SurfaceInner {
    desc: D3d9SurfaceDesc,
    pitch: usize,
    data: Vec<u8>,
    locked: bool,
}

/// Safe software-backed representation of `IDirect3DSurface9`.
#[derive(Debug, Clone)]
pub struct D3d9Surface {
    inner: Arc<Mutex<D3d9SurfaceInner>>,
}

impl D3d9Surface {
    /// Creates an offscreen D3D9 surface with the given dimensions and format.
    pub fn new(width: u32, height: u32, format: VlcFourcc) -> VlcResult<Self> {
        let (pitch, total_bytes) = surface_layout(width, height, format)?;
        Ok(Self {
            inner: Arc::new(Mutex::new(D3d9SurfaceInner {
                desc: D3d9SurfaceDesc {
                    format,
                    width,
                    height,
                },
                pitch,
                data: vec![0u8; total_bytes],
                locked: false,
            })),
        })
    }

    /// Creates a surface from pre-populated backing bytes and row pitch.
    pub fn from_raw(
        width: u32,
        height: u32,
        format: VlcFourcc,
        pitch: usize,
        data: Vec<u8>,
    ) -> VlcResult<Self> {
        let min_bytes = required_surface_bytes(pitch, height, format)?;
        if data.len() < min_bytes {
            return Err(VlcError::InvalidArg(format!(
                "surface buffer too small: got {} bytes, need at least {min_bytes}",
                data.len()
            )));
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(D3d9SurfaceInner {
                desc: D3d9SurfaceDesc {
                    format,
                    width,
                    height,
                },
                pitch,
                data,
                locked: false,
            })),
        })
    }

    /// Queries the surface descriptor (`IDirect3DSurface9_GetDesc`).
    pub fn get_desc(&self) -> VlcResult<D3d9SurfaceDesc> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("surface mutex poisoned".into()))?;
        Ok(guard.desc)
    }

    /// Acquires a read-only lock (`IDirect3DSurface9_LockRect(..., D3DLOCK_READONLY)`).
    pub fn lock_readonly(&self) -> VlcResult<(D3d9SurfaceDesc, usize, Vec<u8>)> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("surface mutex poisoned".into()))?;
        if guard.locked {
            return Err(VlcError::Generic("surface already locked".into()));
        }
        guard.locked = true;
        Ok((guard.desc, guard.pitch, guard.data.clone()))
    }

    /// Acquires a read-write lock (`IDirect3DSurface9_LockRect(..., 0)`).
    pub fn lock_readwrite(&self) -> VlcResult<(D3d9SurfaceDesc, usize, Vec<u8>)> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("surface mutex poisoned".into()))?;
        if guard.locked {
            return Err(VlcError::Generic("surface already locked".into()));
        }
        guard.locked = true;
        Ok((guard.desc, guard.pitch, guard.data.clone()))
    }

    /// Commits modified surface bytes and unlocks (`IDirect3DSurface9_UnlockRect`).
    pub fn unlock_with_data(&self, updated: &[u8]) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("surface mutex poisoned".into()))?;
        if !guard.locked {
            return Err(VlcError::Generic("surface is not locked".into()));
        }
        let copy_len = guard.data.len().min(updated.len());
        guard.data[..copy_len].copy_from_slice(&updated[..copy_len]);
        guard.locked = false;
        Ok(())
    }

    /// Unlocks the surface without writing back changes (`IDirect3DSurface9_UnlockRect`).
    pub fn unlock(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("surface mutex poisoned".into()))?;
        guard.locked = false;
        Ok(())
    }
}

fn surface_layout(width: u32, height: u32, format: VlcFourcc) -> VlcResult<(usize, usize)> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Err(VlcError::InvalidArg("surface dimensions must be non-zero".into()));
    }
    let pitch = if format == D3DFMT_P010 {
        w.checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("surface width overflow".into()))?
    } else {
        w
    };
    let bytes = required_surface_bytes(pitch, height, format)?;
    Ok((pitch, bytes))
}

fn required_surface_bytes(pitch: usize, height: u32, format: VlcFourcc) -> VlcResult<usize> {
    let h = height as usize;
    let half_h = h.div_ceil(2);
    if format == D3DFMT_I420 || format == D3DFMT_YV12 {
        let y_bytes = pitch.saturating_mul(h);
        let uv_pitch = pitch / 2;
        let uv_bytes = uv_pitch.saturating_mul(half_h).saturating_mul(2);
        Ok(y_bytes.saturating_add(uv_bytes))
    } else if format == D3DFMT_IMC3 {
        let y_bytes = pitch.saturating_mul(h);
        let uv_bytes = pitch.saturating_mul(half_h).saturating_mul(2);
        Ok(y_bytes.saturating_add(uv_bytes))
    } else if format == D3DFMT_NV12 || format == D3DFMT_P010 {
        let y_bytes = pitch.saturating_mul(h);
        let uv_bytes = pitch.saturating_mul(half_h);
        Ok(y_bytes.saturating_add(uv_bytes))
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported D3D9 surface format {format}"
        )))
    }
}

/// Safe model of `d3d9_decoder_device_t`.
#[derive(Debug, Clone)]
pub struct D3d9DecoderDevice {
    pub device_type: u32,
    pub supported_formats: Vec<VlcFourcc>,
}

impl Default for D3d9DecoderDevice {
    fn default() -> Self {
        Self {
            device_type: VLC_DECODER_DEVICE_DXVA2,
            supported_formats: vec![
                D3DFMT_P010,
                D3DFMT_I420,
                D3DFMT_YV12,
                D3DFMT_NV12,
            ],
        }
    }
}

impl D3d9DecoderDevice {
    /// Creates a DXVA2 decoder device advertising custom supported D3D9 pixel formats.
    pub fn with_supported_formats(supported_formats: Vec<VlcFourcc>) -> Self {
        Self {
            device_type: VLC_DECODER_DEVICE_DXVA2,
            supported_formats,
        }
    }

    /// Mirrors `IDirect3DDevice9_CreateOffscreenPlainSurface`.
    pub fn create_offscreen_plain_surface(
        &self,
        width: u32,
        height: u32,
        format: VlcFourcc,
    ) -> VlcResult<D3d9Surface> {
        if format == D3DFMT_UNKNOWN || !self.supported_formats.contains(&format) {
            return Err(VlcError::Unsupported(format!(
                "D3D9 device does not support format {format}"
            )));
        }
        D3d9Surface::new(width, height, format)
    }

    /// Mirrors `IDirect3DDevice9_StretchRect` for matching-geometry surfaces.
    pub fn stretch_rect(
        &self,
        src: &D3d9Surface,
        src_rect: D3d9Rect,
        dst: &D3d9Surface,
        dst_rect: D3d9Rect,
    ) -> VlcResult<()> {
        let (src_desc, src_pitch, src_data) = src.lock_readonly()?;
        let lock_res = dst.lock_readwrite();
        let (dst_desc, dst_pitch, mut dst_data) = match lock_res {
            Ok(v) => v,
            Err(e) => {
                let _ = src.unlock();
                return Err(e);
            }
        };

        let result = (|| {
            if src_desc.format != dst_desc.format {
                return Err(VlcError::Unsupported(format!(
                    "StretchRect format mismatch: {} -> {}",
                    src_desc.format, dst_desc.format
                )));
            }
            let copy_w = (src_rect.right.saturating_sub(src_rect.left))
                .min(dst_rect.right.saturating_sub(dst_rect.left))
                .min(src_desc.width)
                .min(dst_desc.width) as usize;
            let copy_h = (src_rect.bottom.saturating_sub(src_rect.top))
                .min(dst_rect.bottom.saturating_sub(dst_rect.top))
                .min(src_desc.height)
                .min(dst_desc.height) as usize;

            let bpp = if src_desc.format == D3DFMT_P010 { 2 } else { 1 };
            let y_row_bytes = copy_w.saturating_mul(bpp);
            for row in 0..copy_h {
                let s_off = row * src_pitch;
                let d_off = row * dst_pitch;
                if s_off + y_row_bytes <= src_data.len() && d_off + y_row_bytes <= dst_data.len() {
                    dst_data[d_off..d_off + y_row_bytes]
                        .copy_from_slice(&src_data[s_off..s_off + y_row_bytes]);
                }
            }

            let half_h = copy_h.div_ceil(2);
            if src_desc.format == D3DFMT_NV12 || src_desc.format == D3DFMT_P010 {
                let s_uv_base = src_pitch * src_desc.height as usize;
                let d_uv_base = dst_pitch * dst_desc.height as usize;
                for row in 0..half_h {
                    let s_off = s_uv_base + row * src_pitch;
                    let d_off = d_uv_base + row * dst_pitch;
                    if s_off + y_row_bytes <= src_data.len() && d_off + y_row_bytes <= dst_data.len()
                    {
                        dst_data[d_off..d_off + y_row_bytes]
                            .copy_from_slice(&src_data[s_off..s_off + y_row_bytes]);
                    }
                }
            } else {
                let s_u_pitch = if src_desc.format == D3DFMT_IMC3 {
                    src_pitch
                } else {
                    src_pitch / 2
                };
                let d_u_pitch = if dst_desc.format == D3DFMT_IMC3 {
                    dst_pitch
                } else {
                    dst_pitch / 2
                };
                let uv_row_bytes = copy_w.div_ceil(2).saturating_mul(bpp);
                let s_p1 = src_pitch * src_desc.height as usize;
                let d_p1 = dst_pitch * dst_desc.height as usize;
                let s_p2 = s_p1 + s_u_pitch * (src_desc.height as usize).div_ceil(2);
                let d_p2 = d_p1 + d_u_pitch * (dst_desc.height as usize).div_ceil(2);
                for row in 0..half_h {
                    let s1 = s_p1 + row * s_u_pitch;
                    let d1 = d_p1 + row * d_u_pitch;
                    if s1 + uv_row_bytes <= src_data.len() && d1 + uv_row_bytes <= dst_data.len() {
                        dst_data[d1..d1 + uv_row_bytes]
                            .copy_from_slice(&src_data[s1..s1 + uv_row_bytes]);
                    }
                    let s2 = s_p2 + row * s_u_pitch;
                    let d2 = d_p2 + row * d_u_pitch;
                    if s2 + uv_row_bytes <= src_data.len() && d2 + uv_row_bytes <= dst_data.len() {
                        dst_data[d2..d2 + uv_row_bytes]
                            .copy_from_slice(&src_data[s2..s2 + uv_row_bytes]);
                    }
                }
            }
            Ok(())
        })();

        let _ = src.unlock();
        let unlock_dst = if result.is_ok() {
            dst.unlock_with_data(&dst_data)
        } else {
            dst.unlock()
        };
        result?;
        unlock_dst
    }
}

/// Safe model of `d3d9_video_context_t`.
#[derive(Debug, Clone)]
pub struct D3d9VideoContext {
    pub context_type: u32,
    pub format: VlcFourcc,
    pub device: D3d9DecoderDevice,
}

impl D3d9VideoContext {
    pub fn new(device: D3d9DecoderDevice, format: VlcFourcc) -> Self {
        Self {
            context_type: VLC_VIDEO_CONTEXT_DXVA2,
            format,
            device,
        }
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
        }
    }

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub data: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pixel_pitch: usize,
}

/// Picture container (`picture_t`) supporting both CPU planes and D3D9 GPU surface context.
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub surface: Option<D3d9Surface>,
    pub vctx: Option<D3d9VideoContext>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a CPU-backed planar/semi-planar picture for standard 4:2:0 chromas.
    pub fn new_cpu(format: VideoFormat) -> VlcResult<Self> {
        let planes = build_planes_for_format(&format)?;
        Ok(Self {
            format,
            planes,
            surface: None,
            vctx: None,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        })
    }

    /// Creates a GPU-backed picture referencing a `D3d9Surface` and `D3d9VideoContext`.
    pub fn from_d3d9_surface(
        format: VideoFormat,
        surface: D3d9Surface,
        vctx: Option<D3d9VideoContext>,
    ) -> Self {
        Self {
            format,
            planes: Vec::new(),
            surface: Some(surface),
            vctx,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        }
    }

    /// Mirrors `picture_SwapUV`: swaps U and V planes when >= 3 planes exist.
    pub fn swap_uv(&mut self) {
        if self.planes.len() >= 3 {
            self.planes.swap(1, 2);
        }
    }

    /// Mirrors `picture_UpdatePlanes`: maps a contiguous surface buffer into `self.planes`.
    pub fn update_planes(&mut self, data: &[u8], pitch: usize) -> VlcResult<()> {
        let h = self.format.height as usize;
        let w = self.format.width as usize;
        let chroma = self.format.chroma;

        if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
            let y_size = pitch * h;
            let uv_pitch = pitch / 2;
            let uv_lines = h.div_ceil(2);
            let uv_size = uv_pitch * uv_lines;
            let need = y_size + uv_size * 2;
            if data.len() < need {
                return Err(VlcError::InvalidArg("surface buffer too small for planar 4:2:0".into()));
            }
            self.planes = vec![
                Plane {
                    data: data[..y_size].to_vec(),
                    pitch,
                    visible_lines: h,
                    visible_pitch: w,
                    pixel_pitch: 1,
                },
                Plane {
                    data: data[y_size..y_size + uv_size].to_vec(),
                    pitch: uv_pitch,
                    visible_lines: uv_lines,
                    visible_pitch: w.div_ceil(2),
                    pixel_pitch: 1,
                },
                Plane {
                    data: data[y_size + uv_size..need].to_vec(),
                    pitch: uv_pitch,
                    visible_lines: uv_lines,
                    visible_pitch: w.div_ceil(2),
                    pixel_pitch: 1,
                },
            ];
            Ok(())
        } else if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_P010 {
            let bpp = if chroma == VLC_CODEC_P010 { 2 } else { 1 };
            let y_size = pitch * h;
            let uv_lines = h.div_ceil(2);
            let uv_size = pitch * uv_lines;
            let need = y_size + uv_size;
            if data.len() < need {
                return Err(VlcError::InvalidArg("surface buffer too small for semi-planar 4:2:0".into()));
            }
            self.planes = vec![
                Plane {
                    data: data[..y_size].to_vec(),
                    pitch,
                    visible_lines: h,
                    visible_pitch: w * bpp,
                    pixel_pitch: bpp,
                },
                Plane {
                    data: data[y_size..need].to_vec(),
                    pitch,
                    visible_lines: uv_lines,
                    visible_pitch: w.div_ceil(2) * 2 * bpp,
                    pixel_pitch: 2 * bpp,
                },
            ];
            Ok(())
        } else {
            Err(VlcError::Unsupported(format!(
                "picture_UpdatePlanes unsupported chroma {chroma}"
            )))
        }
    }

    /// Packs `self.planes` back into a contiguous surface buffer after `picture_CopyPixels`.
    fn flatten_planes_into(&self, dst: &mut [u8], pitch: usize) {
        if self.planes.len() == 3 {
            let h = self.format.height as usize;
            let uv_lines = h.div_ceil(2);
            let uv_pitch = pitch / 2;
            let p0 = &self.planes[0];
            for row in 0..h.min(p0.visible_lines) {
                let s = row * p0.pitch;
                let d = row * pitch;
                let n = p0.visible_pitch.min(pitch);
                if s + n <= p0.data.len() && d + n <= dst.len() {
                    dst[d..d + n].copy_from_slice(&p0.data[s..s + n]);
                }
            }
            let p1_base = pitch * h;
            let p1 = &self.planes[1];
            for row in 0..uv_lines.min(p1.visible_lines) {
                let s = row * p1.pitch;
                let d = p1_base + row * uv_pitch;
                let n = p1.visible_pitch.min(uv_pitch);
                if s + n <= p1.data.len() && d + n <= dst.len() {
                    dst[d..d + n].copy_from_slice(&p1.data[s..s + n]);
                }
            }
            let p2_base = p1_base + uv_pitch * uv_lines;
            let p2 = &self.planes[2];
            for row in 0..uv_lines.min(p2.visible_lines) {
                let s = row * p2.pitch;
                let d = p2_base + row * uv_pitch;
                let n = p2.visible_pitch.min(uv_pitch);
                if s + n <= p2.data.len() && d + n <= dst.len() {
                    dst[d..d + n].copy_from_slice(&p2.data[s..s + n]);
                }
            }
        } else if self.planes.len() == 2 {
            let h = self.format.height as usize;
            let uv_lines = h.div_ceil(2);
            let p0 = &self.planes[0];
            for row in 0..h.min(p0.visible_lines) {
                let s = row * p0.pitch;
                let d = row * pitch;
                let n = p0.visible_pitch.min(pitch);
                if s + n <= p0.data.len() && d + n <= dst.len() {
                    dst[d..d + n].copy_from_slice(&p0.data[s..s + n]);
                }
            }
            let p1_base = pitch * h;
            let p1 = &self.planes[1];
            for row in 0..uv_lines.min(p1.visible_lines) {
                let s = row * p1.pitch;
                let d = p1_base + row * pitch;
                let n = p1.visible_pitch.min(pitch);
                if s + n <= p1.data.len() && d + n <= dst.len() {
                    dst[d..d + n].copy_from_slice(&p1.data[s..s + n]);
                }
            }
        }
    }

    /// Mirrors `picture_CopyPixels`.
    pub fn copy_pixels_from(&mut self, src: &Picture) {
        let count = self.planes.len().min(src.planes.len());
        for i in 0..count {
            let dst_p = &mut self.planes[i];
            let src_p = &src.planes[i];
            let lines = dst_p.visible_lines.min(src_p.visible_lines);
            let width = dst_p.visible_pitch.min(src_p.visible_pitch);
            for y in 0..lines {
                let s_off = y * src_p.pitch;
                let d_off = y * dst_p.pitch;
                if s_off + width <= src_p.data.len() && d_off + width <= dst_p.data.len() {
                    dst_p.data[d_off..d_off + width]
                        .copy_from_slice(&src_p.data[s_off..s_off + width]);
                }
            }
        }
    }

    /// Mirrors `picture_CopyProperties`.
    pub fn copy_properties_from(&mut self, src: &Picture) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }
}

fn build_planes_for_format(format: &VideoFormat) -> VlcResult<Vec<Plane>> {
    let w = format.width as usize;
    let h = format.height as usize;
    if w == 0 || h == 0 {
        return Err(VlcError::InvalidArg("picture dimensions must be non-zero".into()));
    }
    let uv_w = w.div_ceil(2);
    let uv_h = h.div_ceil(2);

    if format.chroma == VLC_CODEC_I420 || format.chroma == VLC_CODEC_YV12 {
        Ok(vec![
            Plane {
                data: vec![0u8; w * h],
                pitch: w,
                visible_lines: h,
                visible_pitch: w,
                pixel_pitch: 1,
            },
            Plane {
                data: vec![0u8; uv_w * uv_h],
                pitch: uv_w,
                visible_lines: uv_h,
                visible_pitch: uv_w,
                pixel_pitch: 1,
            },
            Plane {
                data: vec![0u8; uv_w * uv_h],
                pitch: uv_w,
                visible_lines: uv_h,
                visible_pitch: uv_w,
                pixel_pitch: 1,
            },
        ])
    } else if format.chroma == VLC_CODEC_I420_10L {
        let y_pitch = w * 2;
        let uv_pitch = uv_w * 2;
        Ok(vec![
            Plane {
                data: vec![0u8; y_pitch * h],
                pitch: y_pitch,
                visible_lines: h,
                visible_pitch: y_pitch,
                pixel_pitch: 2,
            },
            Plane {
                data: vec![0u8; uv_pitch * uv_h],
                pitch: uv_pitch,
                visible_lines: uv_h,
                visible_pitch: uv_pitch,
                pixel_pitch: 2,
            },
            Plane {
                data: vec![0u8; uv_pitch * uv_h],
                pitch: uv_pitch,
                visible_lines: uv_h,
                visible_pitch: uv_pitch,
                pixel_pitch: 2,
            },
        ])
    } else if format.chroma == VLC_CODEC_NV12 || format.chroma == VLC_CODEC_P010 {
        let bpp = if format.chroma == VLC_CODEC_P010 { 2 } else { 1 };
        let pitch = w * bpp;
        let uv_pitch = uv_w * 2 * bpp;
        Ok(vec![
            Plane {
                data: vec![0u8; pitch * h],
                pitch,
                visible_lines: h,
                visible_pitch: pitch,
                pixel_pitch: bpp,
            },
            Plane {
                data: vec![0u8; uv_pitch * uv_h],
                pitch: uv_pitch,
                visible_lines: uv_h,
                visible_pitch: uv_pitch,
                pixel_pitch: 2 * bpp,
            },
        ])
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported CPU picture chroma {}",
            format.chroma
        )))
    }
}

/// Scratch cache mirroring `copy_cache_t` (`CopyInitCache` / `CopyCleanCache`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CopyCache {
    pub buffer_size: usize,
}

impl CopyCache {
    /// Mirrors `CopyInitCache(cache, width)`.
    pub fn init(width_bytes: u32) -> VlcResult<Self> {
        let size = (width_bytes as usize)
            .checked_next_power_of_two()
            .unwrap_or(width_bytes as usize)
            .max(16);
        Ok(Self { buffer_size: size })
    }

    /// Mirrors `CopyCleanCache`.
    pub fn clean(&mut self) {
        self.buffer_size = 0;
    }
}

/// Mirrors `GetLock`: fetches surface description and acquires a read-only lock.
pub fn get_lock(surface: &D3d9Surface) -> VlcResult<(D3d9SurfaceDesc, usize, Vec<u8>)> {
    surface.lock_readonly()
}

/// Mirrors `Copy420_P_to_P` from `modules/video_chroma/copy.h`.
pub fn copy_420_p_to_p(
    dst: &mut Picture,
    src_data: &[u8],
    src_offsets: [usize; 3],
    src_pitches: [usize; 3],
    height: u32,
    _cache: &CopyCache,
) {
    let h = height as usize;
    for (idx, dst_plane) in dst.planes.iter_mut().take(3).enumerate() {
        let plane_h = if idx == 0 { h } else { h / 2 };
        let lines = plane_h.min(dst_plane.visible_lines);
        let row_bytes = dst_plane.visible_pitch.min(src_pitches[idx]);
        let base = src_offsets[idx];
        for y in 0..lines {
            let s_off = base + y * src_pitches[idx];
            let d_off = y * dst_plane.pitch;
            if s_off + row_bytes <= src_data.len() && d_off + row_bytes <= dst_plane.data.len() {
                dst_plane.data[d_off..d_off + row_bytes]
                    .copy_from_slice(&src_data[s_off..s_off + row_bytes]);
            }
        }
    }
}

/// Mirrors `Copy420_SP_to_P` from `modules/video_chroma/copy.h`.
pub fn copy_420_sp_to_p(
    dst: &mut Picture,
    src_data: &[u8],
    src_offsets: [usize; 2],
    src_pitches: [usize; 2],
    height: u32,
    _cache: &CopyCache,
) {
    if dst.planes.len() < 3 {
        return;
    }
    let h = height as usize;
    {
        let y_plane = &mut dst.planes[0];
        let lines = h.min(y_plane.visible_lines);
        let row_bytes = y_plane.visible_pitch.min(src_pitches[0]);
        for y in 0..lines {
            let s_off = src_offsets[0] + y * src_pitches[0];
            let d_off = y * y_plane.pitch;
            if s_off + row_bytes <= src_data.len() && d_off + row_bytes <= y_plane.data.len() {
                y_plane.data[d_off..d_off + row_bytes]
                    .copy_from_slice(&src_data[s_off..s_off + row_bytes]);
            }
        }
    }

    let uv_lines = (h / 2)
        .min(dst.planes[1].visible_lines)
        .min(dst.planes[2].visible_lines);
    let uv_width = dst.planes[1]
        .visible_pitch
        .min(dst.planes[2].visible_pitch)
        .min(src_pitches[1] / 2);

    let (u_side, v_side) = dst.planes.split_at_mut(2);
    let u_plane = &mut u_side[1];
    let v_plane = &mut v_side[0];

    for y in 0..uv_lines {
        let s_off = src_offsets[1] + y * src_pitches[1];
        let u_off = y * u_plane.pitch;
        let v_off = y * v_plane.pitch;
        for x in 0..uv_width {
            let si = s_off + x * 2;
            if si + 1 < src_data.len()
                && u_off + x < u_plane.data.len()
                && v_off + x < v_plane.data.len()
            {
                u_plane.data[u_off + x] = src_data[si];
                v_plane.data[v_off + x] = src_data[si + 1];
            }
        }
    }
}

/// Mirrors `Copy420_16_SP_to_P` from `modules/video_chroma/copy.h`.
/// Positive `bitshift` shifts right (`sample >> bitshift`), negative shifts left.
pub fn copy_420_16_sp_to_p(
    dst: &mut Picture,
    src_data: &[u8],
    src_offsets: [usize; 2],
    src_pitches: [usize; 2],
    height: u32,
    bitshift: i32,
    _cache: &CopyCache,
) {
    if dst.planes.len() < 3 {
        return;
    }
    let shift_val = |v: u16| -> u16 {
        if bitshift > 0 {
            v.wrapping_shr(bitshift as u32)
        } else if bitshift < 0 {
            v.wrapping_shl((-bitshift) as u32)
        } else {
            v
        }
    };

    let h = height as usize;
    {
        let y_plane = &mut dst.planes[0];
        let lines = h.min(y_plane.visible_lines);
        let row_pixels = (y_plane.visible_pitch / 2).min(src_pitches[0] / 2);
        for y in 0..lines {
            let s_off = src_offsets[0] + y * src_pitches[0];
            let d_off = y * y_plane.pitch;
            for x in 0..row_pixels {
                let si = s_off + x * 2;
                let di = d_off + x * 2;
                if si + 1 < src_data.len() && di + 1 < y_plane.data.len() {
                    let sample = u16::from_le_bytes([src_data[si], src_data[si + 1]]);
                    let shifted = shift_val(sample).to_le_bytes();
                    y_plane.data[di] = shifted[0];
                    y_plane.data[di + 1] = shifted[1];
                }
            }
        }
    }

    let uv_lines = (h / 2)
        .min(dst.planes[1].visible_lines)
        .min(dst.planes[2].visible_lines);
    let uv_pixels = (dst.planes[1].visible_pitch / 2)
        .min(dst.planes[2].visible_pitch / 2)
        .min(src_pitches[1] / 4);

    let (u_side, v_side) = dst.planes.split_at_mut(2);
    let u_plane = &mut u_side[1];
    let v_plane = &mut v_side[0];

    for y in 0..uv_lines {
        let s_off = src_offsets[1] + y * src_pitches[1];
        let u_off = y * u_plane.pitch;
        let v_off = y * v_plane.pitch;
        for x in 0..uv_pixels {
            let si = s_off + x * 4;
            let ui = u_off + x * 2;
            let vi = v_off + x * 2;
            if si + 3 < src_data.len()
                && ui + 1 < u_plane.data.len()
                && vi + 1 < v_plane.data.len()
            {
                let u_sample = u16::from_le_bytes([src_data[si], src_data[si + 1]]);
                let v_sample = u16::from_le_bytes([src_data[si + 2], src_data[si + 3]]);
                let u_bytes = shift_val(u_sample).to_le_bytes();
                let v_bytes = shift_val(v_sample).to_le_bytes();
                u_plane.data[ui] = u_bytes[0];
                u_plane.data[ui + 1] = u_bytes[1];
                v_plane.data[vi] = v_bytes[0];
                v_plane.data[vi + 1] = v_bytes[1];
            }
        }
    }
}

/// Mirrors `Copy420_SP_to_SP` from `modules/video_chroma/copy.h`.
pub fn copy_420_sp_to_sp(
    dst: &mut Picture,
    src_data: &[u8],
    src_offsets: [usize; 2],
    src_pitches: [usize; 2],
    height: u32,
    _cache: &CopyCache,
) {
    let h = height as usize;
    for (idx, dst_plane) in dst.planes.iter_mut().take(2).enumerate() {
        let plane_h = if idx == 0 { h } else { h / 2 };
        let lines = plane_h.min(dst_plane.visible_lines);
        let row_bytes = dst_plane.visible_pitch.min(src_pitches[idx]);
        let base = src_offsets[idx];
        for y in 0..lines {
            let s_off = base + y * src_pitches[idx];
            let d_off = y * dst_plane.pitch;
            if s_off + row_bytes <= src_data.len() && d_off + row_bytes <= dst_plane.data.len() {
                dst_plane.data[d_off..d_off + row_bytes]
                    .copy_from_slice(&src_data[s_off..s_off + row_bytes]);
            }
        }
    }
}

/// Copies 4:2:0 planar 10-bit LSB (`I420_10L`) into 10-bit MSB semi-planar (`P010`)
/// with left shift of 6 bits (used by the internal CPU staging converter).
fn copy_420_16_p_to_sp(dst: &mut Picture, src: &Picture, bitshift: i32) {
    if src.planes.len() < 3 || dst.planes.len() < 2 {
        return;
    }
    let shift_val = |v: u16| -> u16 {
        if bitshift > 0 {
            v.wrapping_shr(bitshift as u32)
        } else if bitshift < 0 {
            v.wrapping_shl((-bitshift) as u32)
        } else {
            v
        }
    };
    let h = src.format.height as usize;
    {
        let src_y = &src.planes[0];
        let dst_y = &mut dst.planes[0];
        let lines = h.min(src_y.visible_lines).min(dst_y.visible_lines);
        let row_pixels = (src_y.visible_pitch / 2).min(dst_y.visible_pitch / 2);
        for y in 0..lines {
            let s_off = y * src_y.pitch;
            let d_off = y * dst_y.pitch;
            for x in 0..row_pixels {
                let si = s_off + x * 2;
                let di = d_off + x * 2;
                if si + 1 < src_y.data.len() && di + 1 < dst_y.data.len() {
                    let s = u16::from_le_bytes([src_y.data[si], src_y.data[si + 1]]);
                    let b = shift_val(s).to_le_bytes();
                    dst_y.data[di] = b[0];
                    dst_y.data[di + 1] = b[1];
                }
            }
        }
    }
    let src_u = &src.planes[1];
    let src_v = &src.planes[2];
    let dst_uv = &mut dst.planes[1];
    let uv_lines = h
        .div_ceil(2)
        .min(src_u.visible_lines)
        .min(src_v.visible_lines)
        .min(dst_uv.visible_lines);
    let uv_pixels = (src_u.visible_pitch / 2)
        .min(src_v.visible_pitch / 2)
        .min(dst_uv.visible_pitch / 4);
    for y in 0..uv_lines {
        let u_off = y * src_u.pitch;
        let v_off = y * src_v.pitch;
        let d_off = y * dst_uv.pitch;
        for x in 0..uv_pixels {
            let ui = u_off + x * 2;
            let vi = v_off + x * 2;
            let di = d_off + x * 4;
            if ui + 1 < src_u.data.len()
                && vi + 1 < src_v.data.len()
                && di + 3 < dst_uv.data.len()
            {
                let u_s = u16::from_le_bytes([src_u.data[ui], src_u.data[ui + 1]]);
                let v_s = u16::from_le_bytes([src_v.data[vi], src_v.data[vi + 1]]);
                let ub = shift_val(u_s).to_le_bytes();
                let vb = shift_val(v_s).to_le_bytes();
                dst_uv.data[di] = ub[0];
                dst_uv.data[di + 1] = ub[1];
                dst_uv.data[di + 2] = vb[0];
                dst_uv.data[di + 3] = vb[1];
            }
        }
    }
}

/// Copies 8-bit planar (`I420`/`YV12`) into 8-bit semi-planar (`NV12`).
fn copy_420_p_to_sp(dst: &mut Picture, src: &Picture) {
    if src.planes.len() < 3 || dst.planes.len() < 2 {
        return;
    }
    let h = src.format.height as usize;
    {
        let src_y = &src.planes[0];
        let dst_y = &mut dst.planes[0];
        let lines = h.min(src_y.visible_lines).min(dst_y.visible_lines);
        let row_bytes = src_y.visible_pitch.min(dst_y.visible_pitch);
        for y in 0..lines {
            let s_off = y * src_y.pitch;
            let d_off = y * dst_y.pitch;
            if s_off + row_bytes <= src_y.data.len() && d_off + row_bytes <= dst_y.data.len() {
                dst_y.data[d_off..d_off + row_bytes]
                    .copy_from_slice(&src_y.data[s_off..s_off + row_bytes]);
            }
        }
    }
    let (u_idx, v_idx) = if src.format.chroma == VLC_CODEC_YV12 {
        (2, 1)
    } else {
        (1, 2)
    };
    let src_u = &src.planes[u_idx];
    let src_v = &src.planes[v_idx];
    let dst_uv = &mut dst.planes[1];
    let uv_lines = h
        .div_ceil(2)
        .min(src_u.visible_lines)
        .min(src_v.visible_lines)
        .min(dst_uv.visible_lines);
    let uv_width = src_u
        .visible_pitch
        .min(src_v.visible_pitch)
        .min(dst_uv.visible_pitch / 2);
    for y in 0..uv_lines {
        let u_off = y * src_u.pitch;
        let v_off = y * src_v.pitch;
        let d_off = y * dst_uv.pitch;
        for x in 0..uv_width {
            let di = d_off + x * 2;
            if u_off + x < src_u.data.len()
                && v_off + x < src_v.data.len()
                && di + 1 < dst_uv.data.len()
            {
                dst_uv.data[di] = src_u.data[u_off + x];
                dst_uv.data[di + 1] = src_v.data[v_off + x];
            }
        }
    }
}

/// CPU chroma staging converter mirroring `CreateFilter(..., "video converter", ...)`.
#[derive(Debug, Clone)]
pub struct CpuChromaFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl CpuChromaFilter {
    /// Creates a staging video converter between supported 4:2:0 CPU chromas.
    pub fn create(fmt_in: &VideoFormat, dst_chroma: VlcFourcc) -> VlcResult<Self> {
        let supported = matches!(
            (fmt_in.chroma, dst_chroma),
            (c, d) if (c == VLC_CODEC_I420 || c == VLC_CODEC_YV12)
                && (d == VLC_CODEC_I420 || d == VLC_CODEC_YV12 || d == VLC_CODEC_NV12)
        ) || (fmt_in.chroma == VLC_CODEC_I420_10L && dst_chroma == VLC_CODEC_P010)
            || (fmt_in.chroma == VLC_CODEC_P010
                && (dst_chroma == VLC_CODEC_I420
                    || dst_chroma == VLC_CODEC_YV12
                    || dst_chroma == VLC_CODEC_NV12))
            || (fmt_in.chroma == VLC_CODEC_I420_10L
                && (dst_chroma == VLC_CODEC_I420
                    || dst_chroma == VLC_CODEC_YV12
                    || dst_chroma == VLC_CODEC_NV12));

        if !supported {
            return Err(VlcError::NotFound(format!(
                "no video converter found for {} -> {dst_chroma}",
                fmt_in.chroma
            )));
        }

        let mut fmt_out = *fmt_in;
        fmt_out.chroma = dst_chroma;
        Ok(Self {
            fmt_in: *fmt_in,
            fmt_out,
        })
    }

    /// Converts `src` into the pre-mapped `staging` picture (`sys->filter->ops->filter_video`).
    pub fn filter_video(&self, src: &Picture, staging: &mut Picture) -> VlcResult<()> {
        let in_c = src.format.chroma;
        let out_c = self.fmt_out.chroma;

        if (in_c == VLC_CODEC_I420 && out_c == VLC_CODEC_YV12)
            || (in_c == VLC_CODEC_YV12 && out_c == VLC_CODEC_I420)
        {
            staging.copy_pixels_from(src);
            staging.swap_uv();
            return Ok(());
        }
        if in_c == out_c {
            staging.copy_pixels_from(src);
            return Ok(());
        }
        if (in_c == VLC_CODEC_I420 || in_c == VLC_CODEC_YV12) && out_c == VLC_CODEC_NV12 {
            copy_420_p_to_sp(staging, src);
            return Ok(());
        }
        if in_c == VLC_CODEC_I420_10L && out_c == VLC_CODEC_P010 {
            copy_420_16_p_to_sp(staging, src, -6);
            return Ok(());
        }
        if in_c == VLC_CODEC_P010 && (out_c == VLC_CODEC_I420 || out_c == VLC_CODEC_YV12) {
            if src.planes.len() >= 2 && staging.planes.len() >= 3 {
                let h = src.format.height as usize;
                let y_plane = &src.planes[0];
                let dy = &mut staging.planes[0];
                let lines = h.min(y_plane.visible_lines).min(dy.visible_lines);
                let px = (y_plane.visible_pitch / 2).min(dy.visible_pitch);
                for y in 0..lines {
                    for x in 0..px {
                        let si = y * y_plane.pitch + x * 2;
                        let di = y * dy.pitch + x;
                        if si + 1 < y_plane.data.len() && di < dy.data.len() {
                            let s = u16::from_le_bytes([y_plane.data[si], y_plane.data[si + 1]]);
                            dy.data[di] = (s >> 8) as u8;
                        }
                    }
                }
                let suv = &src.planes[1];
                let (u_idx, v_idx) = if out_c == VLC_CODEC_YV12 { (2, 1) } else { (1, 2) };
                let uv_lines = h.div_ceil(2).min(suv.visible_lines);
                let uv_px = (suv.visible_pitch / 4)
                    .min(staging.planes[u_idx].visible_pitch)
                    .min(staging.planes[v_idx].visible_pitch);
                for y in 0..uv_lines {
                    for x in 0..uv_px {
                        let si = y * suv.pitch + x * 4;
                        let ui = y * staging.planes[u_idx].pitch + x;
                        let vi = y * staging.planes[v_idx].pitch + x;
                        if si + 3 < suv.data.len()
                            && ui < staging.planes[u_idx].data.len()
                            && vi < staging.planes[v_idx].data.len()
                        {
                            let u = u16::from_le_bytes([suv.data[si], suv.data[si + 1]]);
                            let v = u16::from_le_bytes([suv.data[si + 2], suv.data[si + 3]]);
                            staging.planes[u_idx].data[ui] = (u >> 8) as u8;
                            staging.planes[v_idx].data[vi] = (v >> 8) as u8;
                        }
                    }
                }
            }
            return Ok(());
        }
        if in_c == VLC_CODEC_P010 && out_c == VLC_CODEC_NV12 {
            if src.planes.len() >= 2 && staging.planes.len() >= 2 {
                let h = src.format.height as usize;
                let y_src = &src.planes[0];
                let y_dst = &mut staging.planes[0];
                for y in 0..h.min(y_src.visible_lines).min(y_dst.visible_lines) {
                    let px = (y_src.visible_pitch / 2).min(y_dst.visible_pitch);
                    for x in 0..px {
                        let si = y * y_src.pitch + x * 2;
                        let di = y * y_dst.pitch + x;
                        if si + 1 < y_src.data.len() && di < y_dst.data.len() {
                            let s = u16::from_le_bytes([y_src.data[si], y_src.data[si + 1]]);
                            y_dst.data[di] = (s >> 8) as u8;
                        }
                    }
                }
                let uv_src = &src.planes[1];
                let uv_dst = &mut staging.planes[1];
                for y in 0..h.div_ceil(2).min(uv_src.visible_lines).min(uv_dst.visible_lines) {
                    let cols = (uv_src.visible_pitch / 2).min(uv_dst.visible_pitch);
                    for x in 0..cols {
                        let si = y * uv_src.pitch + x * 2;
                        let di = y * uv_dst.pitch + x;
                        if si + 1 < uv_src.data.len() && di < uv_dst.data.len() {
                            let s = u16::from_le_bytes([uv_src.data[si], uv_src.data[si + 1]]);
                            uv_dst.data[di] = (s >> 8) as u8;
                        }
                    }
                }
            }
            return Ok(());
        }
        if in_c == VLC_CODEC_I420_10L
            && (out_c == VLC_CODEC_I420 || out_c == VLC_CODEC_YV12 || out_c == VLC_CODEC_NV12)
        {
            let mut tmp_p010 = Picture::new_cpu(VideoFormat::new(
                VLC_CODEC_P010,
                src.format.width,
                src.format.height,
            ))?;
            copy_420_16_p_to_sp(&mut tmp_p010, src, -6);
            let sub = CpuChromaFilter::create(&tmp_p010.format, out_c)?;
            return sub.filter_video(&tmp_p010, staging);
        }

        Err(VlcError::Unsupported(format!(
            "unsupported staging conversion {in_c} -> {out_c}"
        )))
    }
}

/// GPU-to-CPU conversion operation mode selected by `D3D9OpenConverter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Dxa9Mode {
    /// `DXA9_YV12`: outputs planar 4:2:0 (`I420`, `YV12`, `I420_10L`).
    Yv12,
    /// `DXA9_NV12`: outputs semi-planar 4:2:0 (`NV12`, `P010`).
    Nv12,
}

/// GPU-to-CPU DXA9 converter (`D3D9OpenConverter` / `D3D9CloseConverter`).
#[derive(Debug, Clone)]
pub struct D3d9GpuToCpuConverter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub mode: Dxa9Mode,
    pub cache: CopyCache,
}

impl D3d9GpuToCpuConverter {
    /// Mirrors `D3D9OpenConverter`.
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat, has_vctx_in: bool) -> VlcResult<Self> {
        if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE && fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B {
            return Err(VlcError::Generic("input chroma is not DXA9/DXA0".into()));
        }
        if !has_vctx_in {
            return Err(VlcError::Generic("missing D3D9 video context".into()));
        }
        if fmt_in.height != fmt_out.height || fmt_in.width != fmt_out.width {
            return Err(VlcError::Generic("dimension mismatch".into()));
        }

        let (mode, pixel_bytes) = if fmt_out.chroma == VLC_CODEC_I420
            || fmt_out.chroma == VLC_CODEC_YV12
        {
            if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE {
                return Err(VlcError::Generic("8-bit planar output requires DXA9".into()));
            }
            (Dxa9Mode::Yv12, 1u32)
        } else if fmt_out.chroma == VLC_CODEC_I420_10L {
            if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B {
                return Err(VlcError::Generic("I420_10L output requires DXA0".into()));
            }
            (Dxa9Mode::Yv12, 2u32)
        } else if fmt_out.chroma == VLC_CODEC_NV12 {
            if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE {
                return Err(VlcError::Generic("NV12 output requires DXA9".into()));
            }
            (Dxa9Mode::Nv12, 1u32)
        } else if fmt_out.chroma == VLC_CODEC_P010 {
            if fmt_in.chroma != VLC_CODEC_D3D9_OPAQUE_10B {
                return Err(VlcError::Generic("P010 output requires DXA0".into()));
            }
            (Dxa9Mode::Nv12, 2u32)
        } else {
            return Err(VlcError::Generic(format!(
                "unsupported output chroma {}",
                fmt_out.chroma
            )));
        };

        let cache = CopyCache::init(fmt_in.width.saturating_mul(pixel_bytes))?;
        Ok(Self {
            fmt_in,
            fmt_out,
            mode,
            cache,
        })
    }

    /// Runs `DXA9_YV12` or `DXA9_NV12` depending on the negotiated mode.
    pub fn convert(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        match self.mode {
            Dxa9Mode::Yv12 => dxa9_yv12(&self.cache, src, dst),
            Dxa9Mode::Nv12 => dxa9_nv12(&self.cache, src, dst),
        }
    }

    /// Allocates a destination CPU picture and converts `src` into it (`VIDEO_FILTER_WRAPPER_CLOSE`).
    pub fn filter_video(&self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = Picture::new_cpu(self.fmt_out)?;
        self.convert(src, &mut dst)?;
        dst.copy_properties_from(src);
        Ok(dst)
    }

    /// Mirrors `D3D9CloseConverter`.
    pub fn close(mut self) {
        self.cache.clean();
    }
}

/// Mirrors `DXA9_YV12`: downloads a D3D9 GPU surface into a planar 4:2:0 CPU picture.
pub fn dxa9_yv12(cache: &CopyCache, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let surface = src
        .surface
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("source picture has no D3D9 surface".into()))?;
    let (desc, lock_pitch, lock_bits) = get_lock(surface)?;

    let res = (|| {
        if desc.format == D3DFMT_YV12 || desc.format == D3DFMT_IMC3 {
            if dst.format.chroma == VLC_CODEC_I420 {
                dst.swap_uv();
            }
            let imc3 = desc.format == D3DFMT_IMC3;
            let chroma_pitch = if imc3 { lock_pitch } else { lock_pitch / 2 };
            let pitch = [lock_pitch, chroma_pitch, chroma_pitch];
            let mut offsets = [
                0,
                pitch[0] * desc.height as usize,
                pitch[0] * desc.height as usize + pitch[1] * desc.height as usize / 2,
            ];
            if imc3 {
                offsets.swap(1, 2);
            }
            copy_420_p_to_p(dst, &lock_bits, offsets, pitch, src.format.height, cache);
            if dst.format.chroma == VLC_CODEC_I420 {
                dst.swap_uv();
            }
            Ok(())
        } else if desc.format == D3DFMT_NV12 || desc.format == D3DFMT_P010 {
            let offsets = [0, lock_pitch * desc.height as usize];
            let pitch = [lock_pitch, lock_pitch];
            let copy_height = desc
                .height
                .min(src.format.y_offset.saturating_add(src.format.visible_height));
            if desc.format == D3DFMT_NV12 {
                copy_420_sp_to_p(dst, &lock_bits, offsets, pitch, copy_height, cache);
            } else {
                copy_420_16_sp_to_p(dst, &lock_bits, offsets, pitch, copy_height, 6, cache);
            }
            if dst.format.chroma == VLC_CODEC_YV12 {
                dst.swap_uv();
            }
            Ok(())
        } else {
            Err(VlcError::Unsupported(format!(
                "Unsupported DXA9 conversion from {} (0x{:08X}) to YV12",
                desc.format, desc.format.0
            )))
        }
    })();

    let _ = surface.unlock();
    res
}

/// Mirrors `DXA9_NV12`: downloads a D3D9 GPU surface into a semi-planar 4:2:0 CPU picture.
pub fn dxa9_nv12(cache: &CopyCache, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let surface = src
        .surface
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("source picture has no D3D9 surface".into()))?;
    let (desc, lock_pitch, lock_bits) = get_lock(surface)?;

    let res = (|| {
        if desc.format == D3DFMT_NV12 || desc.format == D3DFMT_P010 {
            let offsets = [0, lock_pitch * desc.height as usize];
            let pitch = [lock_pitch, lock_pitch];
            let copy_height = desc
                .height
                .min(src.format.y_offset.saturating_add(src.format.visible_height));
            copy_420_sp_to_sp(dst, &lock_bits, offsets, pitch, copy_height, cache);
            Ok(())
        } else {
            Err(VlcError::Unsupported(format!(
                "Unsupported DXA9 conversion from {} (0x{:08X}) to NV12",
                desc.format, desc.format.0
            )))
        }
    })();

    let _ = surface.unlock();
    res
}

/// Mirrors `AllocateCPUtoGPUTexture`.
pub fn allocate_cpu_to_gpu_texture(
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
    vctx_out: &D3d9VideoContext,
) -> VlcResult<Picture> {
    let list: &[VlcFourcc] = if fmt_in.chroma == VLC_CODEC_I420 || fmt_in.chroma == VLC_CODEC_YV12
    {
        &OUTPUT_FORMATS_8
    } else if fmt_in.chroma == VLC_CODEC_I420_10L || fmt_in.chroma == VLC_CODEC_P010 {
        &OUTPUT_FORMATS_10
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported CPU-to-GPU input chroma {}",
            fmt_in.chroma
        )));
    };

    let mut chosen_format = D3DFMT_UNKNOWN;
    let mut chosen_surface = None;

    for &candidate in list {
        if candidate == D3DFMT_UNKNOWN {
            break;
        }
        if let Ok(surf) =
            vctx_out
                .device
                .create_offscreen_plain_surface(fmt_out.width, fmt_out.height, candidate)
        {
            chosen_format = candidate;
            chosen_surface = Some(surf);
            break;
        }
    }

    let surface = chosen_surface.ok_or_else(|| {
        VlcError::NotFound("Failed to find a usable pixel format".into())
    })?;

    let mut fmt_staging = *fmt_out;
    fmt_staging.chroma = chosen_format;
    Ok(Picture::from_d3d9_surface(
        fmt_staging,
        surface,
        Some(vctx_out.clone()),
    ))
}

/// CPU-to-GPU DXA9 converter (`D3D9OpenCPUConverter` / `D3D9CloseCPUConverter`).
#[derive(Debug, Clone)]
pub struct D3d9CpuToGpuConverter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_out: D3d9VideoContext,
    pub filter: Option<CpuChromaFilter>,
    pub staging: Option<Picture>,
}

impl D3d9CpuToGpuConverter {
    /// Mirrors `D3D9OpenCPUConverter`.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        dec_device: &D3d9DecoderDevice,
    ) -> VlcResult<Self> {
        if fmt_out.chroma != VLC_CODEC_D3D9_OPAQUE && fmt_out.chroma != VLC_CODEC_D3D9_OPAQUE_10B
        {
            return Err(VlcError::Generic("output chroma is not DXA9/DXA0".into()));
        }
        if fmt_in.height != fmt_out.height || fmt_in.width != fmt_out.width {
            return Err(VlcError::Generic("dimension mismatch".into()));
        }
        if fmt_in.chroma != VLC_CODEC_I420
            && fmt_in.chroma != VLC_CODEC_YV12
            && fmt_in.chroma != VLC_CODEC_I420_10L
            && fmt_in.chroma != VLC_CODEC_P010
        {
            return Err(VlcError::Generic(format!(
                "unsupported CPU input chroma {}",
                fmt_in.chroma
            )));
        }
        if dec_device.device_type != VLC_DECODER_DEVICE_DXVA2 {
            return Err(VlcError::Generic("incompatible decoder device".into()));
        }

        let mut vctx_out = D3d9VideoContext::new(dec_device.clone(), D3DFMT_UNKNOWN);
        let p_dst = allocate_cpu_to_gpu_texture(&fmt_in, &fmt_out, &vctx_out)?;
        vctx_out.format = p_dst.format.chroma;

        let (filter, staging) = if !fmt_in.is_same_chroma(&p_dst.format) {
            let f = CpuChromaFilter::create(&fmt_in, p_dst.format.chroma)?;
            (Some(f), Some(p_dst))
        } else {
            (None, None)
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_out,
            filter,
            staging,
        })
    }

    /// Mirrors `YV12_D3D9`: uploads `src` pixels into `dst`'s D3D9 surface.
    pub fn yv12_d3d9(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let dst_surface = dst
            .surface
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("destination picture has no D3D9 surface".into()))?;

        if self.filter.is_none() {
            let (_, pitch, mut d3d_buf) = dst_surface.lock_readwrite()?;
            let res = (|| {
                dst.update_planes(&d3d_buf, pitch)?;
                /* The dx/d3d buffer is always allocated as YV12 */
                if dst.format.chroma == VLC_CODEC_I420 {
                    dst.swap_uv();
                }
                dst.copy_pixels_from(src);
                if dst.format.chroma == VLC_CODEC_I420 {
                    dst.swap_uv();
                }
                dst.flatten_planes_into(&mut d3d_buf, pitch);
                Ok(())
            })();
            if res.is_ok() {
                dst_surface.unlock_with_data(&d3d_buf)?;
            } else {
                let _ = dst_surface.unlock();
                return res;
            }
        } else {
            let filter = self.filter.as_ref().ok_or_else(|| {
                VlcError::Generic("missing CPU staging filter".into())
            })?;
            let staging = self.staging.as_mut().ok_or_else(|| {
                VlcError::Generic("missing staging picture".into())
            })?;
            let staging_surface = staging
                .surface
                .clone()
                .ok_or_else(|| VlcError::Generic("staging picture has no surface".into()))?;

            let (_, pitch, mut staging_buf) = staging_surface.lock_readwrite()?;
            let res = (|| {
                staging.update_planes(&staging_buf, pitch)?;
                if staging.format.chroma == VLC_CODEC_I420 {
                    staging.swap_uv();
                }
                filter.filter_video(src, staging)?;
                if staging.format.chroma == VLC_CODEC_I420 {
                    staging.swap_uv();
                }
                staging.flatten_planes_into(&mut staging_buf, pitch);
                Ok(())
            })();
            if res.is_ok() {
                staging_surface.unlock_with_data(&staging_buf)?;
            } else {
                let _ = staging_surface.unlock();
                return res;
            }

            let visible_source = D3d9Rect {
                left: 0,
                top: 0,
                right: dst.format.width,
                bottom: dst.format.height,
            };
            self.vctx_out.device.stretch_rect(
                &staging_surface,
                visible_source,
                &dst_surface,
                visible_source,
            )?;
        }

        // Stop pretending this is a CPU picture
        dst.format.chroma = self.fmt_out.chroma;
        dst.planes.clear();
        Ok(())
    }

    /// Mirrors `YV12_D3D9_Filter`.
    pub fn filter_video(&mut self, src: &Picture) -> VlcResult<Picture> {
        let mut outpic =
            allocate_cpu_to_gpu_texture(&self.fmt_in, &self.fmt_out, &self.vctx_out)?;
        self.yv12_d3d9(src, &mut outpic)?;
        outpic.copy_properties_from(src);
        Ok(outpic)
    }

    /// Mirrors `D3D9CloseCPUConverter`.
    pub fn close(mut self) {
        self.filter = None;
        self.staging = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_converters_validate_chromas_and_dimensions() {
        let opaque_8 = VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, 64, 64);
        let opaque_10 = VideoFormat::new(VLC_CODEC_D3D9_OPAQUE_10B, 64, 64);
        let i420 = VideoFormat::new(VLC_CODEC_I420, 64, 64);
        let i420_10 = VideoFormat::new(VLC_CODEC_I420_10L, 64, 64);
        let nv12 = VideoFormat::new(VLC_CODEC_NV12, 64, 64);
        let p010 = VideoFormat::new(VLC_CODEC_P010, 64, 64);
        let wrong_size = VideoFormat::new(VLC_CODEC_I420, 32, 64);

        assert!(D3d9GpuToCpuConverter::open(opaque_8, i420, false).is_err());
        assert!(D3d9GpuToCpuConverter::open(opaque_8, wrong_size, true).is_err());
        assert!(D3d9GpuToCpuConverter::open(opaque_8, p010, true).is_err());
        assert!(D3d9GpuToCpuConverter::open(opaque_10, i420, true).is_err());

        let conv_yv12 = D3d9GpuToCpuConverter::open(opaque_8, i420, true).unwrap();
        assert_eq!(conv_yv12.mode, Dxa9Mode::Yv12);
        conv_yv12.close();

        let conv_nv12 = D3d9GpuToCpuConverter::open(opaque_8, nv12, true).unwrap();
        assert_eq!(conv_nv12.mode, Dxa9Mode::Nv12);
        conv_nv12.close();

        let conv_p010 = D3d9GpuToCpuConverter::open(opaque_10, p010, true).unwrap();
        assert_eq!(conv_p010.mode, Dxa9Mode::Nv12);
        assert!(D3d9GpuToCpuConverter::open(opaque_10, i420_10, true).is_ok());

        let dev = D3d9DecoderDevice::default();
        assert!(D3d9CpuToGpuConverter::open(i420, opaque_8, &dev).is_ok());
        assert!(D3d9CpuToGpuConverter::open(i420_10, opaque_10, &dev).is_ok());
        assert!(D3d9CpuToGpuConverter::open(nv12, opaque_8, &dev).is_err());
    }

    #[test]
    fn dxa9_yv12_downloads_imc3_and_yv12_to_i420() {
        let w = 4u32;
        let h = 4u32;
        let pitch = 4usize;
        // IMC3 layout: Y (4x4), U (4x2 full pitch), V (4x2 full pitch)
        let mut raw = vec![0u8; pitch * 4 + pitch * 2 + pitch * 2];
        for b in &mut raw[0..16] {
            *b = 0x11;
        }
        // Plane 1 in IMC3 is U
        for row in 0..2 {
            raw[16 + row * pitch..16 + row * pitch + 2].copy_from_slice(&[0x55, 0x55]);
        }
        // Plane 2 in IMC3 is V
        for row in 0..2 {
            raw[24 + row * pitch..24 + row * pitch + 2].copy_from_slice(&[0xAA, 0xAA]);
        }

        let surf = D3d9Surface::from_raw(w, h, D3DFMT_IMC3, pitch, raw).unwrap();
        let src = Picture::from_d3d9_surface(VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, w, h), surf, None);
        let conv = D3d9GpuToCpuConverter::open(
            src.format,
            VideoFormat::new(VLC_CODEC_I420, w, h),
            true,
        )
        .unwrap();

        let out = conv.filter_video(&src).unwrap();
        assert_eq!(out.planes[0].data, vec![0x11u8; 16]);
        // Output is I420: plane 1 = U (0x55), plane 2 = V (0xAA)
        assert_eq!(out.planes[1].data, vec![0x55u8; 4]);
        assert_eq!(out.planes[2].data, vec![0xAAu8; 4]);

        // YV12 layout: Y (4x4), V (2x2 half pitch), U (2x2 half pitch)
        let mut raw_yv12 = vec![0u8; pitch * 4 + (pitch / 2) * 2 + (pitch / 2) * 2];
        raw_yv12[0..16].fill(0x22);
        raw_yv12[16..20].fill(0xBB); // V
        raw_yv12[20..24].fill(0x44); // U
        let surf_yv12 = D3d9Surface::from_raw(w, h, D3DFMT_YV12, pitch, raw_yv12).unwrap();
        let src_yv12 = Picture::from_d3d9_surface(
            VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, w, h),
            surf_yv12,
            None,
        );
        let out_yv12 = conv.filter_video(&src_yv12).unwrap();
        assert_eq!(out_yv12.planes[0].data, vec![0x22u8; 16]);
        assert_eq!(out_yv12.planes[1].data, vec![0x44u8; 4]);
        assert_eq!(out_yv12.planes[2].data, vec![0xBBu8; 4]);
    }

    #[test]
    fn dxa9_p010_and_nv12_conversions() {
        let w = 4u32;
        let h = 2u32;
        let pitch = 8usize;
        // P010: Y = 0x0200 << 6 = 0x8000, U = 0x0100 << 6 = 0x4000, V = 0x0300 << 6 = 0xC000
        let mut raw = Vec::new();
        for _ in 0..(w * h) {
            raw.extend_from_slice(&0x8000u16.to_le_bytes());
        }
        for _ in 0..(w / 2) {
            raw.extend_from_slice(&0x4000u16.to_le_bytes());
            raw.extend_from_slice(&0xC000u16.to_le_bytes());
        }

        let surf = D3d9Surface::from_raw(w, h, D3DFMT_P010, pitch, raw).unwrap();
        let src = Picture::from_d3d9_surface(
            VideoFormat::new(VLC_CODEC_D3D9_OPAQUE_10B, w, h),
            surf,
            None,
        );

        let conv_planar = D3d9GpuToCpuConverter::open(
            src.format,
            VideoFormat::new(VLC_CODEC_I420_10L, w, h),
            true,
        )
        .unwrap();
        let out_10l = conv_planar.filter_video(&src).unwrap();
        assert_eq!(&out_10l.planes[0].data[0..2], &0x0200u16.to_le_bytes());
        assert_eq!(&out_10l.planes[1].data[0..2], &0x0100u16.to_le_bytes());
        assert_eq!(&out_10l.planes[2].data[0..2], &0x0300u16.to_le_bytes());

        let conv_sp = D3d9GpuToCpuConverter::open(
            src.format,
            VideoFormat::new(VLC_CODEC_P010, w, h),
            true,
        )
        .unwrap();
        let out_p010 = conv_sp.filter_video(&src).unwrap();
        assert_eq!(&out_p010.planes[0].data[0..2], &0x8000u16.to_le_bytes());
        assert_eq!(&out_p010.planes[1].data[0..4], &[0x00, 0x40, 0x00, 0xC0]);
    }

    #[test]
    fn cpu_to_gpu_direct_and_staging_upload() {
        let w = 4u32;
        let h = 4u32;
        let mut src = Picture::new_cpu(VideoFormat::new(VLC_CODEC_I420, w, h)).unwrap();
        src.planes[0].data.fill(0x20);
        src.planes[1].data.fill(0x40);
        src.planes[2].data.fill(0x80);
        src.date = vlc_tick_from_ms(42);

        // Direct path: device supports I420 -> filter is None
        let dev_i420 = D3d9DecoderDevice::with_supported_formats(vec![D3DFMT_I420]);
        let mut direct = D3d9CpuToGpuConverter::open(
            src.format,
            VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, w, h),
            &dev_i420,
        )
        .unwrap();
        assert!(direct.filter.is_none());
        let gpu_direct = direct.filter_video(&src).unwrap();
        assert_eq!(gpu_direct.format.chroma, VLC_CODEC_D3D9_OPAQUE);
        assert!(gpu_direct.planes.is_empty());
        assert_eq!(gpu_direct.date, vlc_tick_from_ms(42));
        let (desc, _, data) = gpu_direct.surface.as_ref().unwrap().lock_readonly().unwrap();
        assert_eq!(desc.format, D3DFMT_I420);
        assert_eq!(&data[0..16], &[0x20u8; 16]);
        // Direct path swaps UV for I420 because D3D9 buffer is always packed as YV12 (Y, V, U).
        assert_eq!(&data[16..20], &[0x80u8; 4]);
        assert_eq!(&data[20..24], &[0x40u8; 4]);
        gpu_direct.surface.as_ref().unwrap().unlock().unwrap();

        // Staging + StretchRect path: device only supports NV12 -> converts I420 -> NV12
        let dev_nv12 = D3d9DecoderDevice::with_supported_formats(vec![D3DFMT_NV12]);
        let mut staged = D3d9CpuToGpuConverter::open(
            src.format,
            VideoFormat::new(VLC_CODEC_D3D9_OPAQUE, w, h),
            &dev_nv12,
        )
        .unwrap();
        assert!(staged.filter.is_some());
        let gpu_staged = staged.filter_video(&src).unwrap();
        let (desc2, _, data2) = gpu_staged.surface.as_ref().unwrap().lock_readonly().unwrap();
        assert_eq!(desc2.format, D3DFMT_NV12);
        assert_eq!(&data2[0..16], &[0x20u8; 16]);
        assert_eq!(&data2[16..24], &[0x40, 0x80, 0x40, 0x80, 0x40, 0x80, 0x40, 0x80]);
        gpu_staged.surface.as_ref().unwrap().unlock().unwrap();
    }
}
