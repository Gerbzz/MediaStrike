//! Pure-Rust port of `videolan/vlc` `modules/codec/mft_d3d11.cpp`
//! (Media Foundation Transform audio/video decoder D3D11 helpers).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/mft_d3d11.cpp` (and companion `mft_d3d11.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Steve Lhomme <slhomme@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::prelude::*;

/// Maximum number of shader resource views per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Number of texture array slices cached in `MFHW_d3d11::cachedSRV`.
pub const MFHW_D3D11_CACHED_SRV_SLICES: usize = 32;

/// `D3D11_CREATE_DEVICE_VIDEO_SUPPORT` creation flag required for hardware decoding.
pub const D3D11_CREATE_DEVICE_VIDEO_SUPPORT: u32 = 0x0800;

/// Sentinel `DXGI_FORMAT_UNKNOWN`.
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// Common DXGI texture formats handled by D3D11 MFT decoding.
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
pub const DXGI_FORMAT_NV12: u32 = 103;
pub const DXGI_FORMAT_P010: u32 = 104;
pub const DXGI_FORMAT_P016: u32 = 105;

/// Standard Windows `HRESULT` values surfaced by `MFHW_d3d11`.
pub type HResult = i32;
pub const S_OK: HResult = 0;
pub const E_OUTOFMEMORY: HResult = 0x8007000Eu32 as i32;
pub const E_INVALIDARG: HResult = 0x80070057u32 as i32;
pub const E_NOINTERFACE: HResult = 0x80004002u32 as i32;
pub const E_FAIL: HResult = 0x80004005u32 as i32;

/// Opaque D3D11 VLC chroma FourCCs (`VLC_CODEC_D3D11_OPAQUE*`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DXBG");

/// Reference-counted MFT decoder interface (`vlc_mft_ref`).
pub trait VlcMftRef: Send + Sync {
    fn add_ref(&self);
    /// Decrements the reference count and returns `true` when it reaches zero.
    fn release(&self) -> bool;
}

/// Default atomic implementation of [`VlcMftRef`].
#[derive(Debug)]
pub struct MftRefCounter {
    refs: AtomicUsize,
}

impl Default for MftRefCounter {
    fn default() -> Self {
        Self::new(1)
    }
}

impl MftRefCounter {
    pub fn new(initial: usize) -> Self {
        Self {
            refs: AtomicUsize::new(initial.max(1)),
        }
    }

    pub fn count(&self) -> usize {
        self.refs.load(Ordering::SeqCst)
    }
}

impl VlcMftRef for MftRefCounter {
    fn add_ref(&self) {
        self.refs.fetch_add(1, Ordering::SeqCst);
    }

    fn release(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::SeqCst);
        prev <= 1
    }
}

/// Minimal logger sink matching `vlc_logger` diagnostic messages.
#[derive(Debug, Default, Clone)]
pub struct MftLogger {
    pub entries: Vec<(MftLogLevel, String)>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MftLogLevel {
    Warning,
    Error,
}

impl MftLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn warning(&mut self, msg: impl Into<String>) {
        self.entries.push((MftLogLevel::Warning, msg.into()));
    }

    pub fn error(&mut self, msg: impl Into<String>) {
        self.entries.push((MftLogLevel::Error, msg.into()));
    }
}

/// Description of a D3D11 2D texture (`D3D11_TEXTURE2D_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3D11Texture2DDesc {
    pub width: u32,
    pub height: u32,
    pub array_size: u32,
    pub format: u32,
}

/// Safe representation of `ID3D11Texture2D`.
#[derive(Debug)]
pub struct D3D11Texture2D {
    pub id: u64,
    pub desc: D3D11Texture2DDesc,
    pub refs: AtomicUsize,
}

impl D3D11Texture2D {
    pub fn new(id: u64, desc: D3D11Texture2DDesc) -> Arc<Self> {
        Arc::new(Self {
            id,
            desc,
            refs: AtomicUsize::new(1),
        })
    }
}

/// Safe representation of `ID3D11ShaderResourceView` with COM-style release tracking.
#[derive(Debug)]
pub struct D3D11ShaderResourceView {
    pub slice: usize,
    pub plane: usize,
    pub texture_id: u64,
    pub format: u32,
    refs: AtomicUsize,
    released: AtomicBool,
}

