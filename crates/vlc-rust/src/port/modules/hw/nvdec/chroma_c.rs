//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/chroma.c`
//! (NVDEC/CUDA chroma conversion filter).
//!
//! Upstream provenance:
//! - Source file: `modules/hw/nvdec/chroma.c` (plus inline definitions from
//!   `modules/hw/nvdec/nvdec_fmt.h`, `modules/hw/nvdec/nvdec_priv.h`, and
//!   `include/vlc_chroma_probe.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN — Steve Lhomme.
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::cmp::min;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream VLC FourCC chroma constants (`include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

/// NVDEC opaque 4:2:0 8-bit surface (`'N','V','D','8'`).
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");
/// NVDEC opaque 4:2:0 10-bit surface (`'N','V','D','0'`).
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");
/// NVDEC opaque 4:2:0 16-bit surface (`'N','V','D','6'`).
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");
/// NVDEC opaque 4:4:4 8-bit surface (`'N','V','4','8'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");
/// NVDEC opaque 4:4:4 16-bit surface (`'N','V','4','6'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

/// Semi-planar 2-plane Y/UV 4:2:0 (`'N','V','1','2'`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Semi-planar 2-plane Y/UV 4:2:0 10-bit MSB little-endian (`'P','0','1','0'`).
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
/// Semi-planar 2-plane Y/UV 4:2:0 16-bit little-endian (`'P','0','1','6'`).
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
/// Planar YUV 4:4:4 8-bit (`'I','4','4','4'`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// Planar YUV 4:4:4 16-bit little-endian (`'I','4','F','L'`).
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
/// Planar YUVA 4:4:4:4 8-bit (`'Y','U','V','A'`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

// ---------------------------------------------------------------------------
// Module metadata (`vlc_module_begin` / `vlc_module_end`)
// ---------------------------------------------------------------------------

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "CUDA converter";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "CUDA/NVDEC Chroma Converter filter";
/// Video converter capability score (`set_callback_video_converter(OpenCUDAToCPU, 10)`).
pub const VIDEO_CONVERTER_SCORE: u32 = 10;
/// Chroma probe capability score (`set_callback_chroma_conv_probe(ProbeChroma)`).
pub const CHROMA_PROBE_SCORE: u32 = 100;
/// Cost factor registered by `ProbeChroma` for GPU-to-CPU CUDA transfers.
pub const NVDEC_CUDA_COPY_COST_FACTOR: f32 = 1.1;

// ---------------------------------------------------------------------------
// NVDEC format mapping (`modules/hw/nvdec/nvdec_fmt.h`)
// ---------------------------------------------------------------------------

/// Maps an NVDEC opaque FourCC to its primary CPU planar/semi-planar chroma.
///
/// Mirrors `NVDECToVlcChroma(vlc_fourcc_t chroma)` in `nvdec_fmt.h`.
/// Returns `None` for non-NVDEC chromas (corresponding to `0` in C).
pub const fn nvdec_to_vlc_chroma(chroma: VlcFourcc) -> Option<VlcFourcc> {
    match chroma {
        VLC_CODEC_NVDEC_OPAQUE => Some(VLC_CODEC_NV12),
        VLC_CODEC_NVDEC_OPAQUE_10B => Some(VLC_CODEC_P010),
        VLC_CODEC_NVDEC_OPAQUE_16B => Some(VLC_CODEC_P016),
        VLC_CODEC_NVDEC_OPAQUE_444 => Some(VLC_CODEC_I444),
        VLC_CODEC_NVDEC_OPAQUE_444_16B => Some(VLC_CODEC_I444_16L),
        _ => None,
    }
}

/// Returns `true` if `fourcc` is a supported NVDEC opaque chroma.
///
/// Mirrors `is_nvdec_opaque(vlc_fourcc_t fourcc)` in `nvdec_fmt.h`.
pub const fn is_nvdec_opaque(fourcc: VlcFourcc) -> bool {
    nvdec_to_vlc_chroma(fourcc).is_some()
}

// ---------------------------------------------------------------------------
// Chroma probing (`ProbeChroma`)
// ---------------------------------------------------------------------------

/// Chroma conversion entry (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost_factor: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Populates `vec` with all NVDEC-to-CPU chroma conversions supported by this
/// filter. Mirrors `ProbeChroma(vlc_chroma_conv_vec *vec)`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    let entries = [
        (VLC_CODEC_NVDEC_OPAQUE, VLC_CODEC_NV12),
        (VLC_CODEC_NVDEC_OPAQUE_10B, VLC_CODEC_P010),
        (VLC_CODEC_NVDEC_OPAQUE_16B, VLC_CODEC_P016),
        (VLC_CODEC_NVDEC_OPAQUE_444, VLC_CODEC_I444),
        (VLC_CODEC_NVDEC_OPAQUE_444, VLC_CODEC_YUVA),
        (VLC_CODEC_NVDEC_OPAQUE_444_16B, VLC_CODEC_I444_16L),
    ];

    for (in_chroma, out_chroma) in entries {
        vec.push(ChromaConvEntry {
            cost_factor: NVDEC_CUDA_COPY_COST_FACTOR,
            in_chroma,
            out_chroma,
        });
    }
}

