//! Pure-Rust port of `videolan/vlc` `modules/codec/alpha_d3d11.cpp`.
//!
//! Helper to combine D3D11 planes to generate pictures with alpha.
//!
//! Upstream provenance:
//! - File: `modules/codec/alpha_d3d11.cpp`
//! - License: `LGPL-2.1-or-later`
//! - Copyright (C) 2023 VideoLabs, VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@videolabs.io>

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Maximum number of shader resource views per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// `DXGI_FORMAT` representation matching Windows `dxgiformat.h`.
pub type DxgiFormat = u32;

/// `DXGI_FORMAT_UNKNOWN`.
pub const DXGI_FORMAT_UNKNOWN: DxgiFormat = 0;

/// `DXGI_FORMAT_NV12`.
pub const DXGI_FORMAT_NV12: DxgiFormat = 103;

/// `INVALID_HANDLE_VALUE` sentinel (`(HANDLE)(LONG_PTR)-1`).
pub const INVALID_HANDLE_VALUE: isize = -1;

/// `VLC_CODEC_D3D11_OPAQUE` (`'D','X','1','1'`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// `VLC_CODEC_D3D11_OPAQUE_ALPHA` (`'D','A','1','1'`), 4:2:0 8 bpc with extra alpha plane.
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Opaque handle representing a `ID3D11Texture2D` plane resource.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct D3d11Texture2d {
    pub id: u64,
    pub label: String,
}

impl D3d11Texture2d {
    /// Creates a new D3D11 texture handle descriptor.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Opaque handle representing a `ID3D11ShaderResourceView` bound to a texture plane.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct D3d11ShaderResourceView {
    pub id: u64,
    pub label: String,
}

impl D3d11ShaderResourceView {
    /// Creates a new D3D11 shader resource view handle descriptor.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// D3D11 decoder device (`d3d11_decoder_device_t` / `vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11DecoderDevice {
    pub device_id: u64,
    pub adapter_description: String,
    pub valid: bool,
}

impl D3d11DecoderDevice {
    /// Creates an active D3D11 decoder device.
    pub fn new(device_id: u64, adapter_description: impl Into<String>) -> Self {
        Self {
            device_id,
            adapter_description: adapter_description.into(),
            valid: true,
        }
    }
}

/// Private D3D11 video context payload (`d3d11_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11VideoContextPrivate {
    pub format: DxgiFormat,
    /// Alpha source format in combined formats (`DXGI_FORMAT_UNKNOWN` when single-stream).
    pub secondary: DxgiFormat,
}

impl Default for D3d11VideoContextPrivate {
    fn default() -> Self {
        Self {
            format: DXGI_FORMAT_UNKNOWN,
            secondary: DXGI_FORMAT_UNKNOWN,
        }
    }
}

/// VLC video context (`vlc_video_context`) carrying D3D11 device & format metadata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    device: Option<Arc<D3d11DecoderDevice>>,
    private: D3d11VideoContextPrivate,
}

impl VlcVideoContext {
    /// Creates a new `VlcVideoContext` bound to an optional decoder device and formats.
    pub fn new(
        device: Option<Arc<D3d11DecoderDevice>>,
        format: DxgiFormat,
        secondary: DxgiFormat,
    ) -> Self {
        Self {
            device,
            private: D3d11VideoContextPrivate { format, secondary },
        }
    }

    /// Mirrors `vlc_video_context_Hold`.
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Mirrors `vlc_video_context_HoldDevice`.
    pub fn hold_device(&self) -> Option<Arc<D3d11DecoderDevice>> {
        self.device.as_ref().map(Arc::clone)
    }

    /// Mirrors `GetD3D11ContextPrivate`.
    pub fn d3d11_private(&self) -> &D3d11VideoContextPrivate {
        &self.private
    }
}

/// Mirrors `GetD3D11ContextPrivate(vlc_video_context *vctx)`.
pub fn get_d3d11_context_private(vctx: &VlcVideoContext) -> &D3d11VideoContextPrivate {
    vctx.d3d11_private()
}

