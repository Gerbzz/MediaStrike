//! Pure-Rust port of `videolan/vlc` [`modules/codec/mft_d3d11.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/codec/mft_d3d11.h)
//! (Media Foundation Transform audio/video decoder D3D11 helper declarations and state contract).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Author: Steve Lhomme <slhomme@videolabs.io>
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

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crate::prelude::*;

/// Upstream C header guard constant (`VLC_MFT_D3D11_H`).
pub const VLC_MFT_D3D11_H: bool = true;

/// Maximum number of shader resource views per decoded surface (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of cached texture array slices tracked by `MFHW_d3d11::cachedSRV`.
pub const MFT_D3D11_MAX_TEXTURE_SLICES: usize = 32;

/// D3D11 8-bit 4:2:0 opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// D3D11 10-bit 4:2:0 opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");

/// D3D11 8-bit RGBA opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE_RGBA`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");

/// D3D11 8-bit BGRA opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE_BGRA`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DXBG");

/// Opaque safe identifier for a D3D11 texture, shader resource view, or DXGI buffer handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct D3d11ResourceId(pub u64);

/// Minimal logger sink replacing `struct vlc_logger *`.
#[derive(Debug, Default, Clone)]
pub struct MftLogger {
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl MftLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn warning(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn error(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Subset of `DXGI_FORMAT` values used by D3D11 MFT video decoding.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    Nv12,
    P010,
    B8G8R8A8Unorm,
    R8G8B8A8Unorm,
    R8Unorm,
    R8G8Unorm,
    R16Unorm,
    R16G16Unorm,
    Custom(u32),
}

impl DxgiFormat {
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Maps a `DXGI_FORMAT` to its corresponding `d3d_format_t` descriptor (`D3D11_RenderFormat`).
    pub const fn to_d3d_format(self) -> Option<D3dFormat> {
        match self {
            Self::Nv12 => Some(D3dFormat {
                name: "NV12",
                format_texture: Self::Nv12,
                alpha_texture: Self::Unknown,
                fourcc: VLC_CODEC_D3D11_OPAQUE,
                bits_per_channel: 8,
                width_denominator: 2,
                height_denominator: 2,
                bits_for_alpha: 0,
                resource_factor: 1,
                resource_format: [Self::R8Unorm, Self::R8G8Unorm, Self::Unknown, Self::Unknown],
            }),
            Self::P010 => Some(D3dFormat {
                name: "P010",
                format_texture: Self::P010,
                alpha_texture: Self::Unknown,
                fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
                bits_per_channel: 10,
                width_denominator: 2,
                height_denominator: 2,
                bits_for_alpha: 0,
                resource_factor: 1,
                resource_format: [
                    Self::R16Unorm,
                    Self::R16G16Unorm,
                    Self::Unknown,
                    Self::Unknown,
                ],
            }),
            Self::B8G8R8A8Unorm => Some(D3dFormat {
                name: "BGRA",
                format_texture: Self::B8G8R8A8Unorm,
                alpha_texture: Self::Unknown,
                fourcc: VLC_CODEC_D3D11_OPAQUE_BGRA,
                bits_per_channel: 8,
                width_denominator: 1,
                height_denominator: 1,
                bits_for_alpha: 8,
                resource_factor: 1,
                resource_format: [
                    Self::B8G8R8A8Unorm,
                    Self::Unknown,
                    Self::Unknown,
                    Self::Unknown,
                ],
            }),
            Self::R8G8B8A8Unorm => Some(D3dFormat {
                name: "RGBA",
                format_texture: Self::R8G8B8A8Unorm,
                alpha_texture: Self::Unknown,
                fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
                bits_per_channel: 8,
                width_denominator: 1,
                height_denominator: 1,
                bits_for_alpha: 8,
                resource_factor: 1,
                resource_format: [
                    Self::R8G8B8A8Unorm,
                    Self::Unknown,
                    Self::Unknown,
                    Self::Unknown,
                ],
            }),
            _ => None,
        }
    }
}

/// Safe representation of `d3d_format_t` from `dxgi_fmt.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

impl D3dFormat {
    /// Number of active shader resource views required by this format.
    pub fn active_view_count(&self) -> usize {
        self.resource_format
            .iter()
            .take_while(|fmt| !fmt.is_unknown())
            .count()
    }
}

/// Safe representation of `D3D11_TEXTURE2D_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2DDesc {
    pub width: u32,
    pub height: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
}

/// Safe representation of `IMFDXGIBuffer` passed to `MFHW_d3d11`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MfDxgiBuffer {
    pub buffer_id: D3d11ResourceId,
    pub texture_id: D3d11ResourceId,
    pub desc: D3d11Texture2DDesc,
    pub subresource_index: u32,
    pub is_d3d11_resource: bool,
}