// ---------------------------------------------------------------------------
// Video format, planes, pictures, and NVDEC context types
// ---------------------------------------------------------------------------

/// Video format description (`video_format_t` subset needed by `chroma.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer of `pitch * visible_lines` bytes.
    pub fn new(pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        let len = pitch.saturating_mul(visible_lines);
        Self {
            pixels: vec![0u8; len],
            pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Timing and ancillary properties copied by `picture_CopyProperties`.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureProperties {
    pub date: VlcTick,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub meta: VlcMeta,
}

impl Default for PictureProperties {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: true,
            b_top_field_first: false,
            i_nb_fields: 2,
            meta: VlcMeta::new(),
        }
    }
}

/// NVDEC picture context attached to GPU source frames (`pic_context_nvdec_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct NvdecPicContext {
    pub device_ptr: u64,
    pub buffer_pitch: usize,
    pub buffer_height: usize,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub properties: PictureProperties,
    pub nvdec_ctx: Option<NvdecPicContext>,
}

impl Picture {
    /// Allocates a host picture with plane geometry derived from `format`.
    ///
    /// Mirrors `filter_NewPicture(p_filter)` for the chromas produced by
    /// `NVDECToVlcChroma` plus `VLC_CODEC_YUVA`.
    pub fn new_host_for_format(format: &VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;

        let planes = match format.chroma {
            VLC_CODEC_NV12 => {
                // Y plane (1 byte/sample) + interleaved UV plane (half height).
                let uv_h = h.div_ceil(2);
                vec![Plane::new(w, h, w), Plane::new(w, uv_h, w)]
            }
            VLC_CODEC_P010 | VLC_CODEC_P016 => {
                // Y plane (2 bytes/sample) + interleaved UV plane (half height).
                let pitch = w.checked_mul(2).ok_or(VlcError::NoMem)?;
                let uv_h = h.div_ceil(2);
                vec![Plane::new(pitch, h, pitch), Plane::new(pitch, uv_h, pitch)]
            }
            VLC_CODEC_I444 => {
                vec![
                    Plane::new(w, h, w),
                    Plane::new(w, h, w),
                    Plane::new(w, h, w),
                ]
            }
            VLC_CODEC_YUVA => {
                vec![
                    Plane::new(w, h, w),
                    Plane::new(w, h, w),
                    Plane::new(w, h, w),
                    Plane::new(w, h, w),
                ]
            }
            VLC_CODEC_I444_16L => {
                let pitch = w.checked_mul(2).ok_or(VlcError::NoMem)?;
                vec![
                    Plane::new(pitch, h, pitch),
                    Plane::new(pitch, h, pitch),
                    Plane::new(pitch, h, pitch),
                ]
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported host chroma for NVDEC filter: {other}"
                )));
            }
        };

        Ok(Self {
            format: format.clone(),
            planes,
            properties: PictureProperties::default(),
            nvdec_ctx: None,
        })
    }

    /// Mirrors `picture_CopyProperties(dst, src)`.
    pub fn copy_properties_from(&mut self, src: &Picture) {
        self.properties = src.properties.clone();
    }
}