/// Mirrors `D3D11CreateVideoContext(vlc_decoder_device *, DXGI_FORMAT, DXGI_FORMAT)`.
///
/// Returns `None` if no valid D3D11 decoder device is present or `format == DXGI_FORMAT_UNKNOWN`.
pub fn d3d11_create_video_context(
    dec_dev: Option<Arc<D3d11DecoderDevice>>,
    format: DxgiFormat,
    secondary: DxgiFormat,
) -> Option<Arc<VlcVideoContext>> {
    let dev = dec_dev?;
    if !dev.valid || format == DXGI_FORMAT_UNKNOWN {
        return None;
    }
    Some(Arc::new(VlcVideoContext::new(Some(dev), format, secondary)))
}

/// D3D11 per-picture resource bindings (`picture_sys_d3d11_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PictureSysD3d11 {
    pub texture: [Option<D3d11Texture2d>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<u64>,
    pub processor_output: Option<u64>,
    pub render_src: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: isize,
    pub own_handle: bool,
}

impl Default for PictureSysD3d11 {
    fn default() -> Self {
        Self {
            texture: [None, None, None, None],
            slice_index: 0,
            processor_input: None,
            processor_output: None,
            render_src: [None, None, None, None],
            shared_handle: INVALID_HANDLE_VALUE,
            own_handle: false,
        }
    }
}

/// Base D3D11 picture context (`d3d11_pic_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11PicContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub picsys: PictureSysD3d11,
    pub destroyed: bool,
}

impl Default for D3d11PicContext {
    fn default() -> Self {
        Self {
            vctx: None,
            picsys: PictureSysD3d11::default(),
            destroyed: false,
        }
    }
}

impl D3d11PicContext {
    /// Mirrors `d3d11_pic_context_destroy(picture_context_t *ctx)`.
    pub fn destroy(&mut self) {
        self.vctx = None;
        self.picsys.processor_input = None;
        self.picsys.processor_output = None;
        self.picsys.shared_handle = INVALID_HANDLE_VALUE;
        self.picsys.own_handle = false;
        self.destroyed = true;
    }
}

/// Combined D3D11 opaque + alpha picture context (`struct d3d11_alpha_context`).
#[derive(Debug, Clone)]
pub struct D3d11AlphaContext {
    pub ctx: D3d11PicContext,
    pub opaque: Option<Arc<Picture>>,
    pub alpha: Option<Arc<Picture>>,
}

impl D3d11AlphaContext {
    /// Creates a new unpopulated `D3d11AlphaContext` with `shared_handle = INVALID_HANDLE_VALUE`.
    pub fn new(
        vctx: &Arc<VlcVideoContext>,
        opaque: &Arc<Picture>,
        alpha: &Arc<Picture>,
    ) -> Self {
        let mut ctx = D3d11PicContext::default();
        ctx.picsys.shared_handle = INVALID_HANDLE_VALUE;
        ctx.vctx = Some(vctx.hold());

        Self {
            ctx,
            opaque: Some(Arc::clone(opaque)),
            alpha: Some(Arc::clone(alpha)),
        }
    }

    /// Mirrors `d3d11_alpha_pic_context_destroy(picture_context_t *ctx)`.
    ///
    /// Releases `opaque` and `alpha` picture references, clears `render_src[0..4]` and
    /// `texture[0..4]` (since those texture objects are owned and released by their parent
    /// pictures), and runs `d3d11_pic_context_destroy`.
    pub fn destroy(&mut self) {
        self.opaque = None;
        self.alpha = None;

        for slot in &mut self.ctx.picsys.render_src {
            *slot = None;
        }
        for slot in &mut self.ctx.picsys.texture {
            *slot = None;
        }

        self.ctx.destroy();
    }

    /// Mirrors `d3d11_alpha_pic_context_copy(picture_context_t *)`.
    ///
    /// Upstream marks copying combined alpha D3D11 picture contexts as unsupported.
    pub fn try_copy(&self) -> VlcResult<Self> {
        Err(VlcError::Unsupported(
            "d3d11_alpha_pic_context_copy is unsupported yet".to_string(),
        ))
    }
}

impl Drop for D3d11AlphaContext {
    fn drop(&mut self) {
        if !self.ctx.destroyed {
            self.destroy();
        }
    }
}

/// Picture context variants attached to `Picture`.
#[derive(Debug, Clone)]
pub enum PictureContext {
    D3d11(D3d11PicContext),
    D3d11Alpha(Box<D3d11AlphaContext>),
}

