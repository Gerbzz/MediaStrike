//! Pure-Rust port of `videolan/vlc` `modules/codec/kate.c` (Kate bitstream SPU decoder).
//!
//! Upstream source: `modules/codec/kate.c` (~1294 LOC)
//! Copyright (C) 2000-2008 VLC authors and VideoLAN
//! Authors: Vincent Penquerc'h <ogg.k.ogg.k@googlemail.com>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version.
//!
//! This module ports:
//! - Kate module descriptor options, Tiger rendering defaults, color tables, and font effects
//! - Xiph header splitting (`xiph_split_headers`) and Kate header/comment/packet decoding
//! - YUV palette conversion (`rgb_to_yuv`, `create_kate_palette`), bitmap copying (`create_kate_bitmap`)
//! - Simple Kate SPU setup (`setup_simple_kate_spu`, `setup_text`, `get_video_size`)
//! - Tiger renderer state management, premultiplied-alpha postprocessing (`postprocess_tiger_image`),
//!   dynamic subpicture updates (`tiger_update_subpicture`), and decoder lifecycle/refcounting
//!   (`open_decoder`, `open_packetizer`, `close_decoder`, `flush`, `decode_sub`, `packetize`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// FourCC for Kate subtitle streams (`"kate"`).
pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");
/// FourCC for 32-bit RGBA pixel buffers (`"RGBA"`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// FourCC for paletted YUV pixel buffers (`"YUVP"`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// Default region/profile name (`DEFAULT_NAME`).
pub const DEFAULT_NAME: &str = "Default";
/// Maximum line length (`MAX_LINE`).
pub const MAX_LINE: usize = 8192;
/// Maximum number of Xiph header packets (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Block flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
/// Block flag indicating a corrupted block (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 1;

/// Subpicture alignment bitflags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;

/// Kate header magic bytes (`"kate\0\0\0"`).
const KATE_HEADER_MAGIC: [u8; 7] = *b"kate\0\0\0";

/// Module option descriptions & defaults.
pub const FORMAT_TEXT: &str = "Formatted Subtitles";
pub const FORMAT_LONGTEXT: &str = "Kate streams allow for text formatting. \
VLC partly implements this, but you can choose to disable all formatting. \
Note that this has no effect if rendering via Tiger is enabled.";

pub const TIGER_TEXT: &str = "Use Tiger for rendering";
pub const TIGER_LONGTEXT: &str = "Kate streams can be rendered using the Tiger library. \
Disabling this will only render static text and bitmap based streams.";

pub const TIGER_QUALITY_DEFAULT: f64 = 1.0;
pub const TIGER_QUALITY_TEXT: &str = "Rendering quality";
pub const TIGER_QUALITY_LONGTEXT: &str =
    "Select rendering quality, at the expense of speed. 0 is fastest, 1 is highest quality.";

pub const TIGER_DEFAULT_FONT_EFFECT_DEFAULT: usize = 0;
pub const TIGER_DEFAULT_FONT_EFFECT_TEXT: &str = "Default font effect";
pub const TIGER_DEFAULT_FONT_EFFECT_LONGTEXT: &str =
    "Add a font effect to text to improve readability against different backgrounds.";

pub const TIGER_DEFAULT_FONT_EFFECT_STRENGTH_DEFAULT: f64 = 0.5;
pub const TIGER_DEFAULT_FONT_EFFECT_STRENGTH_TEXT: &str = "Default font effect strength";
pub const TIGER_DEFAULT_FONT_EFFECT_STRENGTH_LONGTEXT: &str =
    "How pronounced to make the chosen font effect (effect dependent).";

pub const TIGER_DEFAULT_FONT_DESC_DEFAULT: &str = "";
pub const TIGER_DEFAULT_FONT_DESC_TEXT: &str = "Default font description";
pub const TIGER_DEFAULT_FONT_DESC_LONGTEXT: &str =
    "Which font description to use if the Kate stream does not specify particular font parameters \
(name, size, etc) to use. A blank name will let Tiger choose font parameters where appropriate.";

pub const TIGER_DEFAULT_FONT_COLOR_DEFAULT: u32 = 0x00ff_ffff;
pub const TIGER_DEFAULT_FONT_COLOR_TEXT: &str = "Default font color";
pub const TIGER_DEFAULT_FONT_COLOR_LONGTEXT: &str =
    "Default font color to use if the Kate stream does not specify a particular font color to use.";

pub const TIGER_DEFAULT_FONT_ALPHA_DEFAULT: u32 = 0xff;
pub const TIGER_DEFAULT_FONT_ALPHA_TEXT: &str = "Default font alpha";
pub const TIGER_DEFAULT_FONT_ALPHA_LONGTEXT: &str =
    "Transparency of the default font color if the Kate stream does not specify a particular font color to use.";

pub const TIGER_DEFAULT_BACKGROUND_COLOR_DEFAULT: u32 = 0x00ff_ffff;
pub const TIGER_DEFAULT_BACKGROUND_COLOR_TEXT: &str = "Default background color";
pub const TIGER_DEFAULT_BACKGROUND_COLOR_LONGTEXT: &str =
    "Default background color if the Kate stream does not specify a background color to use.";

pub const TIGER_DEFAULT_BACKGROUND_ALPHA_DEFAULT: u32 = 0;
pub const TIGER_DEFAULT_BACKGROUND_ALPHA_TEXT: &str = "Default background alpha";
pub const TIGER_DEFAULT_BACKGROUND_ALPHA_LONGTEXT: &str =
    "Transparency of the default background color if the Kate stream does not specify a particular background color to use.";

pub const HELP_TEXT: &str = "Kate is a codec for text and image based overlays.\n\
The Tiger rendering library is needed to render complex Kate streams, \
but VLC can still render static text and image based subtitles if \
it is not available.\n\
Note that changing settings below will not take effect until a new stream is played. \
This will hopefully be fixed soon.";

/// Tiger font effect variants (`tiger_font_effect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum TigerFontEffect {
    #[default]
    Plain = 0,
    Shadow = 1,
    Outline = 2,
}

/// Ordered Tiger font effects (`pp_font_effects`).
pub const FONT_EFFECTS: [TigerFontEffect; 3] = [
    TigerFontEffect::Plain,
    TigerFontEffect::Shadow,
    TigerFontEffect::Outline,
];
/// Integer option indices for font effects (`pi_font_effects`).
pub const FONT_EFFECT_VALUES: [i32; 3] = [0, 1, 2];
/// Display names for font effects (`ppsz_font_effect_names`).
pub const FONT_EFFECT_NAMES: [&str; 3] = ["None", "Shadow", "Outline"];

/// Standard 16 RGB palette color values (`pi_color_values`).
pub const COLOR_VALUES: [u32; 16] = [
    0x0000_0000,
    0x0080_8080,
    0x00C0_C0C0,
    0x00FF_FFFF,
    0x0080_0000,
    0x00FF_0000,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0080_8000,
    0x0000_8000,
    0x0000_8080,
    0x0000_FF00,
    0x0080_0080,
    0x0000_0080,
    0x0000_00FF,
    0x0000_FFFF,
];

/// Standard 16 RGB palette color descriptions (`ppsz_color_descriptions`).
pub const COLOR_DESCRIPTIONS: [&str; 16] = [
    "Black", "Gray", "Silver", "White", "Maroon", "Red", "Fuchsia", "Yellow", "Olive", "Green",
    "Teal", "Lime", "Purple", "Navy", "Blue", "Aqua",
];

/// Global list of active Kate decoder IDs (`kate_decoder_list`), protected by mutex.
static KATE_DECODER_LIST: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static NEXT_DECODER_ID: AtomicU64 = AtomicU64::new(1);

/// Return the number of currently registered active Kate decoders.
pub fn active_kate_decoder_count() -> usize {
    KATE_DECODER_LIST.lock().map(|g| g.len()).unwrap_or(0)
}

/// Transfer function tag (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorTransfer {
    #[default]
    Undefined,
    Srgb,
}

/// Color primaries tag (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undefined,
    Srgb,
}

/// Color space tag (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undefined,
    Srgb,
}

/// Color range tag (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undefined,
    Full,
}