impl D3D11ShaderResourceView {
    pub fn new(slice: usize, plane: usize, texture_id: u64, format: u32) -> Arc<Self> {
        Arc::new(Self {
            slice,
            plane,
            texture_id,
            format,
            refs: AtomicUsize::new(1),
            released: AtomicBool::new(false),
        })
    }

    pub fn add_ref(&self) {
        self.refs.fetch_add(1, Ordering::SeqCst);
    }

    pub fn release(&self) -> usize {
        let prev = self.refs.fetch_sub(1, Ordering::SeqCst);
        if prev <= 1 {
            self.released.store(true, Ordering::SeqCst);
            0
        } else {
            prev - 1
        }
    }

    pub fn is_released(&self) -> bool {
        self.released.load(Ordering::SeqCst)
    }

    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::SeqCst)
    }
}

/// Safe representation of `IMFDXGIBuffer`.
#[derive(Debug)]
pub struct MfDxgiBuffer {
    texture: Option<Arc<D3D11Texture2D>>,
    subresource_index: u32,
    refs: AtomicUsize,
}

impl MfDxgiBuffer {
    pub fn from_texture(texture: Arc<D3D11Texture2D>, subresource_index: u32) -> Arc<Self> {
        Arc::new(Self {
            texture: Some(texture),
            subresource_index,
            refs: AtomicUsize::new(1),
        })
    }

    pub fn non_d3d11() -> Arc<Self> {
        Arc::new(Self {
            texture: None,
            subresource_index: 0,
            refs: AtomicUsize::new(1),
        })
    }

    pub fn get_resource(&self) -> Result<Arc<D3D11Texture2D>, HResult> {
        self.texture.clone().ok_or(E_NOINTERFACE)
    }

    pub fn get_subresource_index(&self) -> u32 {
        self.subresource_index
    }

    pub fn add_ref(&self) {
        self.refs.fetch_add(1, Ordering::SeqCst);
    }

    pub fn release(&self) -> usize {
        let prev = self.refs.fetch_sub(1, Ordering::SeqCst);
        prev.saturating_sub(1)
    }

    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::SeqCst)
    }
}

/// Render format descriptor (`d3d_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3DFormat {
    pub name: &'static str,
    pub format_texture: u32,
    pub alpha_texture: u32,
    pub fourcc: VlcFourcc,
    pub resource_format: [u32; DXGI_MAX_SHADER_VIEW],
}

/// Mirrors `D3D11_RenderFormat` lookup for opaque decoder output formats.
pub fn d3d11_render_format(
    format: u32,
    secondary: u32,
    opaque: bool,
) -> Option<D3DFormat> {
    if !opaque {
        return None;
    }
    match (format, secondary) {
        (DXGI_FORMAT_NV12, DXGI_FORMAT_UNKNOWN) => Some(D3DFormat {
            name: "NV12",
            format_texture: DXGI_FORMAT_NV12,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VLC_CODEC_D3D11_OPAQUE,
            resource_format: [DXGI_FORMAT_NV12, DXGI_FORMAT_NV12, 0, 0],
        }),
        (DXGI_FORMAT_P010, DXGI_FORMAT_UNKNOWN) | (DXGI_FORMAT_P016, DXGI_FORMAT_UNKNOWN) => {
            Some(D3DFormat {
                name: "P010",
                format_texture: format,
                alpha_texture: DXGI_FORMAT_UNKNOWN,
                fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
                resource_format: [format, format, 0, 0],
            })
        }
        (DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_UNKNOWN) => Some(D3DFormat {
            name: "RGBA",
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
            resource_format: [DXGI_FORMAT_R8G8B8A8_UNORM, 0, 0, 0],
        }),
        (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN) => Some(D3DFormat {
            name: "BGRA",
            format_texture: DXGI_FORMAT_B8G8R8A8_UNORM,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VLC_CODEC_D3D11_OPAQUE_BGRA,
            resource_format: [DXGI_FORMAT_B8G8R8A8_UNORM, 0, 0, 0],
        }),
        _ => None,
    }
}

