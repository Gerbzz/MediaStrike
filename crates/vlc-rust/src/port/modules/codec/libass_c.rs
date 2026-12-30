//! Pure-Rust port of `videolan/vlc` `modules/codec/libass.c`.
//!
//! SSA/ASS subtitle decoder and subpicture region compositor modeled on VLC's
//! `libass` decoder module (`modules/codec/libass.c`).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/libass.c`
//! - Copyright (C) 2008-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module shortname (`N_("Subtitles (advanced)")`).
pub const MODULE_SHORTNAME: &str = "Subtitles (advanced)";
/// Module description (`N_("Subtitle renderers using libass")`).
pub const MODULE_DESCRIPTION: &str = "Subtitle renderers using libass";
/// Module capability (`"spu decoder"`).
pub const MODULE_CAPABILITY: &str = "spu decoder";
/// Module priority score (`100`).
pub const MODULE_SCORE: i32 = 100;
/// Configuration key for additional fonts directory (`"ssa-fontsdir"`).
pub const CFG_SSA_FONTSDIR: &str = "ssa-fontsdir";
/// Configuration label (`N_("Additional fonts directory")`).
pub const TEXT_SSA_FONTSDIR: &str = "Additional fonts directory";

/// SSA/ASS input codec FourCC (`VLC_CODEC_SSA`).
pub const VLC_CODEC_SSA: VlcFourcc = VlcFourcc::from_bytes(*b"ssa ");
/// RGBA output chroma FourCC (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Block flag indicating corrupted input data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0080;

/// Subpicture horizontal left alignment (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x01;
/// Subpicture vertical top alignment (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x04;

/// Maximum number of merged subpicture regions produced per frame (`rectangle_t region[4]`).
pub const MAX_SUBPICTURE_REGIONS: usize = 4;

/// Font media types from RFC 9559 (Matroska), section 21.2, plus legacy & MKVToolNix types.
pub const FONT_MIMETYPES: &[&str] = &[
    "font/sfnt",
    "font/ttf",
    "font/otf",
    "font/collection",
    "font/woff",
    "font/woff2",
    // legacy media types
    "application/x-truetype-font",
    "application/x-font-ttf",
    "application/vnd.ms-opentype",
    "application/font-sfnt",
    "application/font-woff",
    // written by MKVToolNix, not (yet) listed in RFC 9559
    "application/x-font-otf",
];

/// Fallback filename extensions for muxers with incorrect font MIME types.
pub const FONT_EXTENSIONS: &[&str] = &[".ttf", ".otf", ".ttc"];

/// Crunchyroll script signature matched by `OldEngineClunkyRollInfoPatch`.
const CRUNCHYROLL_SCRIPT_SIGNATURE: &str = "[http://www.crunchyroll.com/user/";

/// Input stream attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Returns `true` if `attach` represents an embedded font (`IsFontAttachment`).
pub fn is_font_attachment(attach: &InputAttachment) -> bool {
    if FONT_MIMETYPES
        .iter()
        .any(|&mime| attach.mime.eq_ignore_ascii_case(mime))
    {
        return true;
    }

    // Fallback on the extension, for files muxed with a wrong MIME type.
    // Upstream requires `strlen(psz_name) > 4` so bare ".ttf" without a stem is excluded.
    let name_bytes = attach.name.as_bytes();
    if name_bytes.len() > 4 {
        let ext = &name_bytes[name_bytes.len() - 4..];
        for &candidate in FONT_EXTENSIONS {
            if ext.eq_ignore_ascii_case(candidate.as_bytes()) {
                return true;
            }
        }
    }

    false
}

/// Transfer function identifiers (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Unknown,
    Srgb,
}

/// Color primaries identifiers (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Unknown,
    Srgb,
}

/// Color space identifiers (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Unknown,
    Srgb,
}

/// Color quantization range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Unknown,
    Full,
    Limited,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

impl VideoFormat {
    /// Checks format similarity (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.sar == other.sar
            && self.transfer == other.transfer
            && self.primaries == other.primaries
            && self.space == other.space
            && self.color_range == other.color_range
    }
}

/// Elementary stream decoder input format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SSA,
            extra: Vec::new(),
        }
    }
}

/// Font hinting mode (`ASS_Hinting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AssHinting {
    #[default]
    None,
    Light,
    Normal,
    Native,
}

/// Font provider selection (`ASS_DefaultFontProvider`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AssFontProvider {
    None,
    #[default]
    Autodetect,
    CoreText,
    Fontconfig,
    DirectWrite,
}

/// YCbCr matrix tag on an ASS track (`ASS_YCbCrMatrix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AssYCbCrMatrix {
    #[default]
    Default,
    None,
    Bt601Tv,
    Bt601Pc,
    Bt709Tv,
    Bt709Pc,
    Smpte240mTv,
    Smpte240mPc,
    FccTv,
    FccPc,
}