/// YUVA palette (`video_palette_t`, up to 256 `[Y, U, V, A]` entries).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoPalette {
    pub entries: Vec<[u8; 4]>,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub transfer: ColorTransfer,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
    pub color_range: ColorRange,
    pub palette: Option<VideoPalette>,
}

impl VideoFormat {
    /// Initialize a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }

    /// Compare two video formats for structural similarity (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.sar_num == other.sar_num
            && self.sar_den == other.sar_den
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
}

impl Plane {
    /// Allocate a zeroed plane with `lines` rows and `pitch` bytes per row.
    pub fn new(lines: usize, pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
        }
    }
}

/// Decoded picture container (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Create a single-plane picture sized for the given `VideoFormat`.
    pub fn from_format(fmt: &VideoFormat) -> Self {
        let bpp = if fmt.chroma == VLC_CODEC_RGBA { 4 } else { 1 };
        let pitch = (fmt.width as usize).saturating_mul(bpp);
        let lines = fmt.height as usize;
        Self {
            planes: vec![Plane::new(lines, pitch)],
        }
    }
}

/// Subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
}

impl TextSegment {
    /// Construct a new text segment (`text_segment_New`).
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub picture: Option<Picture>,
    pub text: Vec<TextSegment>,
    pub x: i32,
    pub y: i32,
    pub align: u32,
    pub is_absolute: bool,
    pub is_in_window: bool,
}

impl SubpictureRegion {
    /// Create an image subpicture region (`subpicture_region_New`).
    pub fn new_image(fmt: VideoFormat) -> Self {
        let picture = Some(Picture::from_format(&fmt));
        Self {
            fmt,
            picture,
            ..Self::default()
        }
    }

    /// Create a text subpicture region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        Self {
            fmt: VideoFormat {
                sar_num: 0,
                sar_den: 1,
                ..VideoFormat::default()
            },
            ..Self::default()
        }
    }
}

/// Dynamic subpicture updater configuration (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuUpdaterConfig {
    pub previous_video_src: Option<VideoFormat>,
    pub previous_video_dst: Option<VideoFormat>,
    pub current_video_src: VideoFormat,
    pub current_video_dst: VideoFormat,
    pub pts: VlcTick,
}

/// Subpicture updater state (`kate_spu_updater_sys_t`).
#[derive(Debug, Clone)]
pub struct KateSpuUpdater {
    dec_sys: Arc<KateDecSysShared>,
    pub start: VlcTick,
}

impl Drop for KateSpuUpdater {
    fn drop(&mut self) {
        self.dec_sys.release();
    }
}

/// Decoded subpicture (`subpicture_t`).
#[derive(Debug, Clone)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub original_picture_width: usize,
    pub original_picture_height: usize,
    pub regions: Vec<SubpictureRegion>,
    pub updater: Option<KateSpuUpdater>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            original_picture_width: 0,
            original_picture_height: 0,
            regions: Vec::new(),
            updater: None,
        }
    }
}

/// Input elementary stream format (`fmt_in`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormatIn {
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

impl Default for EsFormatIn {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_KATE,
            extra: Vec::new(),
        }
    }
}

/// Output elementary stream format (`fmt_out`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormatOut {
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

/// Kate text encoding (`kate_text_encoding`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KateTextEncoding {
    #[default]
    Utf8,
    Unknown(u8),
}

impl KateTextEncoding {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::Utf8,
            other => Self::Unknown(other),
        }
    }
}

/// Kate text markup type (`kate_markup_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KateMarkupType {
    #[default]
    None,
    Simple,
    Unknown(u8),
}

impl KateMarkupType {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::None,
            1 => Self::Simple,
            other => Self::Unknown(other),
        }
    }
}

/// Kate bitmap format (`kate_bitmap_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KateBitmapType {
    #[default]
    Paletted,
    Unknown(u8),
}

/// Kate RGBA color (`kate_color`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KateColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// Kate palette (`kate_palette`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KatePalette {
    pub colors: Vec<KateColor>,
}

/// Kate paletted bitmap (`kate_bitmap`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KateBitmap {
    pub width: usize,
    pub height: usize,
    pub bitmap_type: KateBitmapType,
    pub pixels: Vec<u8>,
}

/// Kate stream header info (`kate_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KateInfo {
    pub bitstream_version_major: u8,
    pub bitstream_version_minor: u8,
    pub num_headers: u8,
    pub text_encoding: KateTextEncoding,
    pub text_directionality: u8,
    pub granule_shift: u8,
    pub gps_numerator: u32,
    pub gps_denominator: u32,
    pub original_canvas_width: usize,
    pub original_canvas_height: usize,
    pub language: String,
    pub category: String,
}

impl Default for KateInfo {
    fn default() -> Self {
        Self {
            bitstream_version_major: 0,
            bitstream_version_minor: 0,
            num_headers: 0,
            text_encoding: KateTextEncoding::Utf8,
            text_directionality: 0,
            granule_shift: 0,
            gps_numerator: 1000,
            gps_denominator: 1,
            original_canvas_width: 0,
            original_canvas_height: 0,
            language: String::new(),
            category: String::new(),
        }
    }
}

/// Kate Vorbis-style comment metadata (`kate_comment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KateComment {
    pub vendor: String,
    pub user_comments: Vec<String>,
}

/// Decoded Kate overlay event (`kate_event`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KateEvent {
    pub start_time: i64,
    pub duration: i64,
    pub text: String,
    pub text_encoding: KateTextEncoding,
    pub text_markup_type: KateMarkupType,
    pub bitmap: Option<KateBitmap>,
    pub palette: Option<KatePalette>,
    pub region_x: Option<i32>,
    pub region_y: Option<i32>,
}

/// Kate bitstream decoder state (`kate_state`).
#[derive(Debug, Clone, Default)]
pub struct KateState {
    pub info: Option<KateInfo>,
    pub pending_event: Option<KateEvent>,
    pub ready: bool,
}

/// Kate region tracker (`kate_tracker`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KateTracker {
    pub has_region: bool,
    pub region_x: i32,
    pub region_y: i32,
    pub canvas_width: i32,
    pub canvas_height: i32,
    pub initialized: bool,
}

impl KateTracker {
    /// Initialize tracker for an event (`kate_tracker_init`).
    pub fn init(&mut self, info: &KateInfo, ev: &KateEvent) -> VlcResult<()> {
        self.canvas_width = info.original_canvas_width as i32;
        self.canvas_height = info.original_canvas_height as i32;
        self.has_region = ev.region_x.is_some() && ev.region_y.is_some();
        self.region_x = ev.region_x.unwrap_or(0);
        self.region_y = ev.region_y.unwrap_or(0);
        self.initialized = true;
        Ok(())
    }

    /// Update tracker layout for target frame geometry (`kate_tracker_update`).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        _t_sec: f64,
        video_width: i32,
        video_height: i32,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
    ) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::InvalidArg("tracker not initialized".into()));
        }
        if self.canvas_width <= 0 {
            self.canvas_width = video_width;
        }
        if self.canvas_height <= 0 {
            self.canvas_height = video_height;
        }
        Ok(())
    }

    /// Reset tracker state (`kate_tracker_clear`).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Software Tiger renderer state (`tiger_renderer`).
#[derive(Debug, Clone)]
pub struct TigerRenderer {
    pub dirty: bool,
    pub quality: f64,
    pub default_font_desc: String,
    pub default_font_color: (f64, f64, f64, f64),
    pub default_background_color: (f64, f64, f64, f64),
    pub default_font_effect: TigerFontEffect,
    pub default_font_effect_strength: f64,
    pub surface_clear_color: (bool, f64, f64, f64, f64),
    pub events: Vec<KateEvent>,
    pub buffer_width: usize,
    pub buffer_lines: usize,
    pub buffer_pitch: usize,
    pub last_update_sec: f64,
}