/// Video context type tag (`vlc_video_context_GetType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoContextType {
    Nvdec,
    Other(u32),
}

/// Decoder device type tag (`vlc_decoder_device.type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    Nvdec,
    Other(u32),
}

// ---------------------------------------------------------------------------
// Safe CUDA driver abstraction (`ffnvcodec` / `nvdec_priv.h`)
// ---------------------------------------------------------------------------

/// Opaque CUDA context handle (`CUcontext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CudaContextHandle(pub u64);

/// Opaque CUDA stream handle (`CUstream`, `0` = default stream).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CudaStreamHandle(pub u64);

/// CUDA memory kind (`CUmemorytype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CudaMemoryType {
    Host,
    Device,
    Array,
    Unified,
}

/// 2D device-to-host memory copy descriptor (`CUDA_MEMCPY2D`).
#[derive(Debug)]
pub struct CudaMemcpy2D<'a> {
    pub src_memory_type: CudaMemoryType,
    pub src_device: u64,
    pub src_y: usize,
    pub src_pitch: usize,
    pub dst_memory_type: CudaMemoryType,
    pub dst_host: &'a mut [u8],
    pub dst_pitch: usize,
    pub width_in_bytes: usize,
    pub height: usize,
}

/// Safe trait modeling the `CudaFunctions` dispatch table used by `chroma.c`.
pub trait CudaBackend {
    fn cu_ctx_push_current(&mut self, ctx: CudaContextHandle) -> Result<(), i32>;
    fn cu_ctx_pop_current(&mut self) -> Result<CudaContextHandle, i32>;
    fn cu_memcpy_2d_async(
        &mut self,
        copy: &mut CudaMemcpy2D<'_>,
        stream: CudaStreamHandle,
    ) -> Result<(), i32>;
    fn cu_stream_synchronize(&mut self, stream: CudaStreamHandle) -> Result<(), i32>;

    fn cu_get_error_name(&self, err: i32) -> &'static str {
        match err {
            0 => "CUDA_SUCCESS",
            1 => "CUDA_ERROR_INVALID_VALUE",
            2 => "CUDA_ERROR_OUT_OF_MEMORY",
            3 => "CUDA_ERROR_NOT_INITIALIZED",
            201 => "CUDA_ERROR_INVALID_CONTEXT",
            400 => "CUDA_ERROR_INVALID_HANDLE",
            700 => "CUDA_ERROR_ILLEGAL_ADDRESS",
            _ => "CUDA_ERROR_UNKNOWN",
        }
    }

    fn cu_get_error_string(&self, err: i32) -> &'static str {
        match err {
            0 => "no error",
            1 => "invalid argument",
            2 => "out of memory",
            3 => "initialization error",
            201 => "invalid device context",
            400 => "invalid resource handle",
            700 => "an illegal memory access was encountered",
            _ => "unknown CUDA error",
        }
    }
}

/// Checks a CUDA driver status and formats `CudaCheckErr`-style diagnostics.
pub fn cuda_check_err<B: CudaBackend + ?Sized>(
    backend: &B,
    res: Result<(), i32>,
    func_name: &str,
) -> VlcResult<()> {
    match res {
        Ok(()) => Ok(()),
        Err(code) => {
            let err_name = backend.cu_get_error_name(code);
            let err_str = backend.cu_get_error_string(code);
            Err(VlcError::Generic(format!(
                "{func_name} failed: {err_str} ({err_name})"
            )))
        }
    }
}

/// NVDEC decoder device state (`decoder_device_nvdec_t` + `vlc_decoder_device`).
#[derive(Debug)]
pub struct NvdecDecoderDevice<B: CudaBackend> {
    pub device_type: DecoderDeviceType,
    pub cu_ctx: CudaContextHandle,
    pub cuda: B,
}

impl<B: CudaBackend> NvdecDecoderDevice<B> {
    pub fn new(cu_ctx: CudaContextHandle, cuda: B) -> Self {
        Self {
            device_type: DecoderDeviceType::Nvdec,
            cu_ctx,
            cuda,
        }
    }