/// Type of a rasterized `ASS_Image` (`TYPE_CHARACTER` / `TYPE_OUTLINE` / `TYPE_SHADOW`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AssImageType {
    #[default]
    Character,
    Outline,
    Shadow,
}

/// Single 8-bit alpha glyph/outline/shadow bitmap (`ASS_Image`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssImage {
    pub w: i32,
    pub h: i32,
    pub stride: i32,
    pub bitmap: Vec<u8>,
    /// Packed `0xRRGGBBAA` where the alpha byte is inverted (`0` = opaque, `255` = transparent).
    pub color: u32,
    pub dst_x: i32,
    pub dst_y: i32,
    pub kind: AssImageType,
}

/// Axis-aligned integer bounding rectangle (`rectangle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rectangle {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rectangle {
    /// Creates a rectangle (`r_create`).
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// Creates a rectangle covering an `AssImage` (`r_img`).
    pub const fn from_image(img: &AssImage) -> Self {
        Self {
            x0: img.dst_x,
            y0: img.dst_y,
            x1: img.dst_x.saturating_add(img.w),
            y1: img.dst_y.saturating_add(img.h),
        }
    }

    /// Expands `self` in place to the bounding box of `self` and `other` (`r_add`).
    pub fn expand(&mut self, other: &Self) {
        self.x0 = self.x0.min(other.x0);
        self.y0 = self.y0.min(other.y0);
        self.x1 = self.x1.max(other.x1);
        self.y1 = self.y1.max(other.y1);
    }

    /// Surface area `(x1 - x0) * (y1 - y0)` (`r_surface`).
    pub const fn surface(&self) -> i64 {
        (self.x1 as i64 - self.x0 as i64) * (self.y1 as i64 - self.y0 as i64)
    }

    /// Checks whether `self` expanded by `(dx, dy)` overlaps `other` (`r_overlap`).
    pub fn overlaps(&self, other: &Self, dx: i32, dy: i32) -> bool {
        self.x0.saturating_sub(dx).max(other.x0) < self.x1.saturating_add(dx).min(other.x1)
            && self.y0.saturating_sub(dy).max(other.y0) < self.y1.saturating_add(dy).min(other.y1)
    }
}

/// Recorded ASS dialogue chunk submitted to `ass_process_chunk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssChunk {
    pub pts_ms: i64,
    pub duration_ms: i64,
    pub data: Vec<u8>,
}

/// ASS subtitle track state (`ASS_Track`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssTrack {
    pub codec_private: Vec<u8>,
    pub chunks: Vec<AssChunk>,
    pub scaled_border_and_shadow: i32,
    pub ycbcr_matrix: AssYCbCrMatrix,
    pub layout_res_x: u32,
    pub layout_res_y: u32,
}

impl AssTrack {
    /// Initializes track header/style state from Matroska/SSA codec private data (`ass_process_codec_private`).
    pub fn process_codec_private(&mut self, extra: &[u8]) {
        self.codec_private = extra.to_vec();
    }

    /// Feeds an encoded ASS event chunk with millisecond timestamp and duration (`ass_process_chunk`).
    pub fn process_chunk(&mut self, data: &[u8], pts_ms: i64, duration_ms: i64) {
        self.chunks.push(AssChunk {
            pts_ms,
            duration_ms,
            data: data.to_vec(),
        });
    }
}

/// Embedded font entry stored in `AssLibrary`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssEmbeddedFont {
    pub name: String,
    pub data: Vec<u8>,
}

/// ASS library context (`ASS_Library`).
#[derive(Debug, Clone, Default)]
pub struct AssLibrary {
    pub fonts: Vec<AssEmbeddedFont>,
    pub fonts_dir: Option<String>,
    pub extract_fonts: bool,
    pub style_overrides: Vec<String>,
    pub messages: Vec<String>,
}

impl AssLibrary {
    /// Initializes a new library instance (`ass_library_init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an embedded font (`ass_add_font`).
    pub fn add_font(&mut self, name: impl Into<String>, data: Vec<u8>) {
        self.fonts.push(AssEmbeddedFont {
            name: name.into(),
            data,
        });
    }

    /// Sets an additional font directory (`ass_set_fonts_dir`).
    pub fn set_fonts_dir(&mut self, dir: impl Into<String>) {
        self.fonts_dir = Some(dir.into());
    }

    /// Enables or disables embedded font extraction (`ass_set_extract_fonts`).
    pub fn set_extract_fonts(&mut self, extract: bool) {
        self.extract_fonts = extract;
    }

    /// Replaces style override rules (`ass_set_style_overrides`).
    pub fn set_style_overrides(&mut self, overrides: Vec<String>) {
        self.style_overrides = overrides;
    }