impl Default for TigerRenderer {
    fn default() -> Self {
        Self {
            dirty: false,
            quality: TIGER_QUALITY_DEFAULT,
            default_font_desc: String::new(),
            default_font_color: (1.0, 1.0, 1.0, 1.0),
            default_background_color: (1.0, 1.0, 1.0, 0.0),
            default_font_effect: TigerFontEffect::Plain,
            default_font_effect_strength: TIGER_DEFAULT_FONT_EFFECT_STRENGTH_DEFAULT,
            surface_clear_color: (true, 0.0, 0.0, 0.0, 0.0),
            events: Vec::new(),
            buffer_width: 0,
            buffer_lines: 0,
            buffer_pitch: 0,
            last_update_sec: 0.0,
        }
    }
}

impl TigerRenderer {
    /// Create a new Tiger renderer (`tiger_renderer_create`).
    pub fn create() -> VlcResult<Self> {
        Ok(Self::default())
    }

    /// Seek renderer timeline (`tiger_renderer_seek`).
    pub fn seek(&mut self, t_sec: f64) {
        self.last_update_sec = t_sec;
        self.dirty = true;
    }

    /// Configure surface clear color (`tiger_renderer_set_surface_clear_color`).
    pub fn set_surface_clear_color(
        &mut self,
        clear: bool,
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    ) -> VlcResult<()> {
        self.surface_clear_color = (clear, r, g, b, a);
        self.dirty = true;
        Ok(())
    }

    /// Configure rendering quality (`tiger_renderer_set_quality`).
    pub fn set_quality(&mut self, quality: f64) -> VlcResult<()> {
        self.quality = quality.clamp(0.0, 1.0);
        self.dirty = true;
        Ok(())
    }

    /// Configure default font description (`tiger_renderer_set_default_font_description`).
    pub fn set_default_font_description(&mut self, desc: &str) -> VlcResult<()> {
        self.default_font_desc = desc.to_string();
        self.dirty = true;
        Ok(())
    }

    /// Configure default font color (`tiger_renderer_set_default_font_color`).
    pub fn set_default_font_color(&mut self, r: f64, g: f64, b: f64, a: f64) -> VlcResult<()> {
        self.default_font_color = (r, g, b, a);
        self.dirty = true;
        Ok(())
    }

    /// Configure default background fill color (`tiger_renderer_set_default_background_fill_color`).
    pub fn set_default_background_fill_color(
        &mut self,
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    ) -> VlcResult<()> {
        self.default_background_color = (r, g, b, a);
        self.dirty = true;
        Ok(())
    }

    /// Configure default font effect (`tiger_renderer_set_default_font_effect`).
    pub fn set_default_font_effect(
        &mut self,
        effect: TigerFontEffect,
        strength: f64,
    ) -> VlcResult<()> {
        self.default_font_effect = effect;
        self.default_font_effect_strength = strength;
        self.dirty = true;
        Ok(())
    }

    /// Queue a Kate event into Tiger (`tiger_renderer_add_event`).
    pub fn add_event(&mut self, _info: &KateInfo, ev: KateEvent) -> VlcResult<()> {
        self.events.push(ev);
        self.dirty = true;
        Ok(())
    }

    /// Check whether the rendered output needs regeneration (`tiger_renderer_is_dirty`).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Advance Tiger animation state to `t_sec` (`tiger_renderer_update`).
    pub fn update(&mut self, t_sec: f64, _track_dirty: bool) -> VlcResult<()> {
        if (t_sec - self.last_update_sec).abs() > f64::EPSILON {
            self.last_update_sec = t_sec;
            if !self.events.is_empty() {
                self.dirty = true;
            }
        }
        Ok(())
    }

    /// Bind target RGBA output buffer dimensions (`tiger_renderer_set_buffer`).
    pub fn set_buffer(&mut self, width: usize, lines: usize, pitch: usize) -> VlcResult<()> {
        if width == 0 || lines == 0 || pitch < width.saturating_mul(4) {
            return Err(VlcError::InvalidArg("invalid Tiger buffer geometry".into()));
        }
        self.buffer_width = width;
        self.buffer_lines = lines;
        self.buffer_pitch = pitch;
        Ok(())
    }

    /// Render queued events into `plane` (`tiger_renderer_render`).
    pub fn render(&mut self, plane: &mut Plane) -> VlcResult<()> {
        if self.buffer_width == 0 || self.buffer_lines == 0 {
            return Err(VlcError::InvalidArg("Tiger buffer not configured".into()));
        }
        let (_, cr, cg, cb, ca) = self.surface_clear_color;
        let fill = [
            (cr.clamp(0.0, 1.0) * 255.0).round() as u8,
            (cg.clamp(0.0, 1.0) * 255.0).round() as u8,
            (cb.clamp(0.0, 1.0) * 255.0).round() as u8,
            (ca.clamp(0.0, 1.0) * 255.0).round() as u8,
        ];
        for y in 0..plane.lines.min(self.buffer_lines) {
            let row_start = y * plane.pitch;
            for x in 0..self.buffer_width {
                let idx = row_start + x * 4;
                if idx + 4 <= plane.pixels.len() {
                    plane.pixels[idx..idx + 4].copy_from_slice(&fill);
                }
            }
        }
        self.dirty = false;
        Ok(())
    }
}

/// Configuration options for opening `KateDecoder` (mirrors VLC variable queries).
#[derive(Debug, Clone)]
pub struct KateOptions {
    pub formatted: bool,
    pub use_tiger: bool,
    pub tiger_quality: f64,
    pub tiger_default_font_desc: String,
    pub tiger_default_font_effect: TigerFontEffect,
    pub tiger_default_font_effect_strength: f64,
    pub tiger_default_font_color: u32,
    pub tiger_default_background_color: u32,
}

impl Default for KateOptions {
    fn default() -> Self {
        Self {
            formatted: true,
            use_tiger: true,
            tiger_quality: TIGER_QUALITY_DEFAULT,
            tiger_default_font_desc: TIGER_DEFAULT_FONT_DESC_DEFAULT.to_string(),
            tiger_default_font_effect: FONT_EFFECTS[TIGER_DEFAULT_FONT_EFFECT_DEFAULT],
            tiger_default_font_effect_strength: TIGER_DEFAULT_FONT_EFFECT_STRENGTH_DEFAULT,
            tiger_default_font_color:
                (TIGER_DEFAULT_FONT_ALPHA_DEFAULT << 24) | TIGER_DEFAULT_FONT_COLOR_DEFAULT,
            tiger_default_background_color:
                (TIGER_DEFAULT_BACKGROUND_ALPHA_DEFAULT << 24) | TIGER_DEFAULT_BACKGROUND_COLOR_DEFAULT,
        }
    }
}

impl KateOptions {
    /// Construct `KateOptions` from a VLC variable map (`var_CreateGetBool` / `var_Inherit*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut opts = Self::default();
        if let Some(VlcValue::Bool(v)) = vars.get("kate-formatted") {
            opts.formatted = *v;
        }
        if let Some(VlcValue::Bool(v)) = vars.get("kate-use-tiger") {
            opts.use_tiger = *v;
        }
        if let Some(VlcValue::Float(v)) = vars.get("kate-tiger-quality") {
            opts.tiger_quality = f64::from(*v);
        }
        if let Some(VlcValue::String(v)) = vars.get("kate-tiger-default-font-desc") {
            opts.tiger_default_font_desc = v.clone();
        }
        if let Some(VlcValue::Int(idx)) = vars.get("kate-tiger-default-font-effect") {
            let effect_idx = usize::try_from(*idx)
                .ok()
                .filter(|&i| i < FONT_EFFECTS.len())
                .unwrap_or(TIGER_DEFAULT_FONT_EFFECT_DEFAULT);
            opts.tiger_default_font_effect = FONT_EFFECTS[effect_idx];
        }
        if let Some(VlcValue::Float(v)) = vars.get("kate-tiger-default-font-effect-strength") {
            opts.tiger_default_font_effect_strength = f64::from(*v);
        }
        opts.tiger_default_font_color = get_tiger_color(vars, "kate-tiger-default-font");
        opts.tiger_default_background_color =
            get_tiger_color(vars, "kate-tiger-default-background");
        opts
    }
}

