//! Pure-Rust port of `videolan/vlc` [`modules/codec/alpha_combine.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/codec/alpha_combine.h)
//! (with D3D11 setup and plane-combining contract matching `modules/codec/alpha_d3d11.cpp`).
//!
//! Copyright (C) 2023 VideoLabs, VLC authors and VideoLAN
//! Authors: Steve Lhomme <robux4@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Helper declarations and safe D3D11 plane-combining primitives for combining
//! separate opaque and alpha decoded video planes into a single picture with
//! an attached alpha plane (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).

use std::sync::Arc;

use crate::prelude::*;

/// Upstream C header guard constant (`VLC_ALPHA_COMBINE_H`).
pub const VLC_ALPHA_COMBINE_H: bool = true;

/// D3D11 8-bit 4:2:0 opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// D3D11 10-bit 4:2:0 opaque hardware surface chroma (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");

/// D3D11 8-bit 4:2:0 hardware surface with extra alpha plane (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Maximum number of D3D11 render source / texture slots in a combined alpha picture:
/// `[0]` opaque Y, `[1]` opaque UV, `[2]` alpha Y, `[3]` alpha UV.
pub const D3D11_ALPHA_PLANE_COUNT: usize = 4;

/// Returns `true` when compiling for Windows targets (`#ifdef _WIN32`).
pub const fn is_win32_target() -> bool {
    cfg!(target_os = "windows")
}

/// Subset of `DXGI_FORMAT` values relevant to D3D11 video decoding and alpha combining.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    /// `DXGI_FORMAT_UNKNOWN`
    #[default]
    Unknown,
    /// `DXGI_FORMAT_NV12` (8-bit 4:2:0 Y + interleaved UV)
    Nv12,
    /// `DXGI_FORMAT_P010` (10-bit 4:2:0 Y + interleaved UV)
    P010,
    /// `DXGI_FORMAT_B8G8R8A8_UNORM`
    B8G8R8A8Unorm,
    /// `DXGI_FORMAT_R8G8B8A8_UNORM`
    R8G8B8A8Unorm,
    /// Any other numeric `DXGI_FORMAT` value.
    Custom(u32),
}

impl DxgiFormat {
    /// Returns `true` if this format is `DxgiFormat::Unknown`.
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }
}

/// Opaque safe identifier for a D3D11 texture or shader resource view (`ID3D11Texture2D` / SRV).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct D3d11ResourceId(pub u64);

/// Safe representation of `picture_sys_d3d11_t` plane arrays used by `CombineD3D11`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct D3d11PictureSys {
    /// Shader resource view slots (`renderSrc[0..4]`).
    pub render_src: [Option<D3d11ResourceId>; D3D11_ALPHA_PLANE_COUNT],
    /// Backing texture slots (`texture[0..4]`).
    pub textures: [Option<D3d11ResourceId>; D3D11_ALPHA_PLANE_COUNT],
    /// Whether `sharedHandle` is valid (`false` corresponds to `INVALID_HANDLE_VALUE`).
    pub shared_handle_valid: bool,
}

impl D3d11PictureSys {
    /// Creates an empty `D3d11PictureSys` with no bound planes.
    pub const fn new() -> Self {
        Self {
            render_src: [None; D3D11_ALPHA_PLANE_COUNT],
            textures: [None; D3D11_ALPHA_PLANE_COUNT],
            shared_handle_valid: false,
        }
    }

    /// Constructs a two-plane (Y + UV) D3D11 picture sys entry for a single decoded stream.
    pub const fn from_nv12_planes(
        y_srv: D3d11ResourceId,
        uv_srv: D3d11ResourceId,
        y_tex: D3d11ResourceId,
        uv_tex: D3d11ResourceId,
    ) -> Self {
        Self {
            render_src: [Some(y_srv), Some(uv_srv), None, None],
            textures: [Some(y_tex), Some(uv_tex), None, None],
            shared_handle_valid: false,
        }
    }

    /// Returns `true` if both primary Y and UV plane slots (`[0]` and `[1]`) are populated.
    pub const fn has_primary_planes(&self) -> bool {
        self.render_src[0].is_some()
            && self.render_src[1].is_some()
            && self.textures[0].is_some()
            && self.textures[1].is_some()
    }

    /// Returns `true` if all four opaque + alpha plane slots (`[0..4]`) are populated.
    pub const fn has_combined_alpha_planes(&self) -> bool {
        self.has_primary_planes()
            && self.render_src[2].is_some()
            && self.render_src[3].is_some()
            && self.textures[2].is_some()
            && self.textures[3].is_some()
    }
}