    /// Appends a diagnostic message (`vlc_ass_msg_handler`).
    pub fn log_message(&mut self, msg: impl Into<String>) {
        self.messages.push(msg.into());
    }
}

/// Output produced by an `AssFrameRasterizer` for a timestamp in milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssRenderResult {
    pub images: Vec<AssImage>,
    pub changed: bool,
}

/// Abstraction for frame rasterization (`ass_render_frame`) so tests or custom
/// pure-Rust renderers can supply glyph bitmaps cleanly.
pub trait AssFrameRasterizer: Send + Sync {
    fn render_frame(&mut self, track: &AssTrack, now_ms: i64, renderer: &AssRendererConfig) -> AssRenderResult;
}

/// Default no-op rasterizer returning an empty bitmap list when no events match.
#[derive(Debug, Default)]
pub struct EmptyAssRasterizer {
    last_render_ms: Option<i64>,
}

impl AssFrameRasterizer for EmptyAssRasterizer {
    fn render_frame(&mut self, _track: &AssTrack, now_ms: i64, _renderer: &AssRendererConfig) -> AssRenderResult {
        let changed = self.last_render_ms != Some(now_ms);
        self.last_render_ms = Some(now_ms);
        AssRenderResult {
            images: Vec::new(),
            changed,
        }
    }
}

/// Renderer configuration parameters (`ASS_Renderer` settings).
#[derive(Debug, Clone, PartialEq)]
pub struct AssRendererConfig {
    pub frame_width: i32,
    pub frame_height: i32,
    pub storage_width: i32,
    pub storage_height: i32,
    pub pixel_aspect: f64,
    pub use_margins: bool,
    pub font_scale: f64,
    pub line_spacing: f64,
    pub hinting: AssHinting,
    pub default_font: Option<String>,
    pub default_family: Option<String>,
    pub font_provider: AssFontProvider,
    pub fontconfig_update: bool,
}

impl Default for AssRendererConfig {
    fn default() -> Self {
        Self {
            frame_width: 0,
            frame_height: 0,
            storage_width: 0,
            storage_height: 0,
            pixel_aspect: 1.0,
            use_margins: false,
            font_scale: 1.0,
            line_spacing: 0.0,
            hinting: AssHinting::None,
            default_font: None,
            default_family: None,
            font_provider: AssFontProvider::Autodetect,
            fontconfig_update: false,
        }
    }
}

/// ASS renderer wrapper (`ASS_Renderer`).
pub struct AssRenderer {
    pub config: AssRendererConfig,
    rasterizer: Box<dyn AssFrameRasterizer>,
}

impl AssRenderer {
    /// Creates a new renderer using `EmptyAssRasterizer` (`ass_renderer_init`).
    pub fn new() -> Self {
        Self {
            config: AssRendererConfig::default(),
            rasterizer: Box::new(EmptyAssRasterizer::default()),
        }
    }

    /// Creates a renderer with a custom `AssFrameRasterizer`.
    pub fn with_rasterizer(rasterizer: Box<dyn AssFrameRasterizer>) -> Self {
        Self {
            config: AssRendererConfig::default(),
            rasterizer,
        }
    }

    pub fn set_rasterizer(&mut self, rasterizer: Box<dyn AssFrameRasterizer>) {
        self.rasterizer = rasterizer;
    }

    pub fn set_frame_size(&mut self, width: i32, height: i32) {
        self.config.frame_width = width;
        self.config.frame_height = height;
    }

    pub fn set_storage_size(&mut self, width: i32, height: i32) {
        self.config.storage_width = width;
        self.config.storage_height = height;
    }

    pub fn set_pixel_aspect(&mut self, par: f64) {
        self.config.pixel_aspect = par;
    }

    pub fn set_use_margins(&mut self, use_margins: bool) {
        self.config.use_margins = use_margins;
    }

    pub fn set_font_scale(&mut self, scale: f64) {
        self.config.font_scale = scale;
    }

    pub fn set_line_spacing(&mut self, spacing: f64) {
        self.config.line_spacing = spacing;
    }

    pub fn set_hinting(&mut self, hinting: AssHinting) {
        self.config.hinting = hinting;
    }

    pub fn set_fonts(
        &mut self,
        default_font: Option<&str>,
        default_family: Option<&str>,
        provider: AssFontProvider,
        update_fontconfig: bool,
    ) {
        self.config.default_font = default_font.map(str::to_owned);
        self.config.default_family = default_family.map(str::to_owned);
        self.config.font_provider = provider;
        self.config.fontconfig_update = update_fontconfig;
    }

    pub fn render_frame(&mut self, track: &AssTrack, now_ms: i64) -> AssRenderResult {
        self.rasterizer.render_frame(track, now_ms, &self.config)
    }
}

impl Default for AssRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Rendered RGBA subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub format: VideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub x: i32,
    pub y: i32,
    pub align: u32,
    pub absolute: bool,
    pub in_window: bool,
}