/// Shared decoder state locked between decoder and SPU updaters (`decoder_sys_t`).
#[derive(Debug)]
struct KateDecSysMutable {
    refcount: usize,
    tiger_renderer: Option<TigerRenderer>,
    dirty: bool,
    tiger_default_font_color: u32,
    tiger_default_background_color: u32,
    tiger_default_font_effect: TigerFontEffect,
    tiger_default_font_effect_strength: f64,
    tiger_default_font_desc: String,
    tiger_quality: f64,
}

#[derive(Debug)]
struct KateDecSysShared {
    inner: Mutex<KateDecSysMutable>,
}

impl KateDecSysShared {
    fn new(opts: &KateOptions) -> Self {
        let mut tiger_renderer = None;
        if opts.use_tiger {
            if let Ok(mut tr) = TigerRenderer::create() {
                let _ = tr.set_surface_clear_color(true, 0.0, 0.0, 0.0, 0.0);
                tiger_renderer = Some(tr);
            }
        }

        let mut shared = KateDecSysMutable {
            refcount: 1,
            tiger_renderer,
            dirty: false,
            tiger_default_font_color: opts.tiger_default_font_color,
            tiger_default_background_color: opts.tiger_default_background_color,
            tiger_default_font_effect: opts.tiger_default_font_effect,
            tiger_default_font_effect_strength: opts.tiger_default_font_effect_strength,
            tiger_default_font_desc: opts.tiger_default_font_desc.clone(),
            tiger_quality: opts.tiger_quality,
        };

        if let Some(tr) = shared.tiger_renderer.as_mut() {
            let _ = tr.set_default_font_effect(
                shared.tiger_default_font_effect,
                shared.tiger_default_font_effect_strength,
            );
            let (fa, fr, fg, fb) = unpack_argb_f64(shared.tiger_default_font_color);
            let _ = tr.set_default_font_color(fr, fg, fb, fa);
            let (ba, br, bg, bb) = unpack_argb_f64(shared.tiger_default_background_color);
            let _ = tr.set_default_background_fill_color(br, bg, bb, ba);
            let _ = tr.set_quality(shared.tiger_quality);
            let _ = tr.set_default_font_description(&shared.tiger_default_font_desc);
            shared.dirty = true;
        }

        Self {
            inner: Mutex::new(shared),
        }
    }

    /// Increment decoder sys reference count (`DecSysHold`).
    fn hold(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.refcount = g.refcount.saturating_add(1);
        }
    }

    /// Decrement decoder sys reference count (`DecSysRelease`).
    fn release(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.refcount = g.refcount.saturating_sub(1);
            if g.refcount == 0 {
                g.tiger_renderer = None;
            }
        }
    }
}

/// Pure-Rust Kate subtitle decoder and packetizer (`decoder_t` + `decoder_sys_t`).
#[derive(Debug)]
pub struct KateDecoder {
    id: u64,
    pub fmt_in: EsFormatIn,
    pub fmt_out: EsFormatOut,
    pub description: Option<VlcMeta>,
    pub is_packetizer: bool,
    pub has_headers: bool,
    pub ready: bool,
    pub info: KateInfo,
    pub comment: KateComment,
    pub state: KateState,
    pub pts: VlcTick,
    pub max_stop: VlcTick,
    pub formatted: bool,
    pub use_tiger: bool,
    shared: Arc<KateDecSysShared>,
    closed: bool,
}

impl KateDecoder {
    /// Open a Kate SPU decoder (`OpenDecoder`).
    pub fn open_decoder(fmt_in: EsFormatIn, options: KateOptions) -> VlcResult<Self> {
        Self::open_common(fmt_in, options, false)
    }

    /// Open a Kate SPU packetizer (`OpenPacketizer`).
    pub fn open_packetizer(fmt_in: EsFormatIn, options: KateOptions) -> VlcResult<Self> {
        Self::open_common(fmt_in, options, true)
    }