impl PictureContext {
    /// Returns the underlying `PictureSysD3d11` if present and not destroyed.
    pub fn picsys(&self) -> Option<&PictureSysD3d11> {
        match self {
            Self::D3d11(c) if !c.destroyed => Some(&c.picsys),
            Self::D3d11Alpha(c) if !c.ctx.destroyed => Some(&c.ctx.picsys),
            _ => None,
        }
    }
}

/// Minimal `picture_t` representation carrying optional D3D11 picture system and context.
#[derive(Debug, Clone)]
pub struct Picture {
    pub frame: Option<VlcFrame>,
    pub p_sys: Option<PictureSysD3d11>,
    pub context: Option<PictureContext>,
    released_flag: Option<Arc<AtomicBool>>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            frame: None,
            p_sys: None,
            context: None,
            released_flag: None,
        }
    }
}

impl Picture {
    /// Creates an empty picture with default fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a picture backed by a `PictureSysD3d11` plane descriptor.
    pub fn with_d3d11_sys(picsys: PictureSysD3d11) -> Self {
        Self {
            frame: None,
            p_sys: Some(picsys),
            context: None,
            released_flag: None,
        }
    }

    /// Attaches a release-tracking flag (used in unit tests to verify release semantics).
    pub fn with_release_tracker(mut self, flag: Arc<AtomicBool>) -> Self {
        self.released_flag = Some(flag);
        self
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        if let Some(flag) = &self.released_flag {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

/// Mirrors `ActiveD3D11PictureSys(picture_t *)`.
pub fn active_d3d11_picture_sys(pic: &Picture) -> Option<&PictureSysD3d11> {
    if let Some(picsys) = pic.context.as_ref().and_then(|ctx| ctx.picsys()) {
        return Some(picsys);
    }
    pic.p_sys.as_ref()
}

/// Video format subset (`video_format_t`) relevant to `alpha_d3d11.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
}

/// Elementary stream output format (`es_format_t`) subset for `decoder_t::fmt_out`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Video,
            i_codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Minimal `decoder_t` representation for `CombineD3D11` and `SetupD3D11`.
#[derive(Debug, Clone)]
pub struct Decoder {
    pub fmt_out: EsFormat,
    pub allow_new_picture: bool,
    pub debug_logs: Vec<String>,
}

impl Default for Decoder {
    fn default() -> Self {
        Self {
            fmt_out: EsFormat::default(),
            allow_new_picture: true,
            debug_logs: Vec::new(),
        }
    }
}

impl Decoder {
    /// Creates a new video decoder instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `decoder_NewPicture(decoder_t *)`.
    pub fn new_picture(&self) -> Option<Picture> {
        if !self.allow_new_picture {
            return None;
        }
        Some(Picture::new())
    }

    /// Mirrors `msg_Dbg(dec, ...)`.
    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }
}

/// Mirrors `CombineD3D11(decoder_t *dec, picture_t *opaque, picture_t *alpha, vlc_video_context *vctx)`.
///
/// Allocates an output picture and attaches a `D3d11AlphaContext` that combines:
/// - `render_src[0]` / `texture[0]` <- `opaque` Y plane (`[0]`)
/// - `render_src[1]` / `texture[1]` <- `opaque` UV plane (`[1]`)
/// - `render_src[2]` / `texture[2]` <- `alpha` Y plane (`[0]`)
/// - `render_src[3]` / `texture[3]` <- `alpha` UV plane (`[1]`)
pub fn combine_d3d11(
    dec: &Decoder,
    opaque: &Arc<Picture>,
    alpha: &Arc<Picture>,
    vctx: &Arc<VlcVideoContext>,
) -> VlcResult<Picture> {
    let mut out = dec.new_picture().ok_or_else(|| {
        VlcError::Generic("decoder_NewPicture returned null".to_string())
    })?;

    let picsys_opaque = active_d3d11_picture_sys(opaque).ok_or_else(|| {
        VlcError::InvalidArg("opaque picture has no active D3D11 picture_sys".to_string())
    })?;
    let picsys_alpha = active_d3d11_picture_sys(alpha).ok_or_else(|| {
        VlcError::InvalidArg("alpha picture has no active D3D11 picture_sys".to_string())
    })?;

    let mut pic_ctx = D3d11AlphaContext::new(vctx, opaque, alpha);
    {
        let picsys_out = &mut pic_ctx.ctx.picsys;

        picsys_out.render_src[0] = picsys_opaque.render_src[0].clone(); // opaque Y
        picsys_out.render_src[1] = picsys_opaque.render_src[1].clone(); // opaque UV
        picsys_out.render_src[2] = picsys_alpha.render_src[0].clone(); // alpha Y
        picsys_out.render_src[3] = picsys_alpha.render_src[1].clone(); // alpha UV

        picsys_out.texture[0] = picsys_opaque.texture[0].clone();
        picsys_out.texture[1] = picsys_opaque.texture[1].clone();
        picsys_out.texture[2] = picsys_alpha.texture[0].clone();
        picsys_out.texture[3] = picsys_alpha.texture[1].clone();
    }

    out.context = Some(PictureContext::D3d11Alpha(Box::new(pic_ctx)));
    Ok(out)
}

/// Mirrors `SetupD3D11(decoder_t *dec, vlc_video_context *vctx, vlc_video_context **vctx_out)`.
///
/// Validates that the incoming video context does not already have a secondary format and that
/// `vctx_out` is currently empty, creates a combined output video context with `DXGI_FORMAT_NV12`
/// as the secondary alpha format, and configures `dec.fmt_out` to `VLC_CODEC_D3D11_OPAQUE_ALPHA`.
pub fn setup_d3d11(
    dec: &mut Decoder,
    vctx: &VlcVideoContext,
    vctx_out: &mut Option<Arc<VlcVideoContext>>,
) -> VlcResult<()> {
    let vctx_sys = get_d3d11_context_private(vctx);
    if vctx_sys.secondary != DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::InvalidArg(
            "input video context already has a secondary DXGI format".to_string(),
        ));
    }
    if vctx_out.is_some() {
        return Err(VlcError::InvalidArg(
            "vctx_out must be empty before SetupD3D11".to_string(),
        ));
    }

    let dec_dev = vctx.hold_device();
    let created = d3d11_create_video_context(dec_dev, vctx_sys.format, DXGI_FORMAT_NV12);
    if created.is_none() {
        dec.msg_dbg("Failed to create output vctx.");
        return Err(VlcError::Generic(
            "Failed to create output vctx.".to_string(),
        ));
    }

    *vctx_out = created;
    dec.fmt_out.video.i_chroma = VLC_CODEC_D3D11_OPAQUE_ALPHA;
    dec.fmt_out.i_codec = VLC_CODEC_D3D11_OPAQUE_ALPHA;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_nv12_picture(base_id: u64, tag: &str) -> Arc<Picture> {
        let mut picsys = PictureSysD3d11::default();
        picsys.texture[0] = Some(D3d11Texture2d::new(base_id, format!("{tag}_y_tex")));
        picsys.texture[1] = Some(D3d11Texture2d::new(base_id + 1, format!("{tag}_uv_tex")));
        picsys.render_src[0] = Some(D3d11ShaderResourceView::new(base_id + 10, format!("{tag}_y_srv")));
        picsys.render_src[1] = Some(D3d11ShaderResourceView::new(base_id + 11, format!("{tag}_uv_srv")));
        Arc::new(Picture::with_d3d11_sys(picsys))
    }

    #[test]
    fn setup_d3d11_creates_combined_context_and_sets_alpha_fourcc() {
        let dev = Arc::new(D3d11DecoderDevice::new(1, "Mock D3D11 Adapter"));
        let vctx_in = VlcVideoContext::new(Some(dev), DXGI_FORMAT_NV12, DXGI_FORMAT_UNKNOWN);
        let mut dec = Decoder::new();
        let mut vctx_out = None;

        setup_d3d11(&mut dec, &vctx_in, &mut vctx_out).expect("SetupD3D11 should succeed");

        let out = vctx_out.as_ref().expect("output video context should be set");
        let priv_out = get_d3d11_context_private(out);
        assert_eq!(priv_out.format, DXGI_FORMAT_NV12);
        assert_eq!(priv_out.secondary, DXGI_FORMAT_NV12);
        assert_eq!(dec.fmt_out.i_codec, VLC_CODEC_D3D11_OPAQUE_ALPHA);
        assert_eq!(dec.fmt_out.video.i_chroma, VLC_CODEC_D3D11_OPAQUE_ALPHA);
        assert_eq!(VLC_CODEC_D3D11_OPAQUE_ALPHA.to_string(), "DA11");
    }

    #[test]
    fn setup_d3d11_fails_gracefully_without_device_and_logs_debug() {
        let vctx_in = VlcVideoContext::new(None, DXGI_FORMAT_NV12, DXGI_FORMAT_UNKNOWN);
        let mut dec = Decoder::new();
        let mut vctx_out = None;

        let err = setup_d3d11(&mut dec, &vctx_in, &mut vctx_out).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(vctx_out.is_none());
        assert_eq!(dec.debug_logs, vec!["Failed to create output vctx."]);
    }

    #[test]
    fn combine_d3d11_maps_opaque_and_alpha_planes_and_copy_is_unsupported() {
        let dev = Arc::new(D3d11DecoderDevice::new(7, "Test GPU"));
        let vctx = Arc::new(VlcVideoContext::new(Some(dev), DXGI_FORMAT_NV12, DXGI_FORMAT_NV12));
        let dec = Decoder::new();

        let opaque = make_nv12_picture(100, "opaque");
        let alpha = make_nv12_picture(200, "alpha");

        let out = combine_d3d11(&dec, &opaque, &alpha, &vctx).expect("CombineD3D11 should succeed");
        let out_sys = active_d3d11_picture_sys(&out).expect("output picture should have active D3D11 sys");

        assert_eq!(out_sys.shared_handle, INVALID_HANDLE_VALUE);
        assert_eq!(out_sys.texture[0].as_ref().map(|t| t.id), Some(100));
        assert_eq!(out_sys.texture[1].as_ref().map(|t| t.id), Some(101));
        assert_eq!(out_sys.texture[2].as_ref().map(|t| t.id), Some(200));
        assert_eq!(out_sys.texture[3].as_ref().map(|t| t.id), Some(201));

        assert_eq!(out_sys.render_src[0].as_ref().map(|s| s.id), Some(110));
        assert_eq!(out_sys.render_src[1].as_ref().map(|s| s.id), Some(111));
        assert_eq!(out_sys.render_src[2].as_ref().map(|s| s.id), Some(210));
        assert_eq!(out_sys.render_src[3].as_ref().map(|s| s.id), Some(211));

        match out.context.as_ref().expect("context present") {
            PictureContext::D3d11Alpha(alpha_ctx) => {
                assert!(matches!(alpha_ctx.try_copy(), Err(VlcError::Unsupported(_))));
            }
            PictureContext::D3d11(_) => panic!("expected D3d11Alpha context"),
        }
    }

    #[test]
    fn destroy_clears_borrowed_planes_and_releases_parent_pictures() {
        let dev = Arc::new(D3d11DecoderDevice::new(9, "Test GPU"));
        let vctx = Arc::new(VlcVideoContext::new(Some(dev), DXGI_FORMAT_NV12, DXGI_FORMAT_NV12));
        let dec = Decoder::new();

        let opaque_released = Arc::new(AtomicBool::new(false));
        let alpha_released = Arc::new(AtomicBool::new(false));

        let mut opaque_sys = PictureSysD3d11::default();
        opaque_sys.texture[0] = Some(D3d11Texture2d::new(1, "oy"));
        let opaque = Arc::new(
            Picture::with_d3d11_sys(opaque_sys).with_release_tracker(Arc::clone(&opaque_released)),
        );

        let mut alpha_sys = PictureSysD3d11::default();
        alpha_sys.texture[0] = Some(D3d11Texture2d::new(2, "ay"));
        let alpha = Arc::new(
            Picture::with_d3d11_sys(alpha_sys).with_release_tracker(Arc::clone(&alpha_released)),
        );

        let mut out = combine_d3d11(&dec, &opaque, &alpha, &vctx).unwrap();
        drop(opaque);
        drop(alpha);

        // Held by D3d11AlphaContext until destroyed.
        assert!(!opaque_released.load(Ordering::SeqCst));
        assert!(!alpha_released.load(Ordering::SeqCst));

        if let Some(PictureContext::D3d11Alpha(ref mut alpha_ctx)) = out.context {
            alpha_ctx.destroy();
            assert!(alpha_ctx.ctx.destroyed);
            assert!(alpha_ctx.ctx.picsys.texture.iter().all(|t| t.is_none()));
            assert!(alpha_ctx.ctx.picsys.render_src.iter().all(|s| s.is_none()));
        } else {
            panic!("expected D3d11Alpha context");
        }

        assert!(opaque_released.load(Ordering::SeqCst));
        assert!(alpha_released.load(Ordering::SeqCst));
    }
}