/// D3D11 decoder device (`d3d11_decoder_device_t` / `vlc_decoder_device`).
#[derive(Debug)]
pub struct D3D11DecoderDevice {
    pub device_id: u64,
    pub creation_flags: u32,
    pub is_d3d11_opaque: bool,
    pub fail_srv_allocation: bool,
}

impl D3D11DecoderDevice {
    pub fn new(device_id: u64, creation_flags: u32) -> Arc<Self> {
        Arc::new(Self {
            device_id,
            creation_flags,
            is_d3d11_opaque: true,
            fail_srv_allocation: false,
        })
    }
}

/// D3D11 video context (`vlc_video_context` + `d3d11_video_context_t`).
#[derive(Debug)]
pub struct D3D11VideoContext {
    pub device_id: u64,
    pub format: u32,
    pub secondary: u32,
    holds: AtomicUsize,
}

impl D3D11VideoContext {
    pub fn create(dec_dev: &D3D11DecoderDevice, format: u32, secondary: u32) -> Option<Arc<Self>> {
        if !dec_dev.is_d3d11_opaque || format == DXGI_FORMAT_UNKNOWN {
            return None;
        }
        Some(Arc::new(Self {
            device_id: dec_dev.device_id,
            format,
            secondary,
            holds: AtomicUsize::new(1),
        }))
    }

    pub fn hold(&self) {
        self.holds.fetch_add(1, Ordering::SeqCst);
    }

    pub fn release(&self) -> usize {
        self.holds.fetch_sub(1, Ordering::SeqCst).saturating_sub(1)
    }

    pub fn hold_count(&self) -> usize {
        self.holds.load(Ordering::SeqCst)
    }
}

/// Output elementary stream video dimensions and format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsVideoFormat {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: EsVideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: EsVideoFormat {
                width: 0,
                height: 0,
                chroma: VlcFourcc::default(),
            },
        }
    }
}

/// Mirrors `IMFTransform` D3D manager attachment state.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct ImfTransform {
    pub d3d_device_id: Option<u64>,
    pub d3d_bound: bool,
}

/// Mirrors `picture_sys_d3d11_t`.
#[derive(Debug, Clone)]
pub struct PictureSysD3D11 {
    pub texture: [Option<Arc<D3D11Texture2D>>; DXGI_MAX_SHADER_VIEW],
    pub render_src: [Option<Arc<D3D11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub shared_handle: Option<u64>,
    pub acquired: bool,
}

impl PictureSysD3D11 {
    fn acquire(&mut self) {
        for tex in self.texture.iter().flatten() {
            tex.refs.fetch_add(1, Ordering::SeqCst);
        }
        for srv in self.render_src.iter().flatten() {
            srv.add_ref();
        }
        self.acquired = true;
    }

    fn release_resources(&mut self) {
        for tex in self.texture.iter_mut() {
            if let Some(t) = tex.take() {
                t.refs.fetch_sub(1, Ordering::SeqCst);
            }
        }
        for srv in self.render_src.iter_mut() {
            if let Some(s) = srv.take() {
                s.release();
            }
        }
        self.acquired = false;
    }
}

/// Mirrors `struct d3d11_pic_context` (`picture_context_t` + `picture_sys_d3d11_t`).
#[derive(Debug)]
pub struct D3D11PicContext {
    pub vctx: Arc<D3D11VideoContext>,
    pub picsys: PictureSysD3D11,
}

/// Mirrors `struct mf_d3d11_pic_ctx` with safe lifecycle management for
/// `d3d11mf_pic_context_copy` and `d3d11mf_pic_context_destroy`.
#[derive(Debug)]
pub struct MfD3D11PicCtx {
    pub ctx: D3D11PicContext,
    pub out_media: Arc<MfDxgiBuffer>,
    pub mfdec: Arc<dyn VlcMftRef>,
    destroyed: bool,
}

impl std::fmt::Debug for dyn VlcMftRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VlcMftRef")
    }
}