#[derive(Debug)]
struct D3d11VideoContextInner {
    device_id: u64,
    format: DxgiFormat,
    secondary: DxgiFormat,
}

/// Reference-counted D3D11 video context (`vlc_video_context` with `d3d11_video_context_t` private data).
#[derive(Debug, Clone)]
pub struct D3d11VideoContext {
    inner: Arc<D3d11VideoContextInner>,
}

impl D3d11VideoContext {
    /// Creates a new D3D11 video context (`D3D11CreateVideoContext`).
    pub fn new(device_id: u64, format: DxgiFormat, secondary: DxgiFormat) -> Self {
        Self {
            inner: Arc::new(D3d11VideoContextInner {
                device_id,
                format,
                secondary,
            }),
        }
    }

    /// Increments the reference count and returns a held handle (`vlc_video_context_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Returns the current strong reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns the underlying D3D11 decoder device identifier.
    pub fn device_id(&self) -> u64 {
        self.inner.device_id
    }

    /// Returns the primary `DXGI_FORMAT` of the video context.
    pub fn format(&self) -> DxgiFormat {
        self.inner.format
    }

    /// Returns the secondary (alpha) `DXGI_FORMAT` of the video context.
    pub fn secondary(&self) -> DxgiFormat {
        self.inner.secondary
    }

    /// Returns `true` if both handles reference the same underlying context.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

#[derive(Debug)]
struct AlphaPictureInner {
    chroma: VlcFourcc,
    width: u32,
    height: u32,
    pts: VlcTick,
    picsys: D3d11PictureSys,
    vctx: Option<D3d11VideoContext>,
    alpha_parents: Option<(AlphaPicture, AlphaPicture)>,
}

/// Reference-counted picture handle (`picture_t`) carrying D3D11 plane bindings and optional
/// retained opaque/alpha parent pictures (`d3d11_alpha_context`).
#[derive(Debug, Clone)]
pub struct AlphaPicture {
    inner: Arc<AlphaPictureInner>,
}

impl AlphaPicture {
    /// Creates a single-stream D3D11 picture with the given geometry, timestamp, and plane bindings.
    pub fn new(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        pts: VlcTick,
        picsys: D3d11PictureSys,
        vctx: Option<D3d11VideoContext>,
    ) -> Self {
        Self {
            inner: Arc::new(AlphaPictureInner {
                chroma,
                width,
                height,
                pts,
                picsys,
                vctx,
                alpha_parents: None,
            }),
        }
    }

    /// Increments the picture reference count (`picture_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Returns the current strong reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns the picture chroma FourCC.
    pub fn chroma(&self) -> VlcFourcc {
        self.inner.chroma
    }

    /// Returns the picture width in pixels.
    pub fn width(&self) -> u32 {
        self.inner.width
    }

    /// Returns the picture height in pixels.
    pub fn height(&self) -> u32 {
        self.inner.height
    }

    /// Returns the presentation timestamp (`date` / `pts`).
    pub fn pts(&self) -> VlcTick {
        self.inner.pts
    }

    /// Returns the D3D11 plane bindings (`ActiveD3D11PictureSys`).
    pub fn picsys(&self) -> &D3d11PictureSys {
        &self.inner.picsys
    }

    /// Returns the attached video context, if any.
    pub fn video_context(&self) -> Option<&D3d11VideoContext> {
        self.inner.vctx.as_ref()
    }

    /// Returns the retained `(opaque, alpha)` parent pictures if this is a combined picture.
    pub fn alpha_parents(&self) -> Option<(&AlphaPicture, &AlphaPicture)> {
        self.inner
            .alpha_parents
            .as_ref()
            .map(|(opaque, alpha)| (opaque, alpha))
    }
}

/// Decoder output state required by `SetupD3D11` and `CombineD3D11` (`decoder_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlphaDecoderState {
    /// Output ES codec (`fmt_out.i_codec`).
    pub fmt_out_codec: VlcFourcc,
    /// Output video chroma (`fmt_out.video.i_chroma`).
    pub fmt_out_chroma: VlcFourcc,
    /// Configured video width in pixels.
    pub width: u32,
    /// Configured video height in pixels.
    pub height: u32,
    /// Total number of output pictures allocated by this decoder.
    pub allocated_pictures: u64,
}