    /// Mirrors `GetNVDECOpaqueDevice(vlc_decoder_device *device)`.
    pub fn as_nvdec_device(&self) -> Option<(&CudaContextHandle, &B)> {
        if self.device_type == DecoderDeviceType::Nvdec {
            Some((&self.cu_ctx, &self.cuda))
        } else {
            None
        }
    }
}

/// Input video context (`vlc_video_context`) holding the NVDEC decoder device.
#[derive(Debug)]
pub struct VideoContext<B: CudaBackend> {
    pub context_type: VideoContextType,
    pub device: NvdecDecoderDevice<B>,
}

impl<B: CudaBackend> VideoContext<B> {
    pub fn new_nvdec(cu_ctx: CudaContextHandle, cuda: B) -> Self {
        Self {
            context_type: VideoContextType::Nvdec,
            device: NvdecDecoderDevice::new(cu_ctx, cuda),
        }
    }
}

/// Filter configuration passed to `open_cuda_to_cpu` (`filter_t` setup fields).
#[derive(Debug)]
pub struct NvdecFilterConfig<B: CudaBackend> {
    pub vctx_in: Option<VideoContext<B>>,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

/// Active CUDA-to-CPU chroma conversion filter (`filter_t` + `filter_ops`).
#[derive(Debug)]
pub struct CudaToCpuFilter<B: CudaBackend> {
    pub vctx_in: VideoContext<B>,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl<B: CudaBackend> fmt::Display for CudaToCpuFilter<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({} -> {}, {}x{})",
            MODULE_SHORTNAME,
            self.fmt_in.chroma,
            self.fmt_out.chroma,
            self.fmt_out.width,
            self.fmt_out.height
        )
    }
}

/// Validates input/output formats and opens the CUDA-to-CPU converter filter.
///
/// Mirrors `OpenCUDAToCPU(filter_t *p_filter)` in `modules/hw/nvdec/chroma.c`.
pub fn open_cuda_to_cpu<B: CudaBackend>(
    config: NvdecFilterConfig<B>,
) -> VlcResult<CudaToCpuFilter<B>> {
    let vctx_in = config.vctx_in.ok_or_else(|| {
        VlcError::Generic("missing input video context for NVDEC chroma converter".into())
    })?;

    if vctx_in.context_type != VideoContextType::Nvdec {
        return Err(VlcError::Generic(
            "input video context is not VLC_VIDEO_CONTEXT_NVDEC".into(),
        ));
    }

    if vctx_in.device.device_type != DecoderDeviceType::Nvdec {
        return Err(VlcError::Generic(
            "decoder device is not VLC_DECODER_DEVICE_NVDEC".into(),
        ));
    }

    let outfcc = nvdec_to_vlc_chroma(config.fmt_in.chroma).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "input chroma {} is not an NVDEC opaque format",
            config.fmt_in.chroma
        ))
    })?;

    let is_444_to_yuva = config.fmt_in.chroma == VLC_CODEC_NVDEC_OPAQUE_444
        && config.fmt_out.chroma == VLC_CODEC_YUVA;

    if config.fmt_out.chroma != outfcc && !is_444_to_yuva {
        return Err(VlcError::Generic(format!(
            "incompatible output chroma {} for NVDEC input {} (expected {} or YUVA for 4:4:4)",
            config.fmt_out.chroma, config.fmt_in.chroma, outfcc
        )));
    }

    Ok(CudaToCpuFilter {
        vctx_in,
        fmt_in: config.fmt_in,
        fmt_out: config.fmt_out,
    })
}