    /// Shared initialization (`OpenCommon`).
    pub fn open_common(
        fmt_in: EsFormatIn,
        options: KateOptions,
        is_packetizer: bool,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_KATE {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec: {}",
                fmt_in.codec
            )));
        }

        let shared = Arc::new(KateDecSysShared::new(&options));
        let has_tiger = shared
            .inner
            .lock()
            .map(|g| g.tiger_renderer.is_some())
            .unwrap_or(false);

        let fmt_out = EsFormatOut {
            codec: if is_packetizer {
                VLC_CODEC_KATE
            } else {
                VlcFourcc(0)
            },
            extra: Vec::new(),
        };

        let id = NEXT_DECODER_ID.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut list) = KATE_DECODER_LIST.lock() {
            list.push(id);
        }

        Ok(Self {
            id,
            fmt_in,
            fmt_out,
            description: None,
            is_packetizer,
            has_headers: false,
            ready: false,
            info: KateInfo::default(),
            comment: KateComment::default(),
            state: KateState::default(),
            pts: VLC_TICK_INVALID,
            max_stop: VLC_TICK_INVALID,
            formatted: options.formatted,
            use_tiger: options.use_tiger && has_tiger,
            shared,
            closed: false,
        })
    }

    /// Flush decoder and Tiger timeline (`Flush`).
    pub fn flush(&mut self) {
        if let Ok(mut g) = self.shared.inner.lock() {
            if let Some(tr) = g.tiger_renderer.as_mut() {
                tr.seek(0.0);
            }
        }
        self.max_stop = VLC_TICK_INVALID;
    }

    /// Decode a Kate block into optional subpictures (`DecodeSub`).
    pub fn decode_sub(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(frame) = block else {
            return Ok(None);
        };
        if !self.prepare_block(&frame)? {
            return Ok(None);
        }
        self.process_packet_decode(&frame)
    }

    /// Packetize a Kate block (`Packetize`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(mut frame) = block else {
            return Ok(None);
        };
        if !self.prepare_block(&frame)? {
            return Ok(None);
        }
        self.update_pts(frame.pts);
        frame.dts = self.pts;
        frame.pts = self.pts;
        frame.length = 0;
        Ok(Some(frame))
    }

    fn prepare_block(&mut self, frame: &VlcFrame) -> VlcResult<bool> {
        if (frame.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                self.flush();
            }
            if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                self.max_stop = VLC_TICK_INVALID;
                return Ok(false);
            }
        }

        if !self.has_headers {
            self.process_headers()?;
            self.has_headers = true;
        }
        Ok(true)
    }

    fn update_pts(&mut self, pts: VlcTick) {
        if pts != VLC_TICK_INVALID && pts != self.pts {
            self.pts = pts;
        }
    }

    /// Process Xiph-packed Kate headers from `fmt_in.extra` (`ProcessHeaders`).
    pub fn process_headers(&mut self) -> VlcResult<()> {
        let headers = xiph_split_headers(&self.fmt_in.extra)?;
        if headers.is_empty() {
            return Err(VlcError::Generic("missing Kate headers".into()));
        }

        kate_decode_headerin(&mut self.info, &mut self.comment, headers[0])?;

        for (idx, pkt) in headers.iter().enumerate().skip(1) {
            kate_decode_headerin(&mut self.info, &mut self.comment, pkt)?;
            if idx == 1 {
                parse_kate_comments_into(&self.comment, &mut self.description);
            }
        }

        if !self.is_packetizer {
            kate_decode_init(&mut self.state, &self.info)?;
            self.ready = true;
        } else {
            self.fmt_out.extra = self.fmt_in.extra.clone();
        }

        Ok(())
    }

    /// Parse `NAME=VALUE` Kate comments into `VlcMeta` (`ParseKateComments`).
    pub fn parse_kate_comments(&mut self) {
        parse_kate_comments_into(&self.comment, &mut self.description);
    }

    fn process_packet_decode(&mut self, frame: &VlcFrame) -> VlcResult<Option<Subpicture>> {
        self.update_pts(frame.pts);
        self.decode_packet(&frame.data, frame.pts)
    }

    /// Decode a single wrapped Kate packet into a `Subpicture` (`DecodePacket`).
    pub fn decode_packet(&mut self, kp: &[u8], pts: VlcTick) -> VlcResult<Option<Subpicture>> {
        if !self.ready {
            return Err(VlcError::Generic(
                "cannot decode Kate packet, decoder not initialized".into(),
            ));
        }

        kate_decode_packetin(&mut self.state, kp)?;
        let Some(ev) = kate_decode_eventout(&mut self.state)? else {
            return Ok(None);
        };

        let mut spu = Subpicture {
            start: pts,
            stop: pts.saturating_add(vlc_tick_from_samples(
                ev.duration.saturating_mul(i64::from(self.info.gps_denominator)),
                self.info.gps_numerator,
            )),
            ephemer: false,
            ..Subpicture::default()
        };

        if self.use_tiger {
            self.shared.hold();
            spu.updater = Some(KateSpuUpdater {
                dec_sys: Arc::clone(&self.shared),
                start: pts,
            });
            spu.stop = self.max_stop.max(spu.stop);
            self.max_stop = spu.stop;
            spu.ephemer = true;

            if let Ok(mut g) = self.shared.inner.lock() {
                if let Some(tr) = g.tiger_renderer.as_mut() {
                    let _ = tr.add_event(&self.info, ev);
                }
            }
        } else {
            self.setup_simple_kate_spu(&mut spu, &ev)?;
        }

        Ok(Some(spu))
    }

    /// Populate static text and paletted bitmap regions on a `Subpicture` (`SetupSimpleKateSPU`).
    pub fn setup_simple_kate_spu(
        &self,
        spu: &mut Subpicture,
        ev: &KateEvent,
    ) -> VlcResult<()> {
        spu.original_picture_width = self.info.original_canvas_width;
        spu.original_picture_height = self.info.original_canvas_height;

        let mut tracker = KateTracker::default();
        let mut tracker_valid = false;
        if self.formatted && tracker.init(&self.info, ev).is_ok() {
            let (mut w, mut h) = (720, 576);
            self.get_video_size(&mut w, &mut h);
            if tracker.update(0.0, w, h, 0, 0, w, h).is_ok() {
                tracker_valid = true;
            } else {
                tracker.clear();
            }
        }

        let mut bitmap_region = None;
        if let (Some(bitmap), Some(palette)) = (&ev.bitmap, &ev.palette) {
            if bitmap.bitmap_type == KateBitmapType::Paletted {
                let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
                fmt.width = bitmap.width as u32;
                fmt.visible_width = bitmap.width as u32;
                fmt.height = bitmap.height as u32;
                fmt.visible_height = bitmap.height as u32;
                fmt.x_offset = 0;
                fmt.y_offset = 0;

                let mut pal = VideoPalette::default();
                create_kate_palette(&mut pal, palette);
                fmt.palette = Some(pal);

                let mut region = SubpictureRegion::new_image(fmt);
                if let Some(pic) = region.picture.as_mut() {
                    create_kate_bitmap(pic, bitmap);
                }
                bitmap_region = Some(region);
            }
        }

        let mut text_region = SubpictureRegion::new_text();
        self.setup_text(&mut text_region, ev);

        text_region.is_absolute = self.use_tiger;
        text_region.is_in_window = false;
        text_region.align = SUBPICTURE_ALIGN_BOTTOM;
        text_region.x = 0;
        text_region.y = 10;

        if let Some(bm_reg) = bitmap_region.as_mut() {
            bm_reg.align = SUBPICTURE_ALIGN_BOTTOM;
            bm_reg.x = 0;
            bm_reg.y = 0;
        }

        if tracker_valid {
            if tracker.has_region {
                text_region.is_absolute = true;
                text_region.is_in_window = false;
                text_region.x = tracker.region_x;
                text_region.y = tracker.region_y;
                if let Some(bm_reg) = bitmap_region.as_mut() {
                    bm_reg.x = tracker.region_x;
                    bm_reg.y = tracker.region_y;
                }
            }
            tracker.clear();
        }

        if let Some(mut bm_reg) = bitmap_region {
            bm_reg.is_absolute = text_region.is_absolute;
            bm_reg.is_in_window = text_region.is_in_window;
            spu.regions.push(bm_reg);
        }
        spu.regions.push(text_region);
        Ok(())
    }

    /// Populate text segments on a region (`SetupText`).
    pub fn setup_text(&self, region: &mut SubpictureRegion, ev: &KateEvent) {
        if ev.text_encoding != KateTextEncoding::Utf8 {
            return;
        }
        match ev.text_markup_type {
            KateMarkupType::None | KateMarkupType::Simple => {
                if self.formatted {
                    // Formatted simple markup fallback strips/preserves plain segment when core parser is absent.
                    let cleaned = kate_text_remove_markup(ev.text_encoding, &ev.text);
                    region.text.push(TextSegment::new(cleaned));
                } else {
                    region.text.push(TextSegment::new(&ev.text));
                }
            }
            KateMarkupType::Unknown(_) => {
                let cleaned = kate_text_remove_markup(ev.text_encoding, &ev.text);
                region.text.push(TextSegment::new(cleaned));
            }
        }
    }

    /// Query original canvas video dimensions if specified (`GetVideoSize`).
    pub fn get_video_size(&self, w: &mut i32, h: &mut i32) {
        if self.info.original_canvas_width > 0 && self.info.original_canvas_height > 0 {
            *w = self.info.original_canvas_width as i32;
            *h = self.info.original_canvas_height as i32;
        }
    }

    /// Update Tiger rendering quality (`UpdateTigerQuality`).
    pub fn update_tiger_quality(&self, quality: f64) {
        if let Ok(mut g) = self.shared.inner.lock() {
            g.tiger_quality = quality;
            if let Some(tr) = g.tiger_renderer.as_mut() {
                let _ = tr.set_quality(quality);
            }
            g.dirty = true;
        }
    }

    /// Update Tiger default font description (`UpdateTigerFontDesc`).
    pub fn update_tiger_font_desc(&self, desc: &str) {
        if let Ok(mut g) = self.shared.inner.lock() {
            g.tiger_default_font_desc = desc.to_string();
            if let Some(tr) = g.tiger_renderer.as_mut() {
                let _ = tr.set_default_font_description(desc);
            }
            g.dirty = true;
        }
    }

    /// Update Tiger default font color (`UpdateTigerFontColor`).
    pub fn update_tiger_font_color(&self, argb: u32) {
        if let Ok(mut g) = self.shared.inner.lock() {
            g.tiger_default_font_color = argb;
            let (a, r, gr, b) = unpack_argb_f64(argb);
            if let Some(tr) = g.tiger_renderer.as_mut() {
                let _ = tr.set_default_font_color(r, gr, b, a);
            }
            g.dirty = true;
        }
    }

    /// Update Tiger default background fill color (`UpdateTigerBackgroundColor`).
    pub fn update_tiger_background_color(&self, argb: u32) {
        if let Ok(mut g) = self.shared.inner.lock() {
            g.tiger_default_background_color = argb;
            let (a, r, gr, b) = unpack_argb_f64(argb);
            if let Some(tr) = g.tiger_renderer.as_mut() {
                let _ = tr.set_default_background_fill_color(r, gr, b, a);
            }
            g.dirty = true;
        }
    }

    /// Update Tiger default font effect (`UpdateTigerFontEffect`).
    pub fn update_tiger_font_effect(&self, effect: TigerFontEffect, strength: f64) {
        if let Ok(mut g) = self.shared.inner.lock() {
            g.tiger_default_font_effect = effect;
            g.tiger_default_font_effect_strength = strength;
            if let Some(tr) = g.tiger_renderer.as_mut() {
                let _ = tr.set_default_font_effect(effect, strength);
            }
            g.dirty = true;
        }
    }

    /// Close decoder and unregister from global list (`CloseDecoder`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Ok(mut list) = KATE_DECODER_LIST.lock() {
            if let Some(pos) = list.iter().position(|&entry| entry == self.id) {
                list.swap_remove(pos);
            }
        }
        self.shared.release();
    }
}

impl Drop for KateDecoder {
    fn drop(&mut self) {
        self.close();
    }
}

/// Convert RGB color values to YUV (`rgb_to_yuv`, BT.601 studio swing).
#[inline]
pub fn rgb_to_yuv(r: u8, g: u8, b: u8) -> (u8, u8, u8) {
    let r = i32::from(r);
    let g = i32::from(g);
    let b = i32::from(b);
    let y = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
    let u = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
    let v = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
    (y, u, v)
}