impl MfD3D11PicCtx {
    /// Mirrors `NewPicContext(...)` in `modules/codec/mft_d3d11.cpp`.
    pub fn new(
        texture: Arc<D3D11Texture2D>,
        slice: u32,
        dxgi_buffer: Arc<MfDxgiBuffer>,
        mfdec: Arc<dyn VlcMftRef>,
        render_src: Option<&[Option<Arc<D3D11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW]>,
        vctx: Arc<D3D11VideoContext>,
    ) -> Self {
        dxgi_buffer.add_ref();
        mfdec.add_ref();
        vctx.hold();

        let mut picsys = PictureSysD3D11 {
            texture: [
                Some(Arc::clone(&texture)),
                Some(Arc::clone(&texture)),
                Some(Arc::clone(&texture)),
                Some(Arc::clone(&texture)),
            ],
            render_src: match render_src {
                Some(src) => src.clone(),
                None => [None, None, None, None],
            },
            slice_index: slice,
            shared_handle: None,
            acquired: false,
        };
        picsys.acquire();

        Self {
            ctx: D3D11PicContext { vctx, picsys },
            out_media: dxgi_buffer,
            mfdec,
            destroyed: false,
        }
    }

    /// Mirrors `d3d11mf_pic_context_copy`.
    pub fn copy_context(&self) -> Self {
        self.ctx.vctx.hold();
        self.out_media.add_ref();
        self.mfdec.add_ref();

        let mut picsys = self.ctx.picsys.clone();
        picsys.acquire();

        Self {
            ctx: D3D11PicContext {
                vctx: Arc::clone(&self.ctx.vctx),
                picsys,
            },
            out_media: Arc::clone(&self.out_media),
            mfdec: Arc::clone(&self.mfdec),
            destroyed: false,
        }
    }

    /// Mirrors `d3d11mf_pic_context_destroy`.
    pub fn destroy(mut self) {
        self.release_inner();
    }

    fn release_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        self.out_media.release();
        self.ctx.picsys.release_resources();
        self.ctx.vctx.release();
        self.mfdec.release();
    }
}

impl Drop for MfD3D11PicCtx {
    fn drop(&mut self) {
        self.release_inner();
    }
}

/// Allocates shader resource views (`D3D11_AllocateResourceView`) for a texture slice.
fn d3d11_allocate_resource_view(
    logger: &mut MftLogger,
    dec_dev: &D3D11DecoderDevice,
    cfg: &D3DFormat,
    textures: [&D3D11Texture2D; DXGI_MAX_SHADER_VIEW],
    slice: usize,
    out_srv: &mut [Option<Arc<D3D11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW],
) -> VlcResult<()> {
    if dec_dev.fail_srv_allocation {
        logger.error("failed to allocate D3D11 shader resource view");
        return Err(VlcError::NoMem);
    }

    for plane in 0..DXGI_MAX_SHADER_VIEW {
        let fmt = cfg.resource_format[plane];
        if fmt == DXGI_FORMAT_UNKNOWN {
            out_srv[plane] = None;
        } else {
            out_srv[plane] = Some(D3D11ShaderResourceView::new(
                slice,
                plane,
                textures[plane].id,
                fmt,
            ));
        }
    }
    Ok(())
}

/// Mirrors `class MFHW_d3d11` from `modules/codec/mft_d3d11.h` and `mft_d3d11.cpp`.
pub struct MfhwD3D11 {
    pub vctx_out: Option<Arc<D3D11VideoContext>>,
    pub dec_dev: Option<Arc<D3D11DecoderDevice>>,
    cfg: Option<D3DFormat>,
    cached_tex: Option<Arc<D3D11Texture2D>>,
    cached_srv: [[Option<Arc<D3D11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW];
        MFHW_D3D11_CACHED_SRV_SLICES],
}

impl Default for MfhwD3D11 {
    fn default() -> Self {
        Self::new()
    }
}

impl MfhwD3D11 {
    pub fn new() -> Self {
        Self {
            vctx_out: None,
            dec_dev: None,
            cfg: None,
            cached_tex: None,
            cached_srv: std::array::from_fn(|_| [None, None, None, None]),
        }
    }