impl AlphaDecoderState {
    /// Creates a new decoder state for the specified input/initial output chroma and dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            fmt_out_codec: chroma,
            fmt_out_chroma: chroma,
            width,
            height,
            allocated_pictures: 0,
        }
    }

    /// Allocates a new picture descriptor matching the decoder's current output format
    /// (`decoder_NewPicture`).
    pub fn allocate_picture_skeleton(&mut self, pts: VlcTick) -> VlcResult<(u32, u32, VlcTick)> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg(
                "decoder output dimensions must be non-zero".to_string(),
            ));
        }
        self.allocated_pictures = self.allocated_pictures.saturating_add(1);
        Ok((self.width, self.height, pts))
    }
}

/// Trait abstracting the D3D11 alpha-combining entry points declared in `alpha_combine.h`.
pub trait AlphaCombineBackend {
    /// Configures the output D3D11 video context and decoder output format (`SetupD3D11`).
    fn setup_d3d11(
        &mut self,
        bdec: &mut AlphaDecoderState,
        vctx: &D3d11VideoContext,
        vctx_out: &mut Option<D3d11VideoContext>,
    ) -> VlcResult<()>;

    /// Combines an opaque D3D11 picture and an alpha D3D11 picture into a single
    /// `VLC_CODEC_D3D11_OPAQUE_ALPHA` picture (`CombineD3D11`).
    fn combine_d3d11(
        &mut self,
        bdec: &mut AlphaDecoderState,
        opaque: &AlphaPicture,
        alpha: &AlphaPicture,
        vctx: &D3d11VideoContext,
    ) -> VlcResult<AlphaPicture>;
}

/// Default pure-Rust D3D11 alpha combiner implementing the contract of `alpha_combine.h`.
#[derive(Debug, Default, Clone, Copy)]
pub struct D3d11AlphaCombiner;

impl AlphaCombineBackend for D3d11AlphaCombiner {
    fn setup_d3d11(
        &mut self,
        bdec: &mut AlphaDecoderState,
        vctx: &D3d11VideoContext,
        vctx_out: &mut Option<D3d11VideoContext>,
    ) -> VlcResult<()> {
        setup_d3d11(bdec, vctx, vctx_out)
    }

    fn combine_d3d11(
        &mut self,
        bdec: &mut AlphaDecoderState,
        opaque: &AlphaPicture,
        alpha: &AlphaPicture,
        vctx: &D3d11VideoContext,
    ) -> VlcResult<AlphaPicture> {
        combine_d3d11(bdec, opaque, alpha, vctx)
    }
}

/// Pure-Rust port of `SetupD3D11(decoder_t *bdec, vlc_video_context *vctx, vlc_video_context **vctx_out)`.
///
/// Validates that the incoming D3D11 video context has no pre-existing secondary plane format
/// (`DXGI_FORMAT_UNKNOWN`), ensures `vctx_out` is initially unset, creates a new output
/// [`D3d11VideoContext`] with `secondary = DxgiFormat::Nv12`, and updates `bdec.fmt_out_chroma`
/// and `bdec.fmt_out_codec` to [`VLC_CODEC_D3D11_OPAQUE_ALPHA`].
pub fn setup_d3d11(
    bdec: &mut AlphaDecoderState,
    vctx: &D3d11VideoContext,
    vctx_out: &mut Option<D3d11VideoContext>,
) -> VlcResult<()> {
    if !vctx.secondary().is_unknown() {
        return Err(VlcError::InvalidArg(
            "input D3D11 video context must not already define a secondary format".to_string(),
        ));
    }
    if vctx_out.is_some() {
        return Err(VlcError::InvalidArg(
            "vctx_out must be None before SetupD3D11".to_string(),
        ));
    }
    if vctx.format().is_unknown() {
        return Err(VlcError::Unsupported(
            "cannot create alpha D3D11 video context from DXGI_FORMAT_UNKNOWN".to_string(),
        ));
    }

    let created = D3d11VideoContext::new(vctx.device_id(), vctx.format(), DxgiFormat::Nv12);
    *vctx_out = Some(created);
    bdec.fmt_out_chroma = VLC_CODEC_D3D11_OPAQUE_ALPHA;
    bdec.fmt_out_codec = VLC_CODEC_D3D11_OPAQUE_ALPHA;

    Ok(())
}