impl SubpictureRegion {
    /// Allocates a zero-initialized RGBA region (`subpicture_region_New`).
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let width = format.width as usize;
        let height = format.height as usize;
        let pitch = width
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        let len = pitch
            .checked_mul(height)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            format,
            pixels: vec![0u8; len],
            pitch,
            visible_lines: height,
            x: 0,
            y: 0,
            align: 0,
            absolute: false,
            in_window: false,
        })
    }
}

/// Configuration passed to `SubpictureUpdate` (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone)]
pub struct SpuUpdaterConfig {
    pub pts: VlcTick,
    pub prev_video_src: VideoFormat,
    pub curr_video_src: VideoFormat,
    pub prev_video_dst: VideoFormat,
    pub curr_video_dst: VideoFormat,
}

/// Shared protected state of the libass decoder (`decoder_sys_t` fields under `lock`).
pub struct DecoderEngineState {
    pub library: AssLibrary,
    pub renderer: AssRenderer,
    pub track: AssTrack,
}

/// Reference-counted decoder context shared between the decoder and subpicture updaters (`decoder_sys_t`).
pub struct DecoderSys {
    pub state: Mutex<DecoderEngineState>,
}

impl DecoderSys {
    pub fn new(library: AssLibrary, renderer: AssRenderer, track: AssTrack) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(DecoderEngineState {
                library,
                renderer,
                track,
            }),
        })
    }
}

/// Subpicture updater context (`libass_spu_updater_sys_t`).
#[derive(Clone)]
pub struct LibassSpuUpdater {
    pub dec_sys: Arc<DecoderSys>,
    pub pts: VlcTick,
}

/// VLC subpicture unit (`subpicture_t`).
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
    pub updater: Option<LibassSpuUpdater>,
}

impl Subpicture {
    /// Creates an empty subpicture (`decoder_NewSubpicture`).
    pub fn new(updater: LibassSpuUpdater) -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            original_picture_width: 0,
            original_picture_height: 0,
            regions: Vec::new(),
            updater: Some(updater),
        }
    }

    /// Updates and re-rasterizes regions for `cfg` (`SubpictureUpdate`).
    pub fn update(&mut self, cfg: &SpuUpdaterConfig) {
        let Some(updater) = self.updater.as_ref() else {
            return;
        };

        let fmt_src = &cfg.curr_video_src;
        let fmt_dst = &cfg.curr_video_dst;

        let b_fmt_src = fmt_src.visible_width != cfg.prev_video_src.visible_width
            || fmt_src.visible_height != cfg.prev_video_src.visible_height;
        let b_fmt_dst = !cfg.prev_video_dst.is_similar(fmt_dst);

        let Ok(mut engine) = updater.dec_sys.state.lock() else {
            return;
        };

        if b_fmt_src || b_fmt_dst {
            engine
                .renderer
                .set_frame_size(fmt_dst.visible_width as i32, fmt_dst.visible_height as i32);
            engine
                .renderer
                .set_storage_size(fmt_src.visible_width as i32, fmt_src.visible_height as i32);

            let src_ratio = if fmt_src.visible_height > 0 {
                fmt_src.visible_width as f64 / fmt_src.visible_height as f64
            } else {
                1.0
            };
            let dst_ratio = if fmt_dst.visible_height > 0 {
                fmt_dst.visible_width as f64 / fmt_dst.visible_height as f64
            } else {
                1.0
            };
            let par = if src_ratio > 0.0 {
                dst_ratio / src_ratio
            } else {
                1.0
            };
            engine.renderer.set_pixel_aspect(par);
        }

        let stream_date = updater.pts.saturating_add(cfg.pts.saturating_sub(self.start));
        let DecoderEngineState {
            renderer, track, ..
        } = &mut *engine;
        let rendered = renderer.render_frame(track, ms_from_vlc_tick(stream_date));

        if !rendered.changed
            && !b_fmt_src
            && !b_fmt_dst
            && (!rendered.images.is_empty() == !self.regions.is_empty())
        {
            return;
        }

        self.regions.clear();
        self.original_picture_height = fmt_dst.visible_height;
        self.original_picture_width = fmt_dst.visible_width;

        // Merge nearby glyph bitmaps into up to MAX_SUBPICTURE_REGIONS regions to reduce
        // scaler churn and avoid subpixel alignment artifacts.
        let rects = build_regions(
            MAX_SUBPICTURE_REGIONS,
            &rendered.images,
            fmt_dst.width as i32,
            fmt_dst.height as i32,
        );
        if rects.is_empty() {
            return;
        }

        let mut fmt_region = fmt_dst.clone();
        fmt_region.chroma = VLC_CODEC_RGBA;
        fmt_region.x_offset = 0;
        fmt_region.y_offset = 0;
        fmt_region.transfer = TransferFunc::Srgb;
        fmt_region.primaries = ColorPrimaries::Srgb;
        fmt_region.space = ColorSpace::Srgb;
        fmt_region.color_range = ColorRange::Full;

        for rect in rects {
            let w = (rect.x1 - rect.x0).max(0) as u32;
            let h = (rect.y1 - rect.y0).max(0) as u32;
            fmt_region.width = w;
            fmt_region.visible_width = w;
            fmt_region.height = h;
            fmt_region.visible_height = h;

            let Ok(mut region) = SubpictureRegion::new(fmt_region.clone()) else {
                break;
            };
            region.absolute = true;
            region.in_window = false;
            region.x = rect.x0;
            region.y = rect.y0;
            region.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;

            region_draw(&mut region, &rendered.images);
            self.regions.push(region);
        }
    }
}