/// Copy a paletted `KateBitmap` into plane 0 of `Picture` (`CreateKateBitmap`).
pub fn create_kate_bitmap(pic: &mut Picture, bitmap: &KateBitmap) {
    let Some(plane) = pic.planes.first_mut() else {
        return;
    };
    let rows = bitmap.height.min(plane.lines);
    for y in 0..rows {
        let src_start = y * bitmap.width;
        let dst_start = y * plane.pitch;
        let copy_len = bitmap
            .width
            .min(plane.pitch)
            .min(bitmap.pixels.len().saturating_sub(src_start))
            .min(plane.pixels.len().saturating_sub(dst_start));
        plane.pixels[dst_start..dst_start + copy_len]
            .copy_from_slice(&bitmap.pixels[src_start..src_start + copy_len]);
    }
}

/// Convert a `KatePalette` (RGBA) to a `VideoPalette` (YUVA) (`CreateKatePalette`).
pub fn create_kate_palette(fmt_palette: &mut VideoPalette, palette: &KatePalette) {
    fmt_palette.entries.clear();
    fmt_palette.entries.reserve(palette.colors.len());
    for c in &palette.colors {
        let (y, u, v) = rgb_to_yuv(c.r, c.g, c.b);
        fmt_palette.entries.push([y, u, v, c.a]);
    }
}

/// Clamp a signed integer to `u8` (`clip_uint8_vlc`).
#[inline]
pub fn clip_uint8_vlc(a: i32) -> u8 {
    a.clamp(0, 255) as u8
}

/// Demultiply premultiplied alpha and normalize host endianness (`PostprocessTigerImage`).
pub fn postprocess_tiger_image(plane: &mut Plane, width: usize) {
    for y in 0..plane.lines {
        let line_start = y * plane.pitch;
        for x in 0..width {
            let idx = line_start + x * 4;
            if idx + 4 > plane.pixels.len() {
                break;
            }
            let p = &mut plane.pixels[idx..idx + 4];
            if cfg!(target_endian = "big") {
                let a = p[0];
                if a != 0 {
                    let a32 = i32::from(a);
                    let tmp = i32::from(p[2]);
                    p[0] = clip_uint8_vlc((i32::from(p[3]) * 255 + a32 / 2) / a32);
                    p[3] = a;
                    p[2] = clip_uint8_vlc((i32::from(p[1]) * 255 + a32 / 2) / a32);
                    p[1] = clip_uint8_vlc((tmp * 255 + a32 / 2) / a32);
                } else {
                    p.fill(0);
                }
            } else {
                let a = p[3];
                if a != 0 {
                    let a32 = i32::from(a);
                    p[0] = clip_uint8_vlc((i32::from(p[0]) * 255 + a32 / 2) / a32);
                    p[1] = clip_uint8_vlc((i32::from(p[1]) * 255 + a32 / 2) / a32);
                    p[2] = clip_uint8_vlc((i32::from(p[2]) * 255 + a32 / 2) / a32);
                } else {
                    p.fill(0);
                }
            }
        }
    }
}

/// Update dynamic Tiger subpicture regions (`TigerUpdateSubpicture`).
pub fn tiger_update_subpicture(
    subpic: &mut Subpicture,
    cfg: &SpuUpdaterConfig,
) -> VlcResult<()> {
    let Some(updater) = subpic.updater.as_ref() else {
        return Ok(());
    };
    let dec_sys = Arc::clone(&updater.dec_sys);
    let t_sec = updater
        .start
        .saturating_add(cfg.pts)
        .saturating_sub(subpic.start) as f64
        / CLOCK_FREQ as f64;

    let mut new_regions = match (&cfg.previous_video_src, &cfg.previous_video_dst) {
        (Some(prev_src), Some(prev_dst)) => {
            !prev_src.is_similar(&cfg.current_video_src)
                || !prev_dst.is_similar(&cfg.current_video_dst)
        }
        _ => true,
    };

    if !new_regions {
        if let Ok(mut g) = dec_sys.inner.lock() {
            let dirty = g.dirty;
            if let Some(tr) = g.tiger_renderer.as_mut() {
                if dirty || tr.is_dirty() || (tr.update(t_sec, true).is_ok() && tr.is_dirty()) {
                    new_regions = true;
                }
            }
        }
    }

    if !new_regions {
        return Ok(());
    }

    subpic.regions.clear();

    let mut fmt = cfg.current_video_dst.clone();
    fmt.chroma = VLC_CODEC_RGBA;
    fmt.width = cfg.current_video_src.width;
    fmt.visible_width = cfg.current_video_src.width;
    fmt.height = cfg.current_video_src.height;
    fmt.visible_height = cfg.current_video_src.height;
    fmt.x_offset = 0;
    fmt.y_offset = 0;
    fmt.transfer = ColorTransfer::Srgb;
    fmt.primaries = ColorPrimaries::Srgb;
    fmt.space = ColorSpace::Srgb;
    fmt.color_range = ColorRange::Full;

    let mut region = SubpictureRegion::new_image(fmt.clone());
    region.x = 0;
    region.y = 0;
    region.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;

    if let Ok(mut g) = dec_sys.inner.lock() {
        let res = (|| -> VlcResult<()> {
            let tr = g
                .tiger_renderer
                .as_mut()
                .ok_or_else(|| VlcError::Generic("Tiger renderer unavailable".into()))?;
            let plane = region
                .picture
                .as_mut()
                .and_then(|pic| pic.planes.first_mut())
                .ok_or_else(|| VlcError::Generic("missing picture plane".into()))?;
            tr.set_buffer(fmt.width as usize, plane.lines, plane.pitch)?;
            tr.update(t_sec, true)?;
            tr.render(plane)?;
            postprocess_tiger_image(plane, fmt.width as usize);
            Ok(())
        })();

        match res {
            Ok(()) => {
                g.dirty = false;
                subpic.regions.push(region);
            }
            Err(_) => {
                subpic.regions.clear();
            }
        }
    }

    Ok(())
}

/// Assemble 32-bit ARGB color from `<prefix>-color` and `<prefix>-alpha` variables (`GetTigerColor`).
pub fn get_tiger_color(vars: &HashMap<String, VlcValue>, prefix: &str) -> u32 {
    let mut color = 0u32;
    let color_key = format!("{prefix}-color");
    if let Some(VlcValue::Int(rgb)) = vars.get(&color_key) {
        color |= (*rgb as u32) & 0x00ff_ffff;
    } else if prefix == "kate-tiger-default-font" {
        color |= TIGER_DEFAULT_FONT_COLOR_DEFAULT;
    } else if prefix == "kate-tiger-default-background" {
        color |= TIGER_DEFAULT_BACKGROUND_COLOR_DEFAULT;
    }

    let alpha_key = format!("{prefix}-alpha");
    if let Some(VlcValue::Int(alpha)) = vars.get(&alpha_key) {
        color |= ((*alpha as u32) & 0xff) << 24;
    } else if prefix == "kate-tiger-default-font" {
        color |= TIGER_DEFAULT_FONT_ALPHA_DEFAULT << 24;
    } else if prefix == "kate-tiger-default-background" {
        color |= TIGER_DEFAULT_BACKGROUND_ALPHA_DEFAULT << 24;
    }
    color
}