    /// Mirrors `MFHW_d3d11::SetD3D`.
    pub fn set_d3d(
        &mut self,
        logger: &mut MftLogger,
        dec_dev: Arc<D3D11DecoderDevice>,
        mft: &mut ImfTransform,
    ) -> Result<(), (HResult, VlcError)> {
        if !dec_dev.is_d3d11_opaque {
            logger.warning("invalid D3D11 decoder device");
            return Err((
                E_INVALIDARG,
                VlcError::InvalidArg("invalid D3D11 decoder device".into()),
            ));
        }

        if (dec_dev.creation_flags & D3D11_CREATE_DEVICE_VIDEO_SUPPORT) == 0 {
            logger.warning("the provided D3D11 device doesn't support decoding");
            return Err((
                E_NOINTERFACE,
                VlcError::Unsupported(
                    "the provided D3D11 device doesn't support decoding".into(),
                ),
            ));
        }

        mft.d3d_device_id = Some(dec_dev.device_id);
        mft.d3d_bound = true;
        self.dec_dev = Some(dec_dev);
        Ok(())
    }

    /// Mirrors `MFHW_d3d11::SetupVideoContext`.
    pub fn setup_video_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: &MfDxgiBuffer,
        fmt_out: &mut EsFormat,
    ) -> Result<(), (HResult, VlcError)> {
        let d3d11_res = match dxgi_buffer.get_resource() {
            Ok(tex) => tex,
            Err(hr) => {
                logger.warning("DXGI buffer is a not D3D11");
                return Err((hr, VlcError::InvalidArg("DXGI buffer is not D3D11".into())));
            }
        };

        let dev_sys = self.dec_dev.as_ref().ok_or_else(|| {
            logger.error("missing D3D11 decoder device");
            (
                E_INVALIDARG,
                VlcError::InvalidArg("missing D3D11 decoder device".into()),
            )
        })?;

        let desc = d3d11_res.desc;
        let vctx = D3D11VideoContext::create(dev_sys, desc.format, DXGI_FORMAT_UNKNOWN)
            .ok_or_else(|| {
                logger.error("failed to create a video context");
                (E_OUTOFMEMORY, VlcError::NoMem)
            })?;
        self.vctx_out = Some(vctx);

        fmt_out.video.width = desc.width;
        fmt_out.video.height = desc.height;

        let cfg = d3d11_render_format(desc.format, DXGI_FORMAT_UNKNOWN, true).ok_or_else(|| {
            logger.error("unsupported D3D11 render format");
            (
                E_NOINTERFACE,
                VlcError::Unsupported(format!("unsupported DXGI format {}", desc.format)),
            )
        })?;
        self.cfg = Some(cfg);

        fmt_out.codec = cfg.fourcc;
        fmt_out.video.chroma = cfg.fourcc;

        let slice_count = desc.array_size as usize;
        if slice_count > MFHW_D3D11_CACHED_SRV_SLICES {
            logger.error("texture array exceeds cached SRV slice capacity");
            return Err((E_OUTOFMEMORY, VlcError::NoMem));
        }

        let tex_refs = [
            d3d11_res.as_ref(),
            d3d11_res.as_ref(),
            d3d11_res.as_ref(),
            d3d11_res.as_ref(),
        ];

        for slice in 0..slice_count {
            if d3d11_allocate_resource_view(
                logger,
                dev_sys,
                &cfg,
                tex_refs,
                slice,
                &mut self.cached_srv[slice],
            )
            .is_err()
            {
                return Err((E_OUTOFMEMORY, VlcError::NoMem));
            }
        }

        self.cached_tex = Some(d3d11_res);
        Ok(())
    }

    /// Mirrors `MFHW_d3d11::CreatePicContext`.
    pub fn create_pic_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: Arc<MfDxgiBuffer>,
        mfdec: Arc<dyn VlcMftRef>,
    ) -> VlcResult<MfD3D11PicCtx> {
        let vctx_out = self
            .vctx_out
            .as_ref()
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("video context not initialized".into()))?;

        let d3d11_res = dxgi_buffer
            .get_resource()
            .map_err(|_| VlcError::InvalidArg("DXGI buffer has no D3D11 resource".into()))?;

        let desc = d3d11_res.desc;
        let slice_index = dxgi_buffer.get_subresource_index() as usize;
        if slice_index >= MFHW_D3D11_CACHED_SRV_SLICES {
            return Err(VlcError::InvalidArg(format!(
                "slice index {slice_index} out of bounds"
            )));
        }

        if desc.array_size == 1 {
            if slice_index != 0 {
                return Err(VlcError::InvalidArg(
                    "array_size == 1 requires slice_index == 0".into(),
                ));
            }

            let dev_sys = self
                .dec_dev
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("missing D3D11 decoder device".into()))?;
            let cfg = self
                .cfg
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("render format not configured".into()))?;

            for slot in &mut self.cached_srv[slice_index] {
                if let Some(srv) = slot.take() {
                    srv.release();
                }
            }

            let tex_refs = [
                d3d11_res.as_ref(),
                d3d11_res.as_ref(),
                d3d11_res.as_ref(),
                d3d11_res.as_ref(),
            ];
            d3d11_allocate_resource_view(
                logger,
                dev_sys,
                cfg,
                tex_refs,
                slice_index,
                &mut self.cached_srv[slice_index],
            )?;
        } else {
            let same_tex = self
                .cached_tex
                .as_ref()
                .is_some_and(|cached| Arc::ptr_eq(cached, &d3d11_res));
            if !same_tex {
                logger.error("separate texture not supported");
                return Err(VlcError::Unsupported(
                    "separate texture not supported".into(),
                ));
            }
        }

        Ok(MfD3D11PicCtx::new(
            d3d11_res,
            slice_index as u32,
            dxgi_buffer,
            mfdec,
            Some(&self.cached_srv[slice_index]),
            vctx_out,
        ))
    }

    /// Mirrors `MFHW_d3d11::Release`.
    pub fn release(&mut self, mft: &mut ImfTransform) {
        for slice in &mut self.cached_srv {
            for slot in slice {
                if let Some(srv) = slot.take() {
                    srv.release();
                }
            }
        }
        self.cached_tex = None;
        self.cfg = None;
        self.vctx_out = None;
        self.dec_dev = None;
        mft.d3d_device_id = None;
        mft.d3d_bound = false;
    }

    pub fn cached_srv(&self, slice: usize, plane: usize) -> Option<&Arc<D3D11ShaderResourceView>> {
        self.cached_srv.get(slice)?.get(plane)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_d3d_validates_opaque_device_and_video_support() {
        let mut mfhw = MfhwD3D11::new();
        let mut logger = MftLogger::new();
        let mut mft = ImfTransform::default();

        let mut non_opaque = D3D11DecoderDevice::new(1, D3D11_CREATE_DEVICE_VIDEO_SUPPORT);
        Arc::get_mut(&mut non_opaque).unwrap().is_d3d11_opaque = false;
        let err = mfhw.set_d3d(&mut logger, non_opaque, &mut mft).unwrap_err();
        assert_eq!(err.0, E_INVALIDARG);
        assert!(!mft.d3d_bound);

        let no_video = D3D11DecoderDevice::new(2, 0);
        let err = mfhw.set_d3d(&mut logger, no_video, &mut mft).unwrap_err();
        assert_eq!(err.0, E_NOINTERFACE);
        assert!(!mft.d3d_bound);

        let valid = D3D11DecoderDevice::new(3, D3D11_CREATE_DEVICE_VIDEO_SUPPORT);
        assert!(mfhw.set_d3d(&mut logger, valid, &mut mft).is_ok());
        assert!(mft.d3d_bound);
        assert_eq!(mft.d3d_device_id, Some(3));
    }

    #[test]
    fn setup_video_context_and_create_pic_context_array_texture() {
        let mut mfhw = MfhwD3D11::new();
        let mut logger = MftLogger::new();
        let mut mft = ImfTransform::default();
        let dev = D3D11DecoderDevice::new(10, D3D11_CREATE_DEVICE_VIDEO_SUPPORT);
        mfhw.set_d3d(&mut logger, dev, &mut mft).unwrap();

        let tex = D3D11Texture2D::new(
            100,
            D3D11Texture2DDesc {
                width: 1920,
                height: 1080,
                array_size: 4,
                format: DXGI_FORMAT_NV12,
            },
        );
        let dxgi_buf = MfDxgiBuffer::from_texture(Arc::clone(&tex), 2);
        let mut fmt_out = EsFormat::default();

        mfhw.setup_video_context(&mut logger, &dxgi_buf, &mut fmt_out)
            .unwrap();
        assert_eq!(fmt_out.video.width, 1920);
        assert_eq!(fmt_out.video.height, 1080);
        assert_eq!(fmt_out.codec, VLC_CODEC_D3D11_OPAQUE);
        assert_eq!(fmt_out.video.chroma, VLC_CODEC_D3D11_OPAQUE);
        assert!(mfhw.cached_srv(3, 0).is_some());
        assert!(mfhw.cached_srv(4, 0).is_none());

        let mfdec = Arc::new(MftRefCounter::new(1));
        let pic_ctx = mfhw
            .create_pic_context(&mut logger, Arc::clone(&dxgi_buf), mfdec.clone())
            .unwrap();
        assert_eq!(pic_ctx.ctx.picsys.slice_index, 2);
        assert_eq!(mfdec.count(), 2);

        let copied = pic_ctx.copy_context();
        assert_eq!(mfdec.count(), 3);
        copied.destroy();
        assert_eq!(mfdec.count(), 2);
        pic_ctx.destroy();
        assert_eq!(mfdec.count(), 1);
    }

    #[test]
    fn separate_texture_rejected_for_array_and_replaced_for_single_slice() {
        let mut mfhw = MfhwD3D11::new();
        let mut logger = MftLogger::new();
        let mut mft = ImfTransform::default();
        let dev = D3D11DecoderDevice::new(20, D3D11_CREATE_DEVICE_VIDEO_SUPPORT);
        mfhw.set_d3d(&mut logger, dev, &mut mft).unwrap();

        let tex_arr = D3D11Texture2D::new(
            1,
            D3D11Texture2DDesc {
                width: 1280,
                height: 720,
                array_size: 2,
                format: DXGI_FORMAT_P010,
            },
        );
        let buf_arr = MfDxgiBuffer::from_texture(tex_arr, 0);
        let mut fmt = EsFormat::default();
        mfhw.setup_video_context(&mut logger, &buf_arr, &mut fmt)
            .unwrap();
        assert_eq!(fmt.codec, VLC_CODEC_D3D11_OPAQUE_10B);

        let other_tex = D3D11Texture2D::new(
            2,
            D3D11Texture2DDesc {
                width: 1280,
                height: 720,
                array_size: 2,
                format: DXGI_FORMAT_P010,
            },
        );
        let other_buf = MfDxgiBuffer::from_texture(other_tex, 1);
        let mfdec = Arc::new(MftRefCounter::new(1));
        let res = mfhw.create_pic_context(&mut logger, other_buf, mfdec.clone());
        assert!(matches!(res, Err(VlcError::Unsupported(_))));

        // Single-slice texture mode reallocates slice 0 SRV cleanly and Release frees all SRVs.
        let single_tex = D3D11Texture2D::new(
            3,
            D3D11Texture2DDesc {
                width: 640,
                height: 360,
                array_size: 1,
                format: DXGI_FORMAT_NV12,
            },
        );
        let single_buf = MfDxgiBuffer::from_texture(single_tex, 0);
        mfhw.setup_video_context(&mut logger, &single_buf, &mut fmt)
            .unwrap();
        let old_srv = Arc::clone(mfhw.cached_srv(0, 0).unwrap());

        let single_tex_2 = D3D11Texture2D::new(
            4,
            D3D11Texture2DDesc {
                width: 640,
                height: 360,
                array_size: 1,
                format: DXGI_FORMAT_NV12,
            },
        );
        let single_buf_2 = MfDxgiBuffer::from_texture(single_tex_2, 0);
        let pic = mfhw
            .create_pic_context(&mut logger, single_buf_2, mfdec)
            .unwrap();
        assert!(old_srv.is_released());
        let new_srv = Arc::clone(mfhw.cached_srv(0, 0).unwrap());
        assert_eq!(new_srv.texture_id, 4);
        pic.destroy();

        mfhw.release(&mut mft);
        assert!(!mft.d3d_bound);
        assert!(new_srv.is_released());
        assert!(mfhw.cached_srv(0, 0).is_none());
    }
}