impl MfDxgiBuffer {
    pub fn new(
        buffer_id: D3d11ResourceId,
        texture_id: D3d11ResourceId,
        desc: D3d11Texture2DDesc,
        subresource_index: u32,
    ) -> Self {
        Self {
            buffer_id,
            texture_id,
            desc,
            subresource_index,
            is_d3d11_resource: true,
        }
    }
}

/// Safe representation of `d3d11_decoder_device_t` / `vlc_decoder_device`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11DecoderDevice {
    pub device_id: u64,
    /// Mirrors `D3D11_CREATE_DEVICE_VIDEO_SUPPORT` creation flag check in `SetD3D`.
    pub video_support: bool,
}

impl D3d11DecoderDevice {
    pub const fn new(device_id: u64, video_support: bool) -> Self {
        Self {
            device_id,
            video_support,
        }
    }
}

/// Safe representation of `Microsoft::WRL::ComPtr<IMFTransform>` D3D binding state.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MftTransform {
    pub d3d_manager_bound: bool,
    pub bound_device_id: Option<u64>,
    pub dxgi_token: u32,
}

/// Safe representation of `vlc_video_context` carrying `d3d11_video_context_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub device_id: u64,
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Output video format fields updated by `MFHW_d3d11::SetupVideoContext`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct MftEsFormatOut {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Safe representation of `picture_sys_d3d11_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11PictureSys {
    pub texture: [Option<D3d11ResourceId>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub render_src: [Option<D3d11ResourceId>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle_valid: bool,
    pub own_handle: bool,
}

/// Safe trait counterpart of `class vlc_mft_ref` from `mft_d3d.h`.
pub trait VlcMftRef: Send + Sync {
    /// Increments the reference count (`AddRef`).
    fn add_ref(&self);

    /// Decrements the reference count (`Release`), returning `true` when deleted.
    fn release(&self) -> bool;
}

/// Default atomic reference counter implementing [`VlcMftRef`].
#[derive(Debug)]
pub struct MftRefCounter {
    refs: AtomicUsize,
}

impl MftRefCounter {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            refs: AtomicUsize::new(1),
        })
    }

    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

impl VlcMftRef for MftRefCounter {
    fn add_ref(&self) {
        self.refs.fetch_add(1, Ordering::AcqRel);
    }

    fn release(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        prev <= 1
    }
}

/// Safe representation of `mf_d3d11_pic_ctx` / `picture_context_t`.
pub struct D3d11PicContext {
    pub vctx: D3d11VideoContext,
    pub picsys: D3d11PictureSys,
    pub out_media: D3d11ResourceId,
    pub mfdec: Option<Arc<dyn VlcMftRef>>,
}

impl D3d11PicContext {
    /// Creates an independent held copy (`d3d11mf_pic_context_copy`).
    pub fn duplicate(&self) -> Self {
        if let Some(ref mfdec) = self.mfdec {
            mfdec.add_ref();
        }
        Self {
            vctx: self.vctx.clone(),
            picsys: self.picsys,
            out_media: self.out_media,
            mfdec: self.mfdec.clone(),
        }
    }
}

impl Clone for D3d11PicContext {
    fn clone(&self) -> Self {
        self.duplicate()
    }
}

impl Drop for D3d11PicContext {
    fn drop(&mut self) {
        if let Some(ref mfdec) = self.mfdec {
            let _ = mfdec.release();
        }
    }
}

/// Abstract base interface corresponding to `class MFHW_d3d` (`mft_d3d.h`).
pub trait MfhwD3d {
    /// Associates a VLC decoder device and `IMFTransform` with D3D hardware acceleration.
    fn set_d3d(
        &mut self,
        logger: &mut MftLogger,
        dec_dev: D3d11DecoderDevice,
        mft: &mut MftTransform,
    ) -> VlcResult<()>;

    /// Releases cached hardware views and detaches the `IMFTransform` D3D device manager.
    fn release(&mut self, mft: &mut MftTransform);

    /// Creates a `picture_context_t` wrapping the decoded `IMFDXGIBuffer` output frame.
    fn create_pic_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: &MfDxgiBuffer,
        mfdec: Option<Arc<dyn VlcMftRef>>,
    ) -> VlcResult<D3d11PicContext>;

    /// Configures `vctx_out`, `fmt_out`, and pre-allocates cached SRVs for the output buffer.
    fn setup_video_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: &MfDxgiBuffer,
        fmt_out: &mut MftEsFormatOut,
    ) -> VlcResult<()>;
}

/// Pure-Rust counterpart of `class MFHW_d3d11 : public MFHW_d3d` (`modules/codec/mft_d3d11.h`).
pub struct MfhwD3d11 {
    /// Output video context created by `SetupVideoContext` (`MFHW_d3d::vctx_out`).
    pub vctx_out: Option<D3d11VideoContext>,
    /// Active D3D11 decoder device (`MFHW_d3d::dec_dev`).
    pub dec_dev: Option<D3d11DecoderDevice>,
    /// Resolved render format descriptor (`const d3d_format_t *cfg`).
    cfg: Option<D3dFormat>,
    /// Cached backing texture for multi-slice array outputs (`ComPtr<ID3D11Texture2D> cached_tex`).
    cached_tex: Option<D3d11ResourceId>,
    /// Pre-allocated shader resource views indexed by `[slice][plane]` (`cachedSRV[32][4]`).
    cached_srv: [[Option<D3d11ResourceId>; DXGI_MAX_SHADER_VIEW]; MFT_D3D11_MAX_TEXTURE_SLICES],
    /// Monotonic synthetic SRV ID generator for safe resource tracking.
    next_srv_id: AtomicU64,
}

impl Default for MfhwD3d11 {
    fn default() -> Self {
        Self::new()
    }
}

impl MfhwD3d11 {
    /// Constructs an uninitialized `MFHW_d3d11` helper with all `cachedSRV` slots cleared.
    pub fn new() -> Self {
        Self {
            vctx_out: None,
            dec_dev: None,
            cfg: None,
            cached_tex: None,
            cached_srv: [[None; DXGI_MAX_SHADER_VIEW]; MFT_D3D11_MAX_TEXTURE_SLICES],
            next_srv_id: AtomicU64::new(1),
        }
    }

    /// Returns the resolved render format descriptor (`cfg`), if configured.
    pub const fn render_format(&self) -> Option<&D3dFormat> {
        self.cfg.as_ref()
    }

    /// Returns the cached texture identifier (`cached_tex`), if configured.
    pub const fn cached_texture(&self) -> Option<D3d11ResourceId> {
        self.cached_tex
    }

    /// Returns the cached shader resource view array for a given texture slice.
    pub fn cached_slice_srvs(&self, slice: usize) -> Option<&[Option<D3d11ResourceId>; DXGI_MAX_SHADER_VIEW]> {
        self.cached_srv.get(slice)
    }

    fn allocate_slice_srvs(&mut self, slice: usize, cfg: &D3dFormat) -> VlcResult<()> {
        if slice >= MFT_D3D11_MAX_TEXTURE_SLICES {
            return Err(VlcError::InvalidArg(format!(
                "slice index {slice} exceeds MFT_D3D11_MAX_TEXTURE_SLICES ({MFT_D3D11_MAX_TEXTURE_SLICES})"
            )));
        }
        self.clear_slice_srvs(slice);
        let planes = cfg.active_view_count();
        for plane in 0..planes {
            let id = self.next_srv_id.fetch_add(1, Ordering::Relaxed);
            self.cached_srv[slice][plane] = Some(D3d11ResourceId(id));
        }
        Ok(())
    }

    fn clear_slice_srvs(&mut self, slice: usize) {
        if let Some(row) = self.cached_srv.get_mut(slice) {
            *row = [None; DXGI_MAX_SHADER_VIEW];
        }
    }

    fn clear_all_srvs(&mut self) {
        for slice in 0..MFT_D3D11_MAX_TEXTURE_SLICES {
            self.clear_slice_srvs(slice);
        }
    }
}

impl MfhwD3d for MfhwD3d11 {
    fn set_d3d(
        &mut self,
        logger: &mut MftLogger,
        dec_dev: D3d11DecoderDevice,
        mft: &mut MftTransform,
    ) -> VlcResult<()> {
        if !dec_dev.video_support {
            logger.warning("the provided D3D11 device doesn't support decoding");
            return Err(VlcError::Unsupported(
                "D3D11 device lacks D3D11_CREATE_DEVICE_VIDEO_SUPPORT".to_string(),
            ));
        }

        mft.d3d_manager_bound = true;
        mft.bound_device_id = Some(dec_dev.device_id);
        if mft.dxgi_token == 0 {
            mft.dxgi_token = 1;
        }
        self.dec_dev = Some(dec_dev);
        Ok(())
    }

    fn release(&mut self, mft: &mut MftTransform) {
        self.clear_all_srvs();
        self.cached_tex = None;
        self.cfg = None;
        self.vctx_out = None;
        self.dec_dev = None;
        mft.d3d_manager_bound = false;
        mft.bound_device_id = None;
    }

    fn create_pic_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: &MfDxgiBuffer,
        mfdec: Option<Arc<dyn VlcMftRef>>,
    ) -> VlcResult<D3d11PicContext> {
        let vctx = self.vctx_out.clone().ok_or_else(|| {
            VlcError::InvalidArg("vctx_out must be initialized before CreatePicContext".to_string())
        })?;
        let cfg = self.cfg.ok_or_else(|| {
            VlcError::InvalidArg("render format cfg must be initialized before CreatePicContext".to_string())
        })?;
        if !dxgi_buffer.is_d3d11_resource {
            logger.warning("DXGI buffer is not a D3D11 resource");
            return Err(VlcError::Unsupported("DXGI buffer is not D3D11".to_string()));
        }

        let slice_index = dxgi_buffer.subresource_index as usize;
        if slice_index >= MFT_D3D11_MAX_TEXTURE_SLICES {
            return Err(VlcError::InvalidArg(format!(
                "subresource slice index {slice_index} exceeds {MFT_D3D11_MAX_TEXTURE_SLICES}"
            )));
        }

        if dxgi_buffer.desc.array_size == 1 {
            if slice_index != 0 {
                return Err(VlcError::InvalidArg(format!(
                    "expected sliceIndex == 0 for single-texture output, got {slice_index}"
                )));
            }
            self.allocate_slice_srvs(slice_index, &cfg)?;
        } else if self.cached_tex != Some(dxgi_buffer.texture_id) {
            logger.error("separate texture not supported");
            return Err(VlcError::Unsupported(
                "separate texture not supported for arrayed D3D11 MFT output".to_string(),
            ));
        }

        if let Some(ref mfdec_ref) = mfdec {
            mfdec_ref.add_ref();
        }

        let active_views = cfg.active_view_count();
        let mut textures = [None; DXGI_MAX_SHADER_VIEW];
        for slot in textures.iter_mut().take(active_views) {
            *slot = Some(dxgi_buffer.texture_id);
        }

        let picsys = D3d11PictureSys {
            texture: textures,
            slice_index: dxgi_buffer.subresource_index,
            render_src: self.cached_srv[slice_index],
            shared_handle_valid: false,
            own_handle: false,
        };

        Ok(D3d11PicContext {
            vctx,
            picsys,
            out_media: dxgi_buffer.buffer_id,
            mfdec,
        })
    }

    fn setup_video_context(
        &mut self,
        logger: &mut MftLogger,
        dxgi_buffer: &MfDxgiBuffer,
        fmt_out: &mut MftEsFormatOut,
    ) -> VlcResult<()> {
        if !dxgi_buffer.is_d3d11_resource {
            logger.warning("DXGI buffer is not D3D11");
            return Err(VlcError::Unsupported("DXGI buffer is not D3D11".to_string()));
        }

        let dec_dev = self.dec_dev.as_ref().ok_or_else(|| {
            logger.error("missing D3D11 decoder device");
            VlcError::NoObj
        })?;

        let cfg = dxgi_buffer.desc.format.to_d3d_format().ok_or_else(|| {
            logger.error("failed to resolve D3D11 render format");
            VlcError::Unsupported(format!(
                "unsupported DXGI format {:?}",
                dxgi_buffer.desc.format
            ))
        })?;

        let array_size = dxgi_buffer.desc.array_size as usize;
        if array_size > MFT_D3D11_MAX_TEXTURE_SLICES {
            return Err(VlcError::InvalidArg(format!(
                "texture ArraySize {array_size} exceeds cachedSRV capacity {MFT_D3D11_MAX_TEXTURE_SLICES}"
            )));
        }

        self.vctx_out = Some(D3d11VideoContext {
            device_id: dec_dev.device_id,
            format: dxgi_buffer.desc.format,
            secondary: DxgiFormat::Unknown,
        });

        fmt_out.width = dxgi_buffer.desc.width;
        fmt_out.height = dxgi_buffer.desc.height;
        fmt_out.codec = cfg.fourcc;
        fmt_out.chroma = cfg.fourcc;

        self.cfg = Some(cfg);
        self.clear_all_srvs();
        for slice in 0..array_size {
            self.allocate_slice_srvs(slice, &cfg)?;
        }
        self.cached_tex = Some(dxgi_buffer.texture_id);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_constants_match_header_contract() {
        assert!(VLC_MFT_D3D11_H);
        assert_eq!(DXGI_MAX_SHADER_VIEW, 4);
        assert_eq!(MFT_D3D11_MAX_TEXTURE_SLICES, 32);

        let hw = MfhwD3d11::new();
        assert!(hw.render_format().is_none());
        assert!(hw.cached_texture().is_none());
        assert!(hw.vctx_out.is_none());
        assert_eq!(hw.cached_slice_srvs(0), Some(&[None; DXGI_MAX_SHADER_VIEW]));
        assert_eq!(hw.cached_slice_srvs(31), Some(&[None; DXGI_MAX_SHADER_VIEW]));
        assert!(hw.cached_slice_srvs(32).is_none());
    }

    #[test]
    fn set_d3d_requires_video_support_flag() {
        let mut hw = MfhwD3d11::new();
        let mut logger = MftLogger::new();
        let mut mft = MftTransform::default();

        let unsupported_dev = D3d11DecoderDevice::new(7, false);
        assert!(hw.set_d3d(&mut logger, unsupported_dev, &mut mft).is_err());
        assert!(!mft.d3d_manager_bound);
        assert_eq!(logger.warnings.len(), 1);

        let supported_dev = D3d11DecoderDevice::new(42, true);
        hw.set_d3d(&mut logger, supported_dev, &mut mft).unwrap();
        assert!(mft.d3d_manager_bound);
        assert_eq!(mft.bound_device_id, Some(42));
    }

    #[test]
    fn setup_and_create_pic_context_arrayed_and_single_slice() {
        let mut hw = MfhwD3d11::new();
        let mut logger = MftLogger::new();
        let mut mft = MftTransform::default();
        hw.set_d3d(&mut logger, D3d11DecoderDevice::new(1, true), &mut mft)
            .unwrap();

        let desc = D3d11Texture2DDesc {
            width: 1920,
            height: 1080,
            array_size: 4,
            format: DxgiFormat::Nv12,
        };
        let buf = MfDxgiBuffer::new(D3d11ResourceId(100), D3d11ResourceId(200), desc, 2);
        let mut fmt_out = MftEsFormatOut::default();

        hw.setup_video_context(&mut logger, &buf, &mut fmt_out)
            .unwrap();
        assert_eq!(fmt_out.width, 1920);
        assert_eq!(fmt_out.height, 1080);
        assert_eq!(fmt_out.codec, VLC_CODEC_D3D11_OPAQUE);
        assert_eq!(fmt_out.chroma, VLC_CODEC_D3D11_OPAQUE);
        assert_eq!(hw.cached_texture(), Some(D3d11ResourceId(200)));

        let mfdec = MftRefCounter::new();
        let mfdec_dyn: Arc<dyn VlcMftRef> = mfdec.clone();
        let pic = hw
            .create_pic_context(&mut logger, &buf, Some(Arc::clone(&mfdec_dyn)))
            .unwrap();
        assert_eq!(pic.picsys.slice_index, 2);
        assert_eq!(pic.picsys.texture[0], Some(D3d11ResourceId(200)));
        assert_eq!(pic.picsys.texture[1], Some(D3d11ResourceId(200)));
        assert!(pic.picsys.render_src[0].is_some());
        assert!(pic.picsys.render_src[1].is_some());
        assert!(pic.picsys.render_src[2].is_none());
        assert_eq!(mfdec.count(), 2);

        // Separate backing texture in arrayed mode must be rejected.
        let wrong_tex_buf = MfDxgiBuffer::new(D3d11ResourceId(101), D3d11ResourceId(999), desc, 1);
        assert!(
            hw.create_pic_context(&mut logger, &wrong_tex_buf, None)
                .is_err()
        );

        drop(pic);
        assert_eq!(mfdec.count(), 1);
    }

    #[test]
    fn release_clears_cached_srvs_and_unbinds_mft() {
        let mut hw = MfhwD3d11::new();
        let mut logger = MftLogger::new();
        let mut mft = MftTransform::default();
        hw.set_d3d(&mut logger, D3d11DecoderDevice::new(9, true), &mut mft)
            .unwrap();

        let desc = D3d11Texture2DDesc {
            width: 1280,
            height: 720,
            array_size: 1,
            format: DxgiFormat::P010,
        };
        let buf = MfDxgiBuffer::new(D3d11ResourceId(10), D3d11ResourceId(20), desc, 0);
        let mut fmt_out = MftEsFormatOut::default();
        hw.setup_video_context(&mut logger, &buf, &mut fmt_out)
            .unwrap();
        assert_eq!(fmt_out.codec, VLC_CODEC_D3D11_OPAQUE_10B);

        hw.release(&mut mft);
        assert!(!mft.d3d_manager_bound);
        assert!(mft.bound_device_id.is_none());
        assert!(hw.cached_texture().is_none());
        assert!(hw.render_format().is_none());
        assert!(hw.vctx_out.is_none());
        assert_eq!(hw.cached_slice_srvs(0), Some(&[None; DXGI_MAX_SHADER_VIEW]));
    }
}