/// Groups non-empty `ASS_Image` bounding boxes into at most `max_regions` merged rectangles (`BuildRegions`).
pub fn build_regions(
    max_regions: usize,
    images: &[AssImage],
    width: i32,
    height: i32,
) -> Vec<Rectangle> {
    if max_regions == 0 {
        return Vec::new();
    }

    let mut active: Vec<Option<&AssImage>> = images
        .iter()
        .filter(|img| img.w > 0 && img.h > 0)
        .map(Some)
        .collect();
    if active.is_empty() {
        return Vec::new();
    }

    let i_w_inc = ((width + 49) / 50).max(32);
    let i_h_inc = ((height + 99) / 100).max(32);
    // Preserve exact upstream axis assignment (i_maxh = i_w_inc; i_maxw = i_h_inc).
    let max_h = i_w_inc;
    let max_w = i_h_inc;

    let mut regions: Vec<Rectangle> = Vec::with_capacity(max_regions + 1);
    let mut used = 0usize;
    let total = active.len();

    while used < total {
        let Some(first_idx) = active.iter().position(Option::is_some) else {
            break;
        };
        let first_img = active[first_idx].take().expect("checked is_some");
        used += 1;
        regions.push(Rectangle::from_image(first_img));

        loop {
            let mut merged_any = false;
            for slot in &mut active {
                let Some(img) = *slot else {
                    continue;
                };
                let r = Rectangle::from_image(img);

                let mut best: Option<usize> = None;
                let mut best_s = i64::MAX;
                for (k, reg) in regions.iter().enumerate() {
                    if !reg.overlaps(&r, max_w, max_h) {
                        continue;
                    }
                    let s = r.surface();
                    if s < best_s {
                        best_s = s;
                        best = Some(k);
                    }
                }

                if let Some(best_k) = best {
                    regions[best_k].expand(&r);
                    *slot = None;
                    used += 1;
                    merged_any = true;
                }
            }
            if !merged_any {
                break;
            }
        }

        if regions.len() > max_regions {
            let mut best_pair: Option<(usize, usize)> = None;
            let mut best_ds = i64::MAX;

            for i in 0..regions.len() {
                for j in (i + 1)..regions.len() {
                    let mut combined = regions[i];
                    combined.expand(&regions[j]);
                    let ds = combined.surface() - regions[i].surface() - regions[j].surface();
                    if ds < best_ds {
                        best_ds = ds;
                        best_pair = Some((i, j));
                    }
                }
            }

            if let Some((best_i, best_j)) = best_pair {
                let r_j = regions[best_j];
                regions[best_i].expand(&r_j);
                regions.remove(best_j);
            }
        }
    }

    regions
}