/// Pure-Rust port of `CombineD3D11(decoder_t *bdec, picture_t *opaque, picture_t *alpha, vlc_video_context *vctx)`.
///
/// Allocates an output picture via `bdec`, retains held references to `vctx`, `opaque`, and
/// `alpha`, and maps the opaque Y/UV planes into slots `[0, 1]` and the alpha Y/UV planes into
/// slots `[2, 3]` of [`D3d11PictureSys`].
pub fn combine_d3d11(
    bdec: &mut AlphaDecoderState,
    opaque: &AlphaPicture,
    alpha: &AlphaPicture,
    vctx: &D3d11VideoContext,
) -> VlcResult<AlphaPicture> {
    if bdec.fmt_out_chroma != VLC_CODEC_D3D11_OPAQUE_ALPHA {
        return Err(VlcError::InvalidArg(format!(
            "decoder output chroma must be {}, got {}",
            VLC_CODEC_D3D11_OPAQUE_ALPHA, bdec.fmt_out_chroma
        )));
    }
    if vctx.secondary().is_unknown() {
        return Err(VlcError::InvalidArg(
            "video context is missing secondary alpha DXGI format".to_string(),
        ));
    }
    if opaque.width() != alpha.width() || opaque.height() != alpha.height() {
        return Err(VlcError::InvalidArg(format!(
            "opaque ({}x{}) and alpha ({}x{}) picture dimensions do not match",
            opaque.width(),
            opaque.height(),
            alpha.width(),
            alpha.height()
        )));
    }

    let picsys_opaque = opaque.picsys();
    let picsys_alpha = alpha.picsys();
    if !picsys_opaque.has_primary_planes() || !picsys_alpha.has_primary_planes() {
        return Err(VlcError::InvalidArg(
            "both opaque and alpha pictures must provide primary Y/UV D3D11 planes".to_string(),
        ));
    }

    let (width, height, pts) = bdec.allocate_picture_skeleton(opaque.pts())?;

    let combined_sys = D3d11PictureSys {
        render_src: [
            picsys_opaque.render_src[0], // opaque Y
            picsys_opaque.render_src[1], // opaque UV
            picsys_alpha.render_src[0],  // alpha Y
            picsys_alpha.render_src[1],  // alpha UV
        ],
        textures: [
            picsys_opaque.textures[0],
            picsys_opaque.textures[1],
            picsys_alpha.textures[0],
            picsys_alpha.textures[1],
        ],
        shared_handle_valid: false,
    };

    Ok(AlphaPicture {
        inner: Arc::new(AlphaPictureInner {
            chroma: VLC_CODEC_D3D11_OPAQUE_ALPHA,
            width,
            height,
            pts,
            picsys: combined_sys,
            vctx: Some(vctx.hold()),
            alpha_parents: Some((opaque.hold(), alpha.hold())),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_setup_d3d11_configures_secondary_nv12_and_alpha_fourcc() {
        let mut bdec = AlphaDecoderState::new(VLC_CODEC_D3D11_OPAQUE, 1920, 1080);
        let in_vctx = D3d11VideoContext::new(42, DxgiFormat::Nv12, DxgiFormat::Unknown);
        let mut out_vctx = None;

        setup_d3d11(&mut bdec, &in_vctx, &mut out_vctx).expect("SetupD3D11 should succeed");

        assert_eq!(bdec.fmt_out_chroma, VLC_CODEC_D3D11_OPAQUE_ALPHA);
        assert_eq!(bdec.fmt_out_codec, VLC_CODEC_D3D11_OPAQUE_ALPHA);

        let created = out_vctx.expect("vctx_out should be populated");
        assert_eq!(created.device_id(), 42);
        assert_eq!(created.format(), DxgiFormat::Nv12);
        assert_eq!(created.secondary(), DxgiFormat::Nv12);
    }

    #[test]
    fn test_setup_d3d11_rejects_invalid_preconditions() {
        let mut bdec = AlphaDecoderState::new(VLC_CODEC_D3D11_OPAQUE, 1280, 720);

        let already_secondary = D3d11VideoContext::new(1, DxgiFormat::Nv12, DxgiFormat::Nv12);
        let mut out_vctx = None;
        assert!(matches!(
            setup_d3d11(&mut bdec, &already_secondary, &mut out_vctx),
            Err(VlcError::InvalidArg(_))
        ));

        let valid_in = D3d11VideoContext::new(1, DxgiFormat::Nv12, DxgiFormat::Unknown);
        let mut populated_out = Some(D3d11VideoContext::new(1, DxgiFormat::Nv12, DxgiFormat::Nv12));
        assert!(matches!(
            setup_d3d11(&mut bdec, &valid_in, &mut populated_out),
            Err(VlcError::InvalidArg(_))
        ));

        let unknown_fmt = D3d11VideoContext::new(1, DxgiFormat::Unknown, DxgiFormat::Unknown);
        assert!(matches!(
            setup_d3d11(&mut bdec, &unknown_fmt, &mut out_vctx),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_combine_d3d11_maps_four_planes_and_holds_parents() {
        let mut bdec = AlphaDecoderState::new(VLC_CODEC_D3D11_OPAQUE, 1920, 1080);
        let in_vctx = D3d11VideoContext::new(7, DxgiFormat::Nv12, DxgiFormat::Unknown);
        let mut out_vctx = None;
        setup_d3d11(&mut bdec, &in_vctx, &mut out_vctx).unwrap();
        let out_vctx = out_vctx.unwrap();

        let opaque = AlphaPicture::new(
            VLC_CODEC_D3D11_OPAQUE,
            1920,
            1080,
            vlc_tick_from_ms(33),
            D3d11PictureSys::from_nv12_planes(
                D3d11ResourceId(100),
                D3d11ResourceId(101),
                D3d11ResourceId(200),
                D3d11ResourceId(201),
            ),
            Some(in_vctx.hold()),
        );
        let alpha = AlphaPicture::new(
            VLC_CODEC_D3D11_OPAQUE,
            1920,
            1080,
            vlc_tick_from_ms(33),
            D3d11PictureSys::from_nv12_planes(
                D3d11ResourceId(300),
                D3d11ResourceId(301),
                D3d11ResourceId(400),
                D3d11ResourceId(401),
            ),
            Some(in_vctx),
        );

        let mut combiner = D3d11AlphaCombiner;
        let combined = combiner
            .combine_d3d11(&mut bdec, &opaque, &alpha, &out_vctx)
            .expect("CombineD3D11 should succeed");

        assert_eq!(combined.chroma(), VLC_CODEC_D3D11_OPAQUE_ALPHA);
        assert_eq!(combined.pts(), vlc_tick_from_ms(33));
        assert_eq!(bdec.allocated_pictures, 1);
        assert!(combined.picsys().has_combined_alpha_planes());
        assert_eq!(
            combined.picsys().render_src,
            [
                Some(D3d11ResourceId(100)),
                Some(D3d11ResourceId(101)),
                Some(D3d11ResourceId(300)),
                Some(D3d11ResourceId(301)),
            ]
        );
        assert_eq!(
            combined.picsys().textures,
            [
                Some(D3d11ResourceId(200)),
                Some(D3d11ResourceId(201)),
                Some(D3d11ResourceId(400)),
                Some(D3d11ResourceId(401)),
            ]
        );
        assert_eq!(opaque.strong_count(), 2);
        assert_eq!(alpha.strong_count(), 2);
        assert_eq!(out_vctx.strong_count(), 2);

        drop(combined);
        assert_eq!(opaque.strong_count(), 1);
        assert_eq!(alpha.strong_count(), 1);
        assert_eq!(out_vctx.strong_count(), 1);
    }

    #[test]
    fn test_combine_d3d11_rejects_mismatched_dimensions_or_missing_planes() {
        let mut bdec = AlphaDecoderState::new(VLC_CODEC_D3D11_OPAQUE_ALPHA, 1920, 1080);
        let vctx = D3d11VideoContext::new(9, DxgiFormat::Nv12, DxgiFormat::Nv12);

        let opaque = AlphaPicture::new(
            VLC_CODEC_D3D11_OPAQUE,
            1920,
            1080,
            VLC_TICK_0,
            D3d11PictureSys::from_nv12_planes(
                D3d11ResourceId(1),
                D3d11ResourceId(2),
                D3d11ResourceId(3),
                D3d11ResourceId(4),
            ),
            None,
        );
        let wrong_size_alpha = AlphaPicture::new(
            VLC_CODEC_D3D11_OPAQUE,
            1280,
            720,
            VLC_TICK_0,
            D3d11PictureSys::from_nv12_planes(
                D3d11ResourceId(5),
                D3d11ResourceId(6),
                D3d11ResourceId(7),
                D3d11ResourceId(8),
            ),
            None,
        );
        assert!(matches!(
            combine_d3d11(&mut bdec, &opaque, &wrong_size_alpha, &vctx),
            Err(VlcError::InvalidArg(_))
        ));

        let empty_alpha = AlphaPicture::new(
            VLC_CODEC_D3D11_OPAQUE,
            1920,
            1080,
            VLC_TICK_0,
            D3d11PictureSys::new(),
            None,
        );
        assert!(matches!(
            combine_d3d11(&mut bdec, &opaque, &empty_alpha, &vctx),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