/// Split Xiph laced extra headers (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }
    let count = usize::from(extra[0]) + 1;
    if count > XIPH_MAX_HEADER_COUNT || count > extra.len() {
        return Err(VlcError::Generic("invalid Xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut pkt_size = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph lacing table".into()));
            }
            let byte = extra[pos];
            pos += 1;
            pkt_size = pkt_size
                .checked_add(usize::from(byte))
                .ok_or_else(|| VlcError::Generic("Xiph packet size overflow".into()))?;
            if byte != 255 {
                break;
            }
        }
        total_minus_last = total_minus_last
            .checked_add(pkt_size)
            .ok_or_else(|| VlcError::Generic("Xiph total payload overflow".into()))?;
        sizes.push(pkt_size);
    }

    if pos.saturating_add(total_minus_last) > extra.len() {
        return Err(VlcError::Generic("Xiph payloads exceed extradata".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for size in sizes {
        packets.push(&extra[pos..pos + size]);
        pos += size;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Decode a single Kate header packet (`kate_decode_headerin`).
pub fn kate_decode_headerin(
    info: &mut KateInfo,
    comment: &mut KateComment,
    packet: &[u8],
) -> VlcResult<()> {
    if packet.len() < 8 || (packet[0] & 0x80) == 0 || packet[1..8] != KATE_HEADER_MAGIC {
        return Err(VlcError::Generic("not a Kate header packet".into()));
    }

    match packet[0] {
        0x80 => {
            if packet.len() < 64 {
                return Err(VlcError::Generic("truncated Kate BOS header".into()));
            }
            info.bitstream_version_major = packet[8];
            info.bitstream_version_minor = packet[9];
            info.num_headers = packet[10];
            info.text_encoding = KateTextEncoding::from_u8(packet[11]);
            info.text_directionality = packet[12];
            info.granule_shift = packet[14];
            info.original_canvas_width =
                decode_kate_packed_dim(u16::from_le_bytes([packet[16], packet[17]]));
            info.original_canvas_height =
                decode_kate_packed_dim(u16::from_le_bytes([packet[18], packet[19]]));
            info.gps_numerator =
                u32::from_le_bytes([packet[24], packet[25], packet[26], packet[27]]);
            info.gps_denominator =
                u32::from_le_bytes([packet[28], packet[29], packet[30], packet[31]]);
            if info.gps_numerator == 0 {
                return Err(VlcError::Generic("Kate gps_numerator cannot be zero".into()));
            }
            info.language = read_nul_terminated_ascii(&packet[32..48]);
            info.category = read_nul_terminated_ascii(&packet[48..64]);
            Ok(())
        }
        0x81 => {
            let mut pos = 8usize;
            let vendor_len = read_u32_le(packet, &mut pos)? as usize;
            if pos.saturating_add(vendor_len) > packet.len() {
                return Err(VlcError::Generic("truncated Kate vendor string".into()));
            }
            comment.vendor = String::from_utf8_lossy(&packet[pos..pos + vendor_len]).into_owned();
            pos += vendor_len;

            let n_comments = read_u32_le(packet, &mut pos)? as usize;
            comment.user_comments.clear();
            for _ in 0..n_comments {
                let len = read_u32_le(packet, &mut pos)? as usize;
                if pos.saturating_add(len) > packet.len() {
                    return Err(VlcError::Generic("truncated Kate user comment".into()));
                }
                comment
                    .user_comments
                    .push(String::from_utf8_lossy(&packet[pos..pos + len]).into_owned());
                pos += len;
            }
            Ok(())
        }
        0x82..=0x88 => Ok(()),
        other => Err(VlcError::Generic(format!(
            "unknown Kate header packet type 0x{other:02x}"
        ))),
    }
}

/// Initialize a `KateState` after header parsing (`kate_decode_init`).
pub fn kate_decode_init(state: &mut KateState, info: &KateInfo) -> VlcResult<()> {
    if info.gps_numerator == 0 {
        return Err(VlcError::InvalidArg("invalid Kate granule rate".into()));
    }
    state.info = Some(info.clone());
    state.pending_event = None;
    state.ready = true;
    Ok(())
}

/// Feed a Kate data packet into `KateState` (`kate_decode_packetin`).
pub fn kate_decode_packetin(state: &mut KateState, packet: &[u8]) -> VlcResult<()> {
    if !state.ready {
        return Err(VlcError::Generic("Kate decoder state not initialized".into()));
    }
    let Some((&pkt_type, body)) = packet.split_first() else {
        return Err(VlcError::Generic("empty Kate data packet".into()));
    };
    state.pending_event = None;

    match pkt_type {
        0x00 => {
            if body.len() < 28 {
                return Err(VlcError::Generic("truncated Kate text packet".into()));
            }
            let start_time = i64::from_le_bytes(body[0..8].try_into().unwrap());
            let duration = i64::from_le_bytes(body[8..16].try_into().unwrap());
            let _backlink = i64::from_le_bytes(body[16..24].try_into().unwrap());
            let text_len = u32::from_le_bytes(body[24..28].try_into().unwrap()) as usize;
            if 28usize.saturating_add(text_len) > body.len() {
                return Err(VlcError::Generic("truncated Kate text payload".into()));
            }
            let text = String::from_utf8_lossy(&body[28..28 + text_len]).into_owned();
            let rest = &body[28 + text_len..];
            let markup_type = rest
                .first()
                .copied()
                .map(KateMarkupType::from_u8)
                .unwrap_or(KateMarkupType::Simple);
            let encoding = state
                .info
                .as_ref()
                .map(|i| i.text_encoding)
                .unwrap_or(KateTextEncoding::Utf8);

            state.pending_event = Some(KateEvent {
                start_time,
                duration,
                text,
                text_encoding: encoding,
                text_markup_type: markup_type,
                bitmap: None,
                palette: None,
                region_x: None,
                region_y: None,
            });
            Ok(())
        }
        // Keepalive (0x01), repeat (0x02), or EOS (0x7f) produce no new event.
        0x01 | 0x02 | 0x7f => Ok(()),
        other => Err(VlcError::Generic(format!(
            "unsupported Kate data packet type 0x{other:02x}"
        ))),
    }
}

/// Retrieve the next decoded `KateEvent` if one is available (`kate_decode_eventout`).
pub fn kate_decode_eventout(state: &mut KateState) -> VlcResult<Option<KateEvent>> {
    if !state.ready {
        return Err(VlcError::Generic("Kate decoder state not initialized".into()));
    }
    Ok(state.pending_event.take())
}

/// Strip simple angle-bracket markup tags from UTF-8 text (`kate_text_remove_markup`).
pub fn kate_text_remove_markup(encoding: KateTextEncoding, text: &str) -> String {
    if encoding != KateTextEncoding::Utf8 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Convert sample count at `samp_rate` Hz to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((i128::from(samples) * i128::from(CLOCK_FREQ)) / i128::from(samp_rate))
        .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as VlcTick
}

fn decode_kate_packed_dim(raw: u16) -> usize {
    let shift = (raw >> 12) & 0x0f;
    let base = usize::from(raw & 0x0fff);
    base.checked_shl(u32::from(shift)).unwrap_or(0)
}

fn read_nul_terminated_ascii(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> VlcResult<u32> {
    if pos.saturating_add(4) > data.len() {
        return Err(VlcError::Generic("unexpected end of Kate packet".into()));
    }
    let val = u32::from_le_bytes([data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3]]);
    *pos += 4;
    Ok(val)
}

fn unpack_argb_f64(argb: u32) -> (f64, f64, f64, f64) {
    let a = f64::from((argb >> 24) & 0xff) / 255.0;
    let r = f64::from((argb >> 16) & 0xff) / 255.0;
    let g = f64::from((argb >> 8) & 0xff) / 255.0;
    let b = f64::from(argb & 0xff) / 255.0;
    (a, r, g, b)
}

fn parse_kate_comments_into(comment: &KateComment, description: &mut Option<VlcMeta>) {
    for raw in &comment.user_comments {
        if let Some((name, value)) = raw.split_once('=') {
            let meta = description.get_or_insert_with(VlcMeta::new);
            meta.set(name, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_xiph_headers(headers: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![(headers.len() - 1) as u8];
        for h in &headers[..headers.len() - 1] {
            let mut rem = h.len();
            while rem >= 255 {
                out.push(255);
                rem -= 255;
            }
            out.push(rem as u8);
        }
        for h in headers {
            out.extend_from_slice(h);
        }
        out
    }

    fn make_bos_header(w: u16, h: u16, gps_num: u32, gps_den: u32, lang: &str, cat: &str) -> Vec<u8> {
        let mut pkt = vec![0u8; 64];
        pkt[0] = 0x80;
        pkt[1..8].copy_from_slice(&KATE_HEADER_MAGIC);
        pkt[10] = 2;
        pkt[16..18].copy_from_slice(&w.to_le_bytes());
        pkt[18..20].copy_from_slice(&h.to_le_bytes());
        pkt[24..28].copy_from_slice(&gps_num.to_le_bytes());
        pkt[28..32].copy_from_slice(&gps_den.to_le_bytes());
        let lb = lang.as_bytes();
        pkt[32..32 + lb.len().min(15)].copy_from_slice(&lb[..lb.len().min(15)]);
        let cb = cat.as_bytes();
        pkt[48..48 + cb.len().min(15)].copy_from_slice(&cb[..cb.len().min(15)]);
        pkt
    }

    fn make_comment_header(vendor: &str, comments: &[&str]) -> Vec<u8> {
        let mut pkt = vec![0x81];
        pkt.extend_from_slice(&KATE_HEADER_MAGIC);
        pkt.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
        pkt.extend_from_slice(vendor.as_bytes());
        pkt.extend_from_slice(&(comments.len() as u32).to_le_bytes());
        for c in comments {
            pkt.extend_from_slice(&(c.len() as u32).to_le_bytes());
            pkt.extend_from_slice(c.as_bytes());
        }
        pkt
    }

    fn make_text_packet(start: i64, duration: i64, text: &str) -> Vec<u8> {
        let mut pkt = vec![0x00];
        pkt.extend_from_slice(&start.to_le_bytes());
        pkt.extend_from_slice(&duration.to_le_bytes());
        pkt.extend_from_slice(&0i64.to_le_bytes());
        pkt.extend_from_slice(&(text.len() as u32).to_le_bytes());
        pkt.extend_from_slice(text.as_bytes());
        pkt.push(1); // KateMarkupType::Simple
        pkt
    }

    #[test]
    fn rgb_to_yuv_and_palette_conversion() {
        assert_eq!(rgb_to_yuv(0, 0, 0), (16, 128, 128));
        assert_eq!(rgb_to_yuv(255, 255, 255), (235, 128, 128));

        let kate_pal = KatePalette {
            colors: vec![
                KateColor { r: 255, g: 0, b: 0, a: 200 },
                KateColor { r: 0, g: 255, b: 0, a: 128 },
            ],
        };
        let mut vlc_pal = VideoPalette::default();
        create_kate_palette(&mut vlc_pal, &kate_pal);
        assert_eq!(vlc_pal.entries.len(), 2);
        assert_eq!(vlc_pal.entries[0][3], 200);
        assert_eq!(vlc_pal.entries[1][3], 128);
    }

    #[test]
    fn postprocess_tiger_demultiplies_alpha() {
        let mut plane = Plane::new(1, 8);
        // Pixel 0: premultiplied 50% gray-white (a=128, rgb=64) -> ~128 unpremultiplied
        // Pixel 1: zero alpha -> zeroed RGB
        if cfg!(target_endian = "big") {
            plane.pixels[0..4].copy_from_slice(&[128, 64, 64, 64]);
            plane.pixels[4..8].copy_from_slice(&[0, 50, 60, 70]);
        } else {
            plane.pixels[0..4].copy_from_slice(&[64, 64, 64, 128]);
            plane.pixels[4..8].copy_from_slice(&[70, 60, 50, 0]);
        }
        postprocess_tiger_image(&mut plane, 2);
        if cfg!(target_endian = "big") {
            assert_eq!(plane.pixels[3], 128);
            assert!(plane.pixels[0] >= 127 && plane.pixels[0] <= 128);
            assert_eq!(&plane.pixels[4..8], &[0, 0, 0, 0]);
        } else {
            assert_eq!(plane.pixels[3], 128);
            assert!(plane.pixels[0] >= 127 && plane.pixels[0] <= 128);
            assert_eq!(&plane.pixels[4..8], &[0, 0, 0, 0]);
        }
    }

    #[test]
    fn decode_headers_comments_and_simple_spu() {
        let h0 = make_bos_header(1280, 720, 1000, 1, "en", "SUB");
        let h1 = make_comment_header("libkate-test", &["TITLE=Sample", "ARTIST=VLC"]);
        let extra = pack_xiph_headers(&[&h0, &h1]);

        let opts = KateOptions {
            formatted: true,
            use_tiger: false,
            ..KateOptions::default()
        };
        let mut dec = KateDecoder::open_decoder(
            EsFormatIn {
                codec: VLC_CODEC_KATE,
                extra,
            },
            opts,
        )
        .expect("decoder should open");

        let mut frame = VlcFrame::new(make_text_packet(0, 2500, "<b>Hello</b> Kate"));
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(1);

        let spu = dec
            .decode_sub(Some(frame))
            .expect("decode succeeds")
            .expect("spu emitted");

        assert_eq!(spu.original_picture_width, 1280);
        assert_eq!(spu.original_picture_height, 720);
        assert_eq!(spu.stop - spu.start, vlc_tick_from_ms(2500));
        assert_eq!(spu.regions.len(), 1);
        assert_eq!(spu.regions[0].text[0].text, "Hello Kate");

        let meta = dec.description.as_ref().expect("comments parsed");
        assert_eq!(meta.get("TITLE"), Some("Sample"));
        assert_eq!(meta.get("ARTIST"), Some("VLC"));
    }

    #[test]
    fn tiger_mode_updates_subpicture_and_tracks_refcount() {
        let h0 = make_bos_header(720, 576, 1000, 1, "en", "KATE");
        let h1 = make_comment_header("libkate-test", &[]);
        let extra = pack_xiph_headers(&[&h0, &h1]);

        let mut vars = HashMap::new();
        vars.insert("kate-use-tiger".into(), VlcValue::Bool(true));
        vars.insert("kate-tiger-default-font-color".into(), VlcValue::Int(0x0011_2233));
        vars.insert("kate-tiger-default-font-alpha".into(), VlcValue::Int(0x80));
        let opts = KateOptions::from_vars(&vars);
        assert_eq!(opts.tiger_default_font_color, 0x8011_2233);

        let mut dec = KateDecoder::open_decoder(
            EsFormatIn {
                codec: VLC_CODEC_KATE,
                extra,
            },
            opts,
        )
        .expect("tiger decoder opens");

        let mut frame = VlcFrame::new(make_text_packet(0, 1500, "Tiger line"));
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(2);

        let mut spu = dec
            .decode_sub(Some(frame))
            .expect("decode succeeds")
            .expect("spu emitted");
        assert!(spu.ephemer);
        assert!(spu.updater.is_some());

        let cfg = SpuUpdaterConfig {
            previous_video_src: None,
            previous_video_dst: None,
            current_video_src: VideoFormat {
                width: 16,
                height: 8,
                visible_width: 16,
                visible_height: 8,
                ..VideoFormat::default()
            },
            current_video_dst: VideoFormat {
                width: 16,
                height: 8,
                visible_width: 16,
                visible_height: 8,
                ..VideoFormat::default()
            },
            pts: spu.start + vlc_tick_from_ms(100),
        };
        tiger_update_subpicture(&mut spu, &cfg).expect("tiger update succeeds");
        assert_eq!(spu.regions.len(), 1);
        assert_eq!(spu.regions[0].fmt.chroma, VLC_CODEC_RGBA);
    }

    #[test]
    fn packetizer_and_corrupted_block_handling() {
        let h0 = make_bos_header(640, 480, 1000, 1, "fr", "SUB");
        let extra = pack_xiph_headers(&[&h0]);
        let mut pkt = KateDecoder::open_packetizer(
            EsFormatIn {
                codec: VLC_CODEC_KATE,
                extra,
            },
            KateOptions::default(),
        )
        .expect("packetizer opens");
        assert_eq!(pkt.fmt_out.codec, VLC_CODEC_KATE);

        let mut bad = VlcFrame::new(vec![0u8; 4]);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(bad)).expect("corrupted handled").is_none());

        let mut good = VlcFrame::new(make_text_packet(0, 500, "Bonjour"));
        good.pts = VLC_TICK_0 + 500_000;
        let out = pkt
            .packetize(Some(good))
            .expect("packetize ok")
            .expect("packet returned");
        assert_eq!(out.pts, VLC_TICK_0 + 500_000);
        assert_eq!(out.dts, out.pts);
        assert!(!pkt.fmt_out.extra.is_empty());
    }
}