/// Alpha-blends all `AssImage` bitmaps falling inside `region` onto its RGBA pixel buffer (`RegionDraw`).
pub fn region_draw(region: &mut SubpictureRegion, images: &[AssImage]) {
    let reg_x = region.x;
    let reg_y = region.y;
    let reg_w = region.format.width as i32;
    let reg_h = region.format.height as i32;
    let pitch_dst = region.pitch;
    let clear_len = pitch_dst
        .saturating_mul(region.visible_lines)
        .min(region.pixels.len());
    region.pixels[..clear_len].fill(0);

    for img in images {
        if img.w <= 0 || img.h <= 0 || img.stride < img.w {
            continue;
        }
        let dst_x = img.dst_x - reg_x;
        let dst_y = img.dst_y - reg_y;
        if dst_x < 0 || dst_x + img.w > reg_w || dst_y < 0 || dst_y + img.h > reg_h {
            continue;
        }

        // Bogus alpha channel is inverted in libass ASS_Image::color.
        let a = (!img.color) & 0xff;
        if a == 0 {
            continue;
        }

        let r = (img.color >> 24) & 0xff;
        let g = (img.color >> 16) & 0xff;
        let b = (img.color >> 8) & 0xff;

        let stride_src = img.stride as usize;
        let img_w = img.w as usize;
        let img_h = img.h as usize;

        for y in 0..img_h {
            let src_row_start = y * stride_src;
            let src_row_end = src_row_start + img_w;
            if src_row_end > img.bitmap.len() {
                break;
            }
            let dst_row_start = (dst_y as usize + y) * pitch_dst + 4 * (dst_x as usize);
            let dst_row_end = dst_row_start + 4 * img_w;
            if dst_row_end > region.pixels.len() {
                break;
            }

            let src_row = &img.bitmap[src_row_start..src_row_end];
            let dst_row = &mut region.pixels[dst_row_start..dst_row_end];

            for (x, &opacity_u8) in src_row.iter().enumerate() {
                let opacity = opacity_u8 as u32;
                if opacity != 0 {
                    let px = &mut dst_row[4 * x..4 * x + 4];
                    let i_an = a * opacity / 255;
                    let i_ao = px[3] as u32;
                    if i_ao == 0 {
                        px[0] = r as u8;
                        px[1] = g as u8;
                        px[2] = b as u8;
                        px[3] = i_an as u8;
                    } else {
                        let i_ani = 255 - i_an;
                        let out_a = 255 - (255 - i_ao) * i_ani / 255;
                        px[3] = out_a as u8;
                        if out_a != 0 {
                            let i_aoni = i_ao * i_ani / 255;
                            px[0] = ((px[0] as u32 * i_aoni + r * i_an) / out_a) as u8;
                            px[1] = ((px[1] as u32 * i_aoni + g * i_an) / out_a) as u8;
                            px[2] = ((px[2] as u32 * i_aoni + b * i_an) / out_a) as u8;
                        }
                    }
                }
            }
        }
    }
}

/// Minimal `atoi` equivalent matching C parsing on `"PlayResX: <num>"` / `"PlayResY: <num>"`.
fn parse_c_uint_prefix(s: &str) -> u32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    let mut acc: i64 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
    }
    let val = if neg { -acc } else { acc };
    val as u32
}

/// Patches `[Script Info]` for older/custom Crunchyroll rendering scripts lacking
/// `LayoutRes*` / `ScaledBorderAndShadow` (`OldEngineClunkyRollInfoPatch`, VLC #27771).
pub fn old_engine_clunky_roll_info_patch(extra: &[u8], track: &mut AssTrack) -> bool {
    if extra.is_empty() {
        return false;
    }

    let text = String::from_utf8_lossy(extra);
    let mut lines = text.lines();
    let Some(first) = lines.next() else {
        return false;
    };
    if !first.starts_with("[Script Info]") {
        return false;
    }

    let mut playres = [0u32; 2];
    let mut hotfix = false;

    for line in lines {
        if line.starts_with('[') {
            break;
        } else if line.starts_with("PlayResX: ") || line.starts_with("PlayResY: ") {
            let axis = if line.as_bytes()[7] == b'X' { 0 } else { 1 };
            playres[axis] = parse_c_uint_prefix(&line[9..]);
        } else if line.starts_with("Original Script: ") {
            hotfix = line.contains(CRUNCHYROLL_SCRIPT_SIGNATURE);
            if !hotfix {
                break;
            }
        } else if line.starts_with("LayoutRes") || line.starts_with("ScaledBorderAndShadow:") {
            // They can still have fixed their mess in the future.
            hotfix = false;
            break;
        }
    }

    if hotfix && playres[0] != 0 && playres[1] != 0 {
        track.scaled_border_and_shadow = 1;
        track.ycbcr_matrix = AssYCbCrMatrix::None;
        track.layout_res_x = playres[0];
        track.layout_res_y = playres[1];
        true
    } else {
        false
    }
}

/// Selects platform default font and family matching `Create()` in `modules/codec/libass.c`.
pub fn platform_default_font() -> (Option<&'static str>, &'static str) {
    #[cfg(target_os = "android")]
    {
        (
            Some("/system/fonts/DroidSans-Bold.ttf"),
            "Droid Sans Bold",
        )
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        (None, "Helvetica Neue")
    }
    #[cfg(not(any(target_os = "android", target_os = "macos", target_os = "ios")))]
    {
        (None, "Arial")
    }
}

/// Options used when opening `LibassDecoder` (`Create`).
#[derive(Debug, Clone, Default)]
pub struct LibassCreateOptions {
    pub attachments: Vec<InputAttachment>,
    pub ssa_fontsdir: Option<String>,
}

/// Pure-Rust `libass` SPU decoder (`decoder_t` + `decoder_sys_t`).
pub struct LibassDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: VideoFormat,
    sys: Arc<DecoderSys>,
    last_pts: VlcTick,
    max_stop: VlcTick,
}