impl<B: CudaBackend> CudaToCpuFilter<B> {
    /// Copies an NVDEC GPU-resident picture into a newly allocated host picture.
    ///
    /// Mirrors `FilterCUDAToCPU(filter_t *p_filter, picture_t *src)` in
    /// `modules/hw/nvdec/chroma.c`, including:
    /// - YUVA alpha plane (`i_plane == 3`) filled with `0xFF`
    /// - `WidthInBytes = min(srcpic.buffer_pitch, dst.planes[0].pitch)`
    /// - `Height = min(srcpic.buffer_height, plane.visible_lines)`
    /// - `srcY` incremented by `srcpic.buffer_height` per copied plane
    /// - Unconditional `cuStreamSynchronize` + `cuCtxPopCurrent` cleanup before
    ///   returning/dropping `src`.
    pub fn filter_cuda_to_cpu(&mut self, src: Picture) -> VlcResult<Picture> {
        let mut dst = Picture::new_host_for_format(&self.fmt_out)?;

        let srcpic = src.nvdec_ctx.ok_or_else(|| {
            VlcError::InvalidArg("source picture is missing NVDEC picture context".into())
        })?;

        let cu_ctx = self.vctx_in.device.cu_ctx;
        let cuda = &mut self.vctx_in.device.cuda;

        let push_raw = cuda.cu_ctx_push_current(cu_ctx);
        cuda_check_err(cuda, push_raw, "cuCtxPushCurrent")?;

        let dst_plane0_pitch = dst.planes.first().map(|p| p.pitch).unwrap_or(0);
        let dst_chroma = dst.format.chroma;

        let mut copy_res: VlcResult<()> = Ok(());
        let mut src_y: usize = 0;

        for (i_plane, plane) in dst.planes.iter_mut().enumerate() {
            if dst_chroma == VLC_CODEC_YUVA && i_plane == 3 {
                let fill_len = plane
                    .pitch
                    .saturating_mul(plane.visible_lines)
                    .min(plane.pixels.len());
                plane.pixels[..fill_len].fill(0xFF);
                continue;
            }

            let width_in_bytes = min(srcpic.buffer_pitch, dst_plane0_pitch);
            let height = min(srcpic.buffer_height, plane.visible_lines);
            let dst_pitch = plane.pitch;

            let mut cu_cpy = CudaMemcpy2D {
                src_memory_type: CudaMemoryType::Device,
                src_device: srcpic.device_ptr,
                src_y,
                src_pitch: srcpic.buffer_pitch,
                dst_memory_type: CudaMemoryType::Host,
                dst_host: &mut plane.pixels,
                dst_pitch,
                width_in_bytes,
                height,
            };

            let copy_raw = cuda.cu_memcpy_2d_async(&mut cu_cpy, CudaStreamHandle(0));
            let res = cuda_check_err(cuda, copy_raw, "cuMemcpy2DAsync");
            if let Err(err) = res {
                copy_res = Err(err);
                break;
            }

            src_y = src_y.saturating_add(srcpic.buffer_height);
        }

        if copy_res.is_ok() {
            dst.copy_properties_from(&src);
        }

        // Always synchronize the CUDA stream before releasing `src`, as pending
        // async copies may still be active even if a subsequent call failed.
        let sync_raw = cuda.cu_stream_synchronize(CudaStreamHandle(0));
        let sync_res = cuda_check_err(cuda, sync_raw, "cuStreamSynchronize");
        let final_res = copy_res.and(sync_res);

        let pop_raw = cuda.cu_ctx_pop_current().map(|_| ());
        let _ = cuda_check_err(cuda, pop_raw, "cuCtxPopCurrent");

        drop(src);
        final_res?;
        Ok(dst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockCuda {
        device_mem: HashMap<u64, Vec<u8>>,
        push_count: usize,
        pop_count: usize,
        sync_count: usize,
        fail_on_copy_call: Option<usize>,
        copy_calls: usize,
        fail_sync: bool,
    }

    impl CudaBackend for MockCuda {
        fn cu_ctx_push_current(&mut self, _ctx: CudaContextHandle) -> Result<(), i32> {
            self.push_count += 1;
            Ok(())
        }

        fn cu_ctx_pop_current(&mut self) -> Result<CudaContextHandle, i32> {
            self.pop_count += 1;
            Ok(CudaContextHandle(0))
        }

        fn cu_memcpy_2d_async(
            &mut self,
            copy: &mut CudaMemcpy2D<'_>,
            _stream: CudaStreamHandle,
        ) -> Result<(), i32> {
            self.copy_calls += 1;
            if self.fail_on_copy_call == Some(self.copy_calls) {
                return Err(700); // CUDA_ERROR_ILLEGAL_ADDRESS
            }

            let src_buf = self.device_mem.get(&copy.src_device).ok_or(1)?;
            for row in 0..copy.height {
                let src_off = (copy.src_y + row) * copy.src_pitch;
                let dst_off = row * copy.dst_pitch;
                let n = copy.width_in_bytes;
                let src_slice = src_buf.get(src_off..src_off + n).ok_or(1)?;
                let dst_slice = copy.dst_host.get_mut(dst_off..dst_off + n).ok_or(1)?;
                dst_slice.copy_from_slice(src_slice);
            }
            Ok(())
        }

        fn cu_stream_synchronize(&mut self, _stream: CudaStreamHandle) -> Result<(), i32> {
            self.sync_count += 1;
            if self.fail_sync {
                Err(700)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn test_nvdec_chroma_mapping_and_probe() {
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE),
            Some(VLC_CODEC_NV12)
        );
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_10B),
            Some(VLC_CODEC_P010)
        );
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_16B),
            Some(VLC_CODEC_P016)
        );
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_444),
            Some(VLC_CODEC_I444)
        );
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_444_16B),
            Some(VLC_CODEC_I444_16L)
        );
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NV12), None);
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_10B));
        assert!(!is_nvdec_opaque(VLC_CODEC_YUVA));

        let mut entries = Vec::new();
        probe_chroma(&mut entries);
        assert_eq!(entries.len(), 6);
        assert!(entries.iter().all(|e| (e.cost_factor - 1.1).abs() < 1e-6));
        assert!(entries.contains(&ChromaConvEntry {
            cost_factor: 1.1,
            in_chroma: VLC_CODEC_NVDEC_OPAQUE_444,
            out_chroma: VLC_CODEC_YUVA,
        }));
    }

    #[test]
    fn test_open_cuda_to_cpu_validation() {
        // Rejects non-NVDEC video context.
        let bad_ctx = NvdecFilterConfig {
            vctx_in: Some(VideoContext {
                context_type: VideoContextType::Other(1),
                device: NvdecDecoderDevice::new(CudaContextHandle(1), MockCuda::default()),
            }),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 4),
            fmt_out: VideoFormat::new(VLC_CODEC_NV12, 4, 4),
        };
        assert!(open_cuda_to_cpu(bad_ctx).is_err());

        // Rejects mismatched output chroma.
        let mismatch = NvdecFilterConfig {
            vctx_in: Some(VideoContext::new_nvdec(
                CudaContextHandle(1),
                MockCuda::default(),
            )),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 4),
            fmt_out: VideoFormat::new(VLC_CODEC_P010, 4, 4),
        };
        assert!(open_cuda_to_cpu(mismatch).is_err());

        // Accepts NVDEC_OPAQUE_444 -> YUVA special case.
        let ok_yuva = NvdecFilterConfig {
            vctx_in: Some(VideoContext::new_nvdec(
                CudaContextHandle(1),
                MockCuda::default(),
            )),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE_444, 4, 4),
            fmt_out: VideoFormat::new(VLC_CODEC_YUVA, 4, 4),
        };
        assert!(open_cuda_to_cpu(ok_yuva).is_ok());
    }

    #[test]
    fn test_filter_cuda_to_cpu_nv12_and_yuva_alpha() {
        // 4x2 frame stored in device buffer with pitch=8, buffer_height=4.
        let pitch = 8usize;
        let buf_h = 4usize;
        let mut dev_buf = vec![0u8; pitch * buf_h * 2];
        // Plane 0 (Y) rows 0..2
        dev_buf[0..4].copy_from_slice(&[10, 11, 12, 13]);
        dev_buf[pitch..pitch + 4].copy_from_slice(&[20, 21, 22, 23]);
        // Plane 1 (UV) starts at srcY = buf_h
        dev_buf[buf_h * pitch..buf_h * pitch + 4].copy_from_slice(&[100, 101, 102, 103]);

        let mut cuda = MockCuda::default();
        cuda.device_mem.insert(42, dev_buf);

        let mut filter = open_cuda_to_cpu(NvdecFilterConfig {
            vctx_in: Some(VideoContext::new_nvdec(CudaContextHandle(7), cuda)),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 2),
            fmt_out: VideoFormat::new(VLC_CODEC_NV12, 4, 2),
        })
        .unwrap();

        let mut src = Picture {
            format: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 2),
            planes: Vec::new(),
            properties: PictureProperties {
                pts: vlc_tick_from_ms(33),
                ..Default::default()
            },
            nvdec_ctx: Some(NvdecPicContext {
                device_ptr: 42,
                buffer_pitch: pitch,
                buffer_height: buf_h,
            }),
        };
        src.properties.meta.set("title", "nvdec-frame");

        let dst = filter.filter_cuda_to_cpu(src).unwrap();
        assert_eq!(dst.planes[0].pixels, vec![10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(dst.planes[1].pixels, vec![100, 101, 102, 103]);
        assert_eq!(dst.properties.pts, vlc_tick_from_ms(33));
        assert_eq!(dst.properties.meta.get("title"), Some("nvdec-frame"));
        assert_eq!(filter.vctx_in.device.cuda.push_count, 1);
        assert_eq!(filter.vctx_in.device.cuda.sync_count, 1);
        assert_eq!(filter.vctx_in.device.cuda.pop_count, 1);

        // Verify YUVA alpha plane (plane 3) is filled with 0xFF without calling CUDA copy.
        let mut cuda444 = MockCuda::default();
        cuda444.device_mem.insert(99, vec![0x5Au8; 4 * 2 * 3]);
        let mut filter_yuva = open_cuda_to_cpu(NvdecFilterConfig {
            vctx_in: Some(VideoContext::new_nvdec(CudaContextHandle(8), cuda444)),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE_444, 4, 2),
            fmt_out: VideoFormat::new(VLC_CODEC_YUVA, 4, 2),
        })
        .unwrap();

        let src_444 = Picture {
            format: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE_444, 4, 2),
            planes: Vec::new(),
            properties: PictureProperties::default(),
            nvdec_ctx: Some(NvdecPicContext {
                device_ptr: 99,
                buffer_pitch: 4,
                buffer_height: 2,
            }),
        };
        let dst_yuva = filter_yuva.filter_cuda_to_cpu(src_444).unwrap();
        assert_eq!(dst_yuva.planes.len(), 4);
        assert_eq!(dst_yuva.planes[0].pixels, vec![0x5A; 8]);
        assert_eq!(dst_yuva.planes[3].pixels, vec![0xFF; 8]);
        assert_eq!(filter_yuva.vctx_in.device.cuda.copy_calls, 3);
    }

    #[test]
    fn test_filter_cuda_to_cpu_synchronizes_and_pops_on_error() {
        let mut cuda = MockCuda {
            fail_on_copy_call: Some(2),
            ..Default::default()
        };
        cuda.device_mem.insert(1, vec![1u8; 4 * 2 * 2]);

        let mut filter = open_cuda_to_cpu(NvdecFilterConfig {
            vctx_in: Some(VideoContext::new_nvdec(CudaContextHandle(9), cuda)),
            fmt_in: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 2),
            fmt_out: VideoFormat::new(VLC_CODEC_NV12, 4, 2),
        })
        .unwrap();

        let src = Picture {
            format: VideoFormat::new(VLC_CODEC_NVDEC_OPAQUE, 4, 2),
            planes: Vec::new(),
            properties: PictureProperties::default(),
            nvdec_ctx: Some(NvdecPicContext {
                device_ptr: 1,
                buffer_pitch: 4,
                buffer_height: 2,
            }),
        };

        let err = filter.filter_cuda_to_cpu(src).unwrap_err();
        assert!(err.to_string().contains("cuMemcpy2DAsync failed"));
        assert_eq!(filter.vctx_in.device.cuda.push_count, 1);
        assert_eq!(filter.vctx_in.device.cuda.sync_count, 1);
        assert_eq!(filter.vctx_in.device.cuda.pop_count, 1);
    }
}