impl LibassDecoder {
    /// Opens the libass decoder for `fmt_in` (`Create`).
    pub fn open(fmt_in: EsFormat, opts: LibassCreateOptions) -> VlcResult<Self> {
        Self::open_with_rasterizer(fmt_in, opts, Box::new(EmptyAssRasterizer::default()))
    }

    /// Opens the libass decoder with an explicit `AssFrameRasterizer`.
    pub fn open_with_rasterizer(
        fmt_in: EsFormat,
        opts: LibassCreateOptions,
        rasterizer: Box<dyn AssFrameRasterizer>,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_SSA {
            return Err(VlcError::Unsupported(format!(
                "unsupported SPU codec {}, expected {}",
                fmt_in.codec, VLC_CODEC_SSA
            )));
        }

        let mut library = AssLibrary::new();
        for attach in &opts.attachments {
            if is_font_attachment(attach) {
                library.log_message(format!("adding embedded font {}", attach.name));
                library.add_font(attach.name.clone(), attach.data.clone());
            }
        }

        if let Some(fonts_dir) = opts.ssa_fontsdir {
            library.set_fonts_dir(fonts_dir);
        }
        library.set_extract_fonts(true);
        library.set_style_overrides(Vec::new());

        let mut renderer = AssRenderer::with_rasterizer(rasterizer);
        renderer.set_use_margins(false);
        renderer.set_font_scale(1.0);
        renderer.set_line_spacing(0.0);

        let (default_font, default_family) = platform_default_font();
        renderer.set_fonts(
            default_font,
            Some(default_family),
            AssFontProvider::Autodetect,
            false,
        );
        // Anything else than NONE will break smooth img updating.
        renderer.set_hinting(AssHinting::None);

        let mut track = AssTrack::default();
        track.process_codec_private(&fmt_in.extra);
        old_engine_clunky_roll_info_patch(&fmt_in.extra, &mut track);

        let fmt_out = VideoFormat {
            chroma: VLC_CODEC_RGBA,
            ..VideoFormat::default()
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: DecoderSys::new(library, renderer, track),
            last_pts: VLC_TICK_INVALID,
            max_stop: VLC_TICK_INVALID,
        })
    }

    /// Returns a handle to the shared decoder state (`DecSysHold`).
    pub fn sys(&self) -> Arc<DecoderSys> {
        Arc::clone(&self.sys)
    }

    /// Flushes timestamp tracking on discontinuity/seek (`Flush`).
    pub fn flush(&mut self) {
        self.max_stop = VLC_TICK_INVALID;
        self.last_pts = VLC_TICK_INVALID;
    }

    /// Decodes a single SSA/ASS frame (`DecodeBlock`), returning an optional new `Subpicture`.
    pub fn decode_block(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(block) = block else {
            // No drain.
            return Ok(None);
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            self.flush();
            return Ok(None);
        }

        if block.data.is_empty() || block.data[0] == 0 {
            return Ok(None);
        }

        let mut spu = None;
        if block.pts != self.last_pts {
            let updater = LibassSpuUpdater {
                dec_sys: Arc::clone(&self.sys),
                pts: block.pts,
            };
            let mut subpic = Subpicture::new(updater);
            subpic.start = block.pts;
            subpic.stop = self.max_stop.max(block.pts.saturating_add(block.length));
            subpic.ephemer = true;

            self.max_stop = subpic.stop;
            spu = Some(subpic);
        }

        self.last_pts = block.pts;

        if let Ok(mut engine) = self.sys.state.lock() {
            engine.track.process_chunk(
                &block.data,
                ms_from_vlc_tick(block.pts),
                ms_from_vlc_tick(block.length),
            );
        }

        Ok(spu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRasterizer {
        images: Vec<AssImage>,
    }

    impl AssFrameRasterizer for MockRasterizer {
        fn render_frame(
            &mut self,
            _track: &AssTrack,
            _now_ms: i64,
            _renderer: &AssRendererConfig,
        ) -> AssRenderResult {
            AssRenderResult {
                images: self.images.clone(),
                changed: true,
            }
        }
    }

    #[test]
    fn font_attachment_detection_matches_rfc9559_and_extensions() {
        let sfnt = InputAttachment {
            name: "embedded".into(),
            mime: "FONT/SFNT".into(),
            data: vec![1, 2, 3],
        };
        assert!(is_font_attachment(&sfnt));

        let mkv = InputAttachment {
            name: "font.bin".into(),
            mime: "application/x-font-otf".into(),
            data: vec![],
        };
        assert!(is_font_attachment(&mkv));

        let fallback_ext = InputAttachment {
            name: "MyFont.TTF".into(),
            mime: "application/octet-stream".into(),
            data: vec![],
        };
        assert!(is_font_attachment(&fallback_ext));

        let too_short_ext = InputAttachment {
            name: ".ttf".into(),
            mime: "application/octet-stream".into(),
            data: vec![],
        };
        assert!(!is_font_attachment(&too_short_ext));

        let image = InputAttachment {
            name: "cover.png".into(),
            mime: "image/png".into(),
            data: vec![],
        };
        assert!(!is_font_attachment(&image));
    }

    #[test]
    fn crunchyroll_clunky_roll_info_patch_applies_and_respects_guards() {
        let legacy_script = b"[Script Info]\n\
            Title: Test\n\
            Original Script: [http://www.crunchyroll.com/user/testuser]\n\
            PlayResX: 1280\n\
            PlayResY: 720\n\
            [V4+ Styles]\n";

        let mut track = AssTrack::default();
        assert!(old_engine_clunky_roll_info_patch(legacy_script, &mut track));
        assert_eq!(track.scaled_border_and_shadow, 1);
        assert_eq!(track.ycbcr_matrix, AssYCbCrMatrix::None);
        assert_eq!(track.layout_res_x, 1280);
        assert_eq!(track.layout_res_y, 720);

        // If LayoutRes or ScaledBorderAndShadow is already present, patch must be skipped.
        let fixed_script = b"[Script Info]\n\
            Original Script: [http://www.crunchyroll.com/user/testuser]\n\
            PlayResX: 1920\n\
            PlayResY: 1080\n\
            LayoutResX: 1920\n";
        let mut clean_track = AssTrack::default();
        assert!(!old_engine_clunky_roll_info_patch(fixed_script, &mut clean_track));
        assert_eq!(clean_track.scaled_border_and_shadow, 0);
    }

    #[test]
    fn build_regions_merges_nearby_glyphs_and_caps_at_max_regions() {
        let make_img = |x: i32, y: i32, w: i32, h: i32| AssImage {
            w,
            h,
            stride: w,
            bitmap: vec![255; (w * h) as usize],
            color: 0xFFFFFF00,
            dst_x: x,
            dst_y: y,
            kind: AssImageType::Character,
        };

        // Two adjacent glyphs should merge into one region, while distant clusters
        // exceeding max_regions (4) should be reduced to <= 4 regions.
        let images = vec![
            make_img(10, 10, 10, 10),
            make_img(22, 10, 10, 10),
            make_img(200, 10, 10, 10),
            make_img(10, 200, 10, 10),
            make_img(200, 200, 10, 10),
            make_img(400, 400, 10, 10),
            make_img(700, 500, 10, 10),
        ];

        let regions = build_regions(MAX_SUBPICTURE_REGIONS, &images, 1280, 720);
        assert!(!regions.is_empty());
        assert!(regions.len() <= MAX_SUBPICTURE_REGIONS);
    }

    #[test]
    fn decode_block_and_subpicture_update_blends_inverted_alpha_rgba() {
        let glyph = AssImage {
            w: 2,
            h: 1,
            stride: 2,
            bitmap: vec![255, 128],
            // R=0xFF, G=0x80, B=0x40, inverted alpha=0x00 => opaque a=255.
            color: 0xFF804000,
            dst_x: 10,
            dst_y: 20,
            kind: AssImageType::Character,
        };

        let mut dec = LibassDecoder::open_with_rasterizer(
            EsFormat::default(),
            LibassCreateOptions::default(),
            Box::new(MockRasterizer {
                images: vec![glyph],
            }),
        )
        .expect("SSA codec should open");

        let mut frame = VlcFrame::new(b"0,0,Default,,0,0,0,,Hello".to_vec());
        frame.pts = vlc_tick_from_ms(1_000);
        frame.length = vlc_tick_from_ms(500);

        let mut spu = dec
            .decode_block(Some(&frame))
            .expect("decode succeeds")
            .expect("new PTS emits subpicture");
        assert!(spu.ephemer);
        assert_eq!(spu.start, vlc_tick_from_ms(1_000));
        assert_eq!(spu.stop, vlc_tick_from_ms(1_500));

        // Duplicate PTS appends chunk without emitting a second subpicture.
        assert!(dec.decode_block(Some(&frame)).unwrap().is_none());

        let dst_fmt = VideoFormat {
            chroma: VLC_CODEC_RGBA,
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
            ..VideoFormat::default()
        };
        let cfg = SpuUpdaterConfig {
            pts: vlc_tick_from_ms(1_100),
            prev_video_src: VideoFormat::default(),
            curr_video_src: dst_fmt.clone(),
            prev_video_dst: VideoFormat::default(),
            curr_video_dst: dst_fmt,
        };
        spu.update(&cfg);

        assert_eq!(spu.regions.len(), 1);
        let reg = &spu.regions[0];
        assert_eq!(reg.x, 10);
        assert_eq!(reg.y, 20);
        assert_eq!(&reg.pixels[0..4], &[0xFF, 0x80, 0x40, 255]);
        assert_eq!(&reg.pixels[4..8], &[0xFF, 0x80, 0x40, 128]);
    }
}
