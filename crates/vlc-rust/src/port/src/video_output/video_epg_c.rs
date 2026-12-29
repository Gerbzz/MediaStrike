//! Pure-Rust port of `videolan/vlc` `src/video_output/video_epg.c`.
//!
//! Original C file: `src/video_output/video_epg.c`
//! Copyright (C) 2010 Adrien Maglo
//!               2017 VLC authors, VideoLAN and VideoLabs
//! Author: Adrien Maglo <magsoft@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching the upstream VLC license provenance.

use crate::prelude::*;

/// Outer layout margin as a fraction of the visible video dimensions.
pub const OSDEPG_MARGIN: f64 = 0.025;
/// Combined horizontal/vertical margin fraction (`2 * OSDEPG_MARGIN`).
pub const OSDEPG_MARGINS: f64 = OSDEPG_MARGIN * 2.0;
/// Inner panel padding fraction relative to panel/logo height.
pub const OSDEPG_PADDING: f64 = 0.05;
/// EPG OSD panel width fraction.
pub const OSDEPG_WIDTH: f64 = 1.0 - OSDEPG_MARGINS;
/// EPG OSD panel height fraction.
pub const OSDEPG_HEIGHT: f64 = 0.25;
/// EPG OSD panel left offset fraction.
pub const OSDEPG_LEFT: f64 = OSDEPG_MARGIN;
/// EPG OSD panel top offset fraction.
pub const OSDEPG_TOP: f64 = 1.0 - OSDEPG_MARGINS - OSDEPG_HEIGHT + OSDEPG_MARGIN;

/// Number of vertical layout rows inside the EPG OSD panel.
pub const OSDEPG_ROWS_COUNT: usize = 10;
/// Fractional height of a single layout row.
pub const OSDEPG_ROW_HEIGHT: f64 = 1.0 / (OSDEPG_ROWS_COUNT as f64);
/// Logo box fractional size relative to visible video height.
pub const OSDEPG_LOGO_SIZE: f64 = OSDEPG_HEIGHT;
/// Right edge fraction.
pub const OSDEPG_RIGHT: f64 = 1.0 - OSDEPG_MARGIN;

/// Relative text height for channel name.
pub const EPGOSD_TEXTSIZE_NAME: f64 = OSDEPG_ROW_HEIGHT * 2.0;
/// Relative text height for current/next program titles.
pub const EPGOSD_TEXTSIZE_PROG: f64 = OSDEPG_ROW_HEIGHT * 2.0;
/// Relative text height for network clock display.
pub const EPGOSD_TEXTSIZE_NTWK: f64 = OSDEPG_ROW_HEIGHT * 2.0;

/// Primary accent RGB color (`RGB_COLOR1`).
pub const RGB_COLOR1: u32 = 0x00f4_8b00;
/// Background ARGB color (`ARGB_BGCOLOR`).
pub const ARGB_BGCOLOR: u32 = 0xC033_3333;

/// Number of palette entries used for the vertical background gradient.
pub const GRADIENT_COLORS: u8 = 40;

/// Subpicture alignment flags matching `vlc_subpicture.h`.
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;

/// Text flag disabling line-width balancing (`VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED`).
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: u32 = 1 << 6;

/// Default OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD`).
pub const VOUT_SPU_CHANNEL_OSD: isize = 0;

/// Default EPG OSD display duration in seconds.
pub const EPG_OSD_DURATION_SEC: i64 = 3;

/// Text style alpha and feature constants matching `vlc_text_style.h`.
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_WRAP_INFO: u16 = 1 << 9;

/// Palettized YUV chroma (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
/// Planar YUVA chroma (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Computes the fractional height of `rows` layout rows (`OSDEPG_ROWS(x)`).
#[inline]
pub fn osdepg_rows(rows: f64) -> f64 {
    OSDEPG_ROW_HEIGHT * rows
}

/// Computes the fractional vertical position of row index `row` (`OSDEPG_ROW(x)`).
#[inline]
pub fn osdepg_row(row: f64) -> f64 {
    osdepg_rows(row)
}

/// Converts an 8-bit RGB triplet to BT.601 studio-swing YUV bytes (`RGB2YUV`).
#[inline]
pub fn rgb_to_yuv(r: u8, g: u8, b: u8) -> [u8; 3] {
    let rf = r as f64;
    let gf = g as f64;
    let bf = b as f64;
    let y = (0.257 * rf + 0.504 * gf + 0.098 * bf + 16.0).clamp(0.0, 255.0) as u8;
    let u = (-0.148 * rf - 0.291 * gf + 0.439 * bf + 128.0).clamp(0.0, 255.0) as u8;
    let v = (0.439 * rf - 0.368 * gf - 0.071 * bf + 128.0).clamp(0.0, 255.0) as u8;
    [y, u, v]
}

/// Converts a packed `0x00RRGGBB` value to YUV bytes (`HEX2YUV`).
#[inline]
pub fn hex_to_yuv(rgb: u32) -> [u8; 3] {
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    rgb_to_yuv(r, g, b)
}

/// Line wrapping mode for text segments (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Text style attributes (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub features: u16,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub outline_alpha: u8,
    pub shadow_alpha: u8,
    pub wrap_info: WrapInfo,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            features: STYLE_NO_DEFAULTS,
            font_size: 0,
            font_color: 0,
            font_alpha: STYLE_ALPHA_TRANSPARENT,
            outline_alpha: STYLE_ALPHA_TRANSPARENT,
            shadow_alpha: STYLE_ALPHA_TRANSPARENT,
            wrap_info: WrapInfo::Default,
        }
    }
}

impl TextStyle {
    /// Mirrors `text_style_Create(STYLE_NO_DEFAULTS)` / `text_style_Create(...)`.
    pub fn create(features: u16) -> Self {
        let mut style = Self::default();
        style.features = features;
        style
    }
}

/// Linked text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
    pub next: Option<Box<TextSegment>>,
}

impl TextSegment {
    /// Creates a new segment (`text_segment_New`).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
            next: None,
        }
    }
}

/// Palettized YUVA entries (`video_palette_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoPalette {
    pub entries: Vec<[u8; 4]>,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub palette: Option<VideoPalette>,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::new(VlcFourcc::default())
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init`.
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            palette: None,
        }
    }

    /// Mirrors `video_format_IsSimilar` for the fields inspected by `OSDEpgUpdate`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.sar == other.sar
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane of `pitch` bytes per line and `lines` rows.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(lines)],
            pitch,
            lines,
            visible_lines: lines,
        }
    }
}

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub fmt: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a single-plane picture for palettized OSD regions.
    pub fn new_single_plane(fmt: VideoFormat) -> Self {
        let pitch = fmt.width as usize;
        let lines = fmt.height as usize;
        Self {
            fmt,
            planes: vec![Plane::new(pitch, lines)],
        }
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub picture: Option<Picture>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: u32,
    pub text: Option<Box<TextSegment>>,
    pub text_flags: u32,
    pub max_width: i32,
    pub max_height: i32,
}

impl SubpictureRegion {
    /// Mirrors `subpicture_region_New`.
    pub fn new_picture(fmt: VideoFormat) -> Self {
        let picture = Picture::new_single_plane(fmt.clone());
        Self {
            fmt,
            picture: Some(picture),
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
            text: None,
            text_flags: 0,
            max_width: 0,
            max_height: 0,
        }
    }

    /// Mirrors `subpicture_region_NewText`.
    pub fn new_text() -> Self {
        Self {
            fmt: VideoFormat::default(),
            picture: None,
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
            text: None,
            text_flags: 0,
            max_width: 0,
            max_height: 0,
        }
    }

    /// Mirrors `subpicture_region_ForPicture`.
    pub fn for_picture(picture: Picture) -> Self {
        let fmt = picture.fmt.clone();
        Self {
            fmt,
            picture: Some(picture),
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
            text: None,
            text_flags: 0,
            max_width: 0,
            max_height: 0,
        }
    }
}

/// EPG event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgEvent {
    pub id: u16,
    pub start: i64,
    pub duration: u32,
    pub name: String,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub rating: u8,
}

impl VlcEpgEvent {
    /// Mirrors `vlc_epg_event_New` with an explicit event title.
    pub fn new(id: u16, start: i64, duration: u32, name: impl Into<String>) -> Self {
        Self {
            id,
            start,
            duration,
            name: name.into(),
            short_description: None,
            description: None,
            rating: 0,
        }
    }
}

/// EPG table (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpg {
    pub name: Option<String>,
    pub id: u32,
    pub source_id: u16,
    pub events: Vec<VlcEpgEvent>,
    pub present: bool,
    pub current_index: Option<usize>,
}

impl VlcEpg {
    /// Mirrors `vlc_epg_New`.
    pub fn new(id: u32, source_id: u16) -> Self {
        Self {
            name: None,
            id,
            source_id,
            events: Vec::new(),
            present: false,
            current_index: None,
        }
    }

    /// Mirrors `vlc_epg_AddEvent`.
    pub fn add_event(&mut self, event: VlcEpgEvent) -> bool {
        self.events.push(event);
        true
    }

    /// Mirrors `vlc_epg_SetCurrent`.
    pub fn set_current(&mut self, start: i64) {
        self.current_index = self.events.iter().position(|evt| evt.start == start);
    }

    /// Returns the currently selected event, if any.
    pub fn current_event(&self) -> Option<&VlcEpgEvent> {
        self.current_index.and_then(|idx| self.events.get(idx))
    }
}

/// Private state held by the EPG OSD subpicture updater (`epg_spu_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgSpuUpdaterSys {
    pub epg: VlcEpg,
    pub time: i64,
    pub art: Option<String>,
    pub art_picture: Option<Picture>,
}

/// Video format snapshot passed to SPU updaters (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuUpdaterVideoState {
    pub video_dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Subpicture updater configuration (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuUpdaterConfig {
    pub current: SpuUpdaterVideoState,
    pub previous: Option<SpuUpdaterVideoState>,
    pub pts: VlcTick,
}

/// Subpicture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub channel: isize,
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub updater_sys: Option<EpgSpuUpdaterSys>,
}

impl Subpicture {
    /// Mirrors `subpicture_New`.
    pub fn new(updater_sys: Option<EpgSpuUpdaterSys>) -> Self {
        Self {
            channel: VOUT_SPU_CHANNEL_OSD,
            regions: Vec::new(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            original_picture_width: 0,
            original_picture_height: 0,
            updater_sys,
        }
    }
}

/// Input item metadata and EPG state (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub epg_table: Option<VlcEpg>,
    pub epg_time: i64,
    pub meta: VlcMeta,
    pub sys_data_dir: Option<String>,
    pub art_picture: Option<Picture>,
}

/// Video output thread state (`vout_thread_t`) receiving EPG subpictures.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutThread {
    pub now_tick: VlcTick,
    pub subpictures: Vec<Subpicture>,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self {
            now_tick: VLC_TICK_0,
            subpictures: Vec::new(),
        }
    }
}

impl VoutThread {
    /// Mirrors `vout_PutSubpicture`.
    pub fn put_subpicture(&mut self, subpic: Subpicture) {
        self.subpictures.push(subpic);
    }
}

/// Builds the default fallback icon URI (`GetDefaultArtUri`).
pub fn get_default_art_uri(sys_data_dir: Option<&str>) -> Option<String> {
    let base = sys_data_dir?;
    let trimmed = base.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return None;
    }
    let normalized = trimmed.replace('\\', "/");
    let prefix = if normalized.starts_with('/') {
        "file://"
    } else {
        "file:///"
    };
    Some(format!("{prefix}{normalized}/icons/hicolor/128x128/vlc.png"))
}

/// Builds a vertical gradient YUVP palette (`spuregion_CreateVGradientPalette`).
pub fn spuregion_create_vgradient_palette(splits: u8, argb1: u32, argb2: u32) -> VideoPalette {
    let mut entries = Vec::with_capacity(splits as usize);
    if splits == 0 {
        return VideoPalette { entries };
    }

    let s = splits as u32;
    let alpha = (argb1 >> 24) as u8;
    let r1 = (argb1 >> 16) & 0xFF;
    let g1 = (argb1 >> 8) & 0xFF;
    let b1 = argb1 & 0xFF;
    let r2 = (argb2 >> 16) & 0xFF;
    let g2 = (argb2 >> 8) & 0xFF;
    let b2 = argb2 & 0xFF;

    for i in 0..s {
        let r = ((r1 * (s - i)) + (r2 * i)) / s;
        let g = ((g1 * (s - i)) + (g2 * i)) / s;
        let b = ((b1 * (s - i)) + (b2 * i)) / s;
        let yuv = rgb_to_yuv(r as u8, g as u8, b as u8);
        entries.push([yuv[0], yuv[1], yuv[2], alpha]);
    }

    VideoPalette { entries }
}

/// Fills a palettized plane with vertical gradient band indices (`spuregion_CreateVGradientFill`).
pub fn spuregion_create_vgradient_fill(plane: &mut Plane, splits: u8) {
    if splits == 0 || plane.pitch == 0 || plane.lines == 0 {
        return;
    }

    let splits_usize = splits as usize;
    let visible = plane.visible_lines.min(plane.lines);
    let split_lines = visible / splits_usize;
    let remainder = (visible % splits_usize) + plane.lines.saturating_sub(visible);

    for i in 0..splits_usize {
        let start = plane.pitch.saturating_mul(i * split_lines);
        let len = plane.pitch.saturating_mul(split_lines);
        let end = start.saturating_add(len).min(plane.pixels.len());
        if start < end {
            plane.pixels[start..end].fill(i as u8);
        }
    }

    let last_idx = splits_usize - 1;
    let tail_start = plane.pitch.saturating_mul(last_idx * split_lines);
    let tail_len = plane.pitch.saturating_mul(remainder);
    let tail_end = tail_start.saturating_add(tail_len).min(plane.pixels.len());
    if tail_start < tail_end {
        plane.pixels[tail_start..tail_end].fill(last_idx as u8);
    }
}

/// Creates the shaded EPG OSD background region (`vout_OSDBackground`).
pub fn vout_osd_background(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    argb: u32,
) -> Option<SubpictureRegion> {
    if width <= 0 || height <= 0 {
        return None;
    }

    let palette = spuregion_create_vgradient_palette(GRADIENT_COLORS, argb, 0xFF00_0000);
    let mut fmt = VideoFormat::new(VLC_CODEC_YUVP);
    fmt.width = width as u32;
    fmt.visible_width = width as u32;
    fmt.height = height as u32;
    fmt.visible_height = height as u32;
    fmt.sar = VlcRational::new(1, 1);
    fmt.palette = Some(palette);

    let mut region = SubpictureRegion::new_picture(fmt);
    region.b_absolute = false;
    region.b_in_window = false;
    region.align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;
    region.x = x;
    region.y = y;

    if let Some(ref mut pic) = region.picture {
        if let Some(plane) = pic.planes.first_mut() {
            spuregion_create_vgradient_fill(plane, GRADIENT_COLORS);
        }
    }

    Some(region)
}

/// Creates the current-program progress slider region (`vout_OSDEpgSlider`).
pub fn vout_osd_epg_slider(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    ratio: f32,
) -> Option<SubpictureRegion> {
    if width <= 0 || height <= 0 {
        return None;
    }

    let c0 = hex_to_yuv(RGB_COLOR1);
    let c1 = hex_to_yuv(0x00ff_00);
    let c2 = hex_to_yuv(RGB_COLOR1);
    let c3 = hex_to_yuv(0x00ff_ffff);
    let palette = VideoPalette {
        entries: vec![
            [c0[0], c0[1], c0[2], 0x20],
            [c1[0], c1[1], c1[2], 0xff],
            [c2[0], c2[1], c2[2], 0xC0],
            [c3[0], c3[1], c3[2], 0xff],
        ],
    };

    let mut fmt = VideoFormat::new(VLC_CODEC_YUVP);
    fmt.width = width as u32;
    fmt.visible_width = width as u32;
    fmt.height = height as u32;
    fmt.visible_height = height as u32;
    fmt.sar = VlcRational::new(1, 1);
    fmt.palette = Some(palette);

    let mut region = SubpictureRegion::new_picture(fmt);
    region.b_absolute = false;
    region.b_in_window = false;
    region.align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;
    region.x = x;
    region.y = y;

    let clamped_ratio = if ratio.is_nan() {
        0.0
    } else {
        ratio.clamp(0.0, 1.0)
    };
    let filled_part_width = (clamped_ratio * (width as f32)) as i32;

    if let Some(ref mut pic) = region.picture {
        if let Some(plane) = pic.planes.first_mut() {
            for j in 0..height {
                let row_offset = plane.pitch * (j as usize);
                for i in 0..width {
                    let is_outline = j == 0 || j == height - 1 || i == 0 || i == width - 1;
                    let is_border = j < 3
                        || j > height - 4
                        || i < 3
                        || i > width - 4
                        || i < filled_part_width;
                    let color = 2 * (is_border as u8) + (is_outline as u8);
                    plane.pixels[row_offset + (i as usize)] = color;
                }
            }
        }
    }

    Some(region)
}

/// Marks a chain of text segments as non-wrapping (`vout_OSDSegmentSetNoWrap`).
pub fn vout_osd_segment_set_no_wrap(segment: &mut TextSegment) {
    let mut current = Some(segment);
    while let Some(seg) = current {
        if let Some(ref mut style) = seg.style {
            style.wrap_info = WrapInfo::None;
            style.features |= STYLE_HAS_WRAP_INFO;
        }
        current = seg.next.as_deref_mut();
    }
}

/// Builds a styled text segment (`vout_OSDSegment`).
pub fn vout_osd_segment(text: &str, size: i32, color: u32) -> TextSegment {
    let mut style = TextStyle::create(STYLE_NO_DEFAULTS);
    style.font_size = size.max(1);
    style.font_color = color;
    style.font_alpha = STYLE_ALPHA_OPAQUE;
    style.outline_alpha = STYLE_ALPHA_TRANSPARENT;
    style.shadow_alpha = STYLE_ALPHA_TRANSPARENT;
    style.features |= STYLE_HAS_FONT_ALPHA
        | STYLE_HAS_FONT_COLOR
        | STYLE_HAS_OUTLINE_ALPHA
        | STYLE_HAS_SHADOW_ALPHA;

    let mut seg = TextSegment::new(text);
    seg.style = Some(style);
    seg
}

/// Wraps a channel logo picture into a positioned subpicture region (`vout_OSDImage`).
pub fn vout_osd_image(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    art_picture: Option<&Picture>,
) -> Option<SubpictureRegion> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let pic = art_picture?;
    let mut fmt_out = VideoFormat::new(VLC_CODEC_YUVA);
    fmt_out.width = w as u32;
    fmt_out.visible_width = w as u32;
    fmt_out.height = h as u32;
    fmt_out.visible_height = h as u32;

    let mut cloned = pic.clone();
    cloned.fmt = fmt_out;

    let mut image = SubpictureRegion::for_picture(cloned);
    image.b_absolute = false;
    image.b_in_window = false;
    image.x = x;
    image.y = y;
    image.align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;
    Some(image)
}

/// Applies max rendering bounds to a subpicture region (`vout_OSDRegionConstrain`).
pub fn vout_osd_region_constrain(region: &mut SubpictureRegion, w: i32, h: i32) {
    region.max_width = w;
    region.max_height = h;
}

/// Wraps a text segment chain in a top-left aligned text region (`vout_OSDTextRegion`).
pub fn vout_osd_text_region(segment: TextSegment, x: i32, y: i32) -> SubpictureRegion {
    let mut region = SubpictureRegion::new_text();
    region.b_absolute = false;
    region.b_in_window = false;
    region.fmt.sar = VlcRational::new(1, 1);
    region.text = Some(Box::new(segment));
    region.align = SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP;
    region.text_flags |=
        SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP | VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED;
    region.x = x;
    region.y = y;
    region
}

/// Convenience helper creating a single-segment text region (`vout_OSDEpgText`).
pub fn vout_osd_epg_text(
    text: &str,
    x: i32,
    y: i32,
    size: i32,
    color: u32,
) -> SubpictureRegion {
    vout_osd_text_region(vout_osd_segment(text, size, color), x, y)
}

/// Formats a Unix epoch timestamp (in seconds) as `HH:MM` (`vout_OSDPrintTime`).
pub fn vout_osd_print_time(epoch_seconds: i64) -> String {
    vout_osd_print_time_with_offset(epoch_seconds, 0)
}

/// Formats a Unix epoch timestamp with a timezone offset (in seconds) as `HH:MM`.
pub fn vout_osd_print_time_with_offset(epoch_seconds: i64, utc_offset_seconds: i32) -> String {
    let secs_of_day = epoch_seconds
        .saturating_add(utc_offset_seconds as i64)
        .rem_euclid(86_400);
    let hours = secs_of_day / 3_600;
    let minutes = (secs_of_day % 3_600) / 60;
    format!("{hours:02}:{minutes:02}")
}

/// Creates a text region for an EPG event formatted as `HH:MM-HH:MM <Title>` (`vout_OSDEpgEvent`).
pub fn vout_osd_epg_event(evt: &VlcEpgEvent, x: i32, y: i32, size: i32) -> SubpictureRegion {
    let start_str = vout_osd_print_time(evt.start);
    let end_str = vout_osd_print_time(evt.start.saturating_add(evt.duration as i64));
    let time_range = format!("{start_str}-{end_str} ");

    let mut segment = vout_osd_segment(&time_range, size, RGB_COLOR1);
    segment.next = Some(Box::new(vout_osd_segment(&evt.name, size, 0x00ff_ffff)));
    vout_osd_segment_set_no_wrap(&mut segment);
    vout_osd_text_region(segment, x, y)
}

/// Populates the right-hand text, event rows, slider, and clock regions (`vout_FillRightPanel`).
#[allow(clippy::too_many_arguments)]
pub fn vout_fill_right_panel(
    sys: &EpgSpuUpdaterSys,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rx: i32,
    _ry: i32,
    regions: &mut Vec<SubpictureRegion>,
) {
    let channel_name = sys.epg.name.as_deref().unwrap_or("");
    let name_region = vout_osd_epg_text(
        channel_name,
        x,
        y,
        (height as f64 * EPGOSD_TEXTSIZE_NAME) as i32,
        0x00ff_ffff,
    );
    regions.push(name_region);

    let p_current = sys.epg.current_event().or_else(|| sys.epg.events.first());
    let p_next = p_current.and_then(|cur| sys.epg.events.iter().find(|evt| evt.id != cur.id));

    if let Some(current) = p_current {
        let mut reg = vout_osd_epg_event(
            current,
            x,
            y + (height as f64 * osdepg_row(2.0)) as i32,
            (height as f64 * EPGOSD_TEXTSIZE_PROG) as i32,
        );
        vout_osd_region_constrain(&mut reg, width, 0);
        regions.push(reg);
    }

    if let Some(next) = p_next {
        let mut reg = vout_osd_epg_event(
            next,
            x,
            y + (height as f64 * osdepg_row(5.0)) as i32,
            (height as f64 * EPGOSD_TEXTSIZE_PROG) as i32,
        );
        vout_osd_region_constrain(&mut reg, width, 0);
        regions.push(reg);
    }

    let mut f_progress = 0.0_f32;
    if sys.time != 0 {
        if let Some(current) = sys.epg.current_event() {
            if current.duration > 0 {
                f_progress = (sys.time - current.start) as f32 / (current.duration as f32);
            }
        }
    }

    if let Some(slider) = vout_osd_epg_slider(
        x + (width as f64 * 0.05) as i32,
        y + (height as f64 * osdepg_row(9.0)) as i32,
        (width as f64 * 0.90) as i32,
        (height as f64 * osdepg_rows(1.0)) as i32,
        f_progress,
    ) {
        regions.push(slider);
    }

    if sys.time != 0 {
        let network_time = vout_osd_print_time(sys.time);
        let mut clock = vout_osd_epg_text(
            &network_time,
            rx,
            y + (height as f64 * osdepg_row(0.0)) as i32,
            (height as f64 * EPGOSD_TEXTSIZE_NTWK) as i32,
            RGB_COLOR1,
        );
        clock.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT;
        regions.push(clock);
    }
}

/// Builds all EPG OSD subpicture regions for the target display rectangle (`vout_BuildOSDEpg`).
pub fn vout_build_osd_epg(
    sys: &EpgSpuUpdaterSys,
    regions: &mut Vec<SubpictureRegion>,
    x: i32,
    y: i32,
    visible_width: i32,
    visible_height: i32,
) {
    let i_padding = (visible_height as f64 * (OSDEPG_HEIGHT * OSDEPG_PADDING)) as i32;

    if let Some(bg) = vout_osd_background(
        x + (visible_width as f64 * OSDEPG_LEFT) as i32,
        y + (visible_height as f64 * OSDEPG_TOP) as i32,
        (visible_width as f64 * OSDEPG_WIDTH) as i32,
        (visible_height as f64 * OSDEPG_HEIGHT) as i32,
        ARGB_BGCOLOR,
    ) {
        regions.push(bg);
    }

    let mut panel_x = x + (visible_width as f64 * OSDEPG_LEFT) as i32 + i_padding;
    let panel_y = y + (visible_height as f64 * OSDEPG_TOP) as i32 + i_padding;
    let mut panel_w = (visible_width as f64 * OSDEPG_WIDTH) as i32 - 2 * i_padding;
    let panel_h = (visible_height as f64 * OSDEPG_HEIGHT) as i32 - 2 * i_padding;
    let panel_rx = (visible_width as f64 * OSDEPG_LEFT) as i32 + i_padding;
    let panel_ry =
        (visible_height as f64 * (1.0 - OSDEPG_TOP - OSDEPG_HEIGHT)) as i32 + i_padding;

    if sys.art.is_some() {
        let logo_x = panel_x;
        let logo_y = panel_y;
        let logo_w = panel_h;
        let logo_h = panel_h;

        if let Some(logo_bg) =
            vout_osd_background(logo_x, logo_y, logo_w, logo_h, 0xFF00_0000 | RGB_COLOR1)
        {
            regions.push(logo_bg);
        }

        let logo_padding = (visible_height as f64 * (OSDEPG_LOGO_SIZE * OSDEPG_PADDING)) as i32;
        if let Some(logo_img) = vout_osd_image(
            logo_x + logo_padding,
            logo_y + logo_padding,
            logo_w - 2 * logo_padding,
            logo_h - 2 * logo_padding,
            sys.art_picture.as_ref(),
        ) {
            regions.push(logo_img);
        }

        panel_x += logo_w + i_padding;
        panel_w -= logo_w + i_padding;
    }

    vout_fill_right_panel(
        sys, panel_x, panel_y, panel_w, panel_h, panel_rx, panel_ry, regions,
    );
}

/// Rebuilds the EPG subpicture regions when destination video geometry changes (`OSDEpgUpdate`).
pub fn osd_epg_update(subpic: &mut Subpicture, cfg: &SpuUpdaterConfig) {
    let fmt_dst = &cfg.current.video_dst;
    if let Some(ref prev) = cfg.previous {
        if prev.video_dst.is_similar(fmt_dst) {
            return;
        }
    }

    let Some(sys) = subpic.updater_sys.clone() else {
        return;
    };

    subpic.regions.clear();

    let sar_num = fmt_dst.sar.num;
    let sar_den = if fmt_dst.sar.den == 0 {
        1
    } else {
        fmt_dst.sar.den
    };
    let i_x_offset = fmt_dst.x_offset.saturating_mul(sar_num) / sar_den;

    subpic.original_picture_width = fmt_dst.visible_width.saturating_mul(sar_num) / sar_den;
    subpic.original_picture_height = fmt_dst.visible_height;

    vout_build_osd_epg(
        &sys,
        &mut subpic.regions,
        i_x_offset as i32,
        fmt_dst.y_offset as i32,
        subpic.original_picture_width as i32,
        subpic.original_picture_height as i32,
    );
}

/// Builds and queues an EPG OSD subpicture on `vout` from `input` (`vout_OSDEpg`).
pub fn vout_osd_epg(vout: &mut VoutThread, input: &InputItem) -> VlcResult<()> {
    let mut epg: Option<VlcEpg> = None;

    if let Some(ref tmp) = input.epg_table {
        let mut copy = VlcEpg::new(tmp.id, tmp.source_id);
        let p_current_event = tmp.current_event();

        if let Some(cur) = p_current_event {
            let start = cur.start;
            if copy.add_event(cur.clone()) {
                copy.set_current(start);
            }
        }

        let mut p_next: Option<&VlcEpgEvent> = None;
        for evt in &tmp.events {
            let earlier_than_next = match p_next {
                None => true,
                Some(n) => n.start > evt.start,
            };
            let after_current = match p_current_event {
                None => true,
                Some(cur) => {
                    evt.id != cur.id && evt.start >= cur.start.saturating_add(cur.duration as i64)
                }
            };
            if earlier_than_next && after_current {
                p_next = Some(evt);
            }
        }

        if let Some(next_evt) = p_next {
            copy.add_event(next_evt.clone());
        }

        if !copy.events.is_empty() {
            copy.name = tmp.name.clone();
            epg = Some(copy);
        }
    }

    let epg_time = input.epg_time;
    let mut epg = match epg {
        Some(e) => e,
        None => return Err(VlcError::Generic("no EPG event available".to_string())),
    };

    if epg.name.is_none() {
        epg.name = input.meta.get("title").map(ToOwned::to_owned);
    }

    let art = input
        .meta
        .get("artwork_url")
        .map(ToOwned::to_owned)
        .or_else(|| get_default_art_uri(input.sys_data_dir.as_deref()));

    let sys = EpgSpuUpdaterSys {
        epg,
        time: epg_time,
        art,
        art_picture: input.art_picture.clone(),
    };

    let now = vout.now_tick;
    let mut subpic = Subpicture::new(Some(sys));
    subpic.channel = VOUT_SPU_CHANNEL_OSD;
    subpic.start = now;
    subpic.stop = now.saturating_add(vlc_tick_from_sec(EPG_OSD_DURATION_SEC));
    subpic.b_ephemer = true;
    subpic.b_fade = true;
    subpic.b_subtitle = false;

    vout.put_subpicture(subpic);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_constants_and_color_conversions() {
        assert!((OSDEPG_WIDTH - 0.95).abs() < 1e-12);
        assert!((OSDEPG_ROW_HEIGHT - 0.1).abs() < 1e-12);
        assert!((osdepg_rows(2.0) - EPGOSD_TEXTSIZE_NAME).abs() < 1e-12);

        let palette = spuregion_create_vgradient_palette(GRADIENT_COLORS, ARGB_BGCOLOR, 0xFF00_0000);
        assert_eq!(palette.entries.len(), GRADIENT_COLORS as usize);
        assert_eq!(palette.entries[0][3], 0xC0);
        assert!(palette.entries[0][0] >= palette.entries[39][0]);

        let white_yuv = hex_to_yuv(0x00ff_ffff);
        assert_eq!(white_yuv, [235, 128, 128]);
    }

    #[test]
    fn time_formatting_and_slider_rendering() {
        assert_eq!(vout_osd_print_time(0), "00:00");
        assert_eq!(vout_osd_print_time(13 * 3600 + 45 * 60 + 12), "13:45");
        assert_eq!(vout_osd_print_time_with_offset(23 * 3600 + 30 * 60, 3600), "00:30");

        let slider = vout_osd_epg_slider(10, 20, 100, 12, 0.5).expect("slider created");
        assert_eq!(slider.fmt.chroma, VLC_CODEC_YUVP);
        let plane = &slider.picture.as_ref().unwrap().planes[0];
        assert_eq!(plane.pixels[0], 3);
        assert_eq!(plane.pixels[5 * 100 + 10], 2);
        assert_eq!(plane.pixels[5 * 100 + 80], 0);
    }

    #[test]
    fn vout_osd_epg_selects_current_and_next_and_renders_regions() {
        let mut epg = VlcEpg::new(1, 42);
        epg.name = None;
        epg.add_event(VlcEpgEvent::new(10, 1000, 1800, "Current Show"));
        epg.add_event(VlcEpgEvent::new(11, 2800, 1800, "Next Show"));
        epg.add_event(VlcEpgEvent::new(12, 4600, 1800, "Later Show"));
        epg.set_current(1000);

        let mut input = InputItem {
            epg_table: Some(epg),
            epg_time: 1900,
            meta: VlcMeta::new(),
            sys_data_dir: Some("/usr/share/vlc".to_string()),
            art_picture: None,
        };
        input.meta.set("title", "Channel One");

        let mut vout = VoutThread {
            now_tick: vlc_tick_from_sec(10),
            subpictures: Vec::new(),
        };

        vout_osd_epg(&mut vout, &input).expect("EPG subpicture queued");
        assert_eq!(vout.subpictures.len(), 1);

        let subpic = &mut vout.subpictures[0];
        assert_eq!(subpic.channel, VOUT_SPU_CHANNEL_OSD);
        assert_eq!(subpic.stop - subpic.start, vlc_tick_from_sec(EPG_OSD_DURATION_SEC));
        assert!(subpic.b_ephemer && subpic.b_fade && !subpic.b_subtitle);

        let sys = subpic.updater_sys.as_ref().unwrap();
        assert_eq!(sys.epg.name.as_deref(), Some("Channel One"));
        assert_eq!(sys.epg.events.len(), 2);
        assert_eq!(sys.epg.events[0].name, "Current Show");
        assert_eq!(sys.epg.events[1].name, "Next Show");
        assert_eq!(
            sys.art.as_deref(),
            Some("file:///usr/share/vlc/icons/hicolor/128x128/vlc.png")
        );

        let mut dst = VideoFormat::new(VLC_CODEC_YUVA);
        dst.width = 1920;
        dst.height = 1080;
        dst.visible_width = 1920;
        dst.visible_height = 1080;
        let cfg = SpuUpdaterConfig {
            current: SpuUpdaterVideoState {
                video_dst: dst.clone(),
                display_width: 1920,
                display_height: 1080,
            },
            previous: None,
            pts: subpic.start,
        };

        osd_epg_update(subpic, &cfg);
        assert!(!subpic.regions.is_empty());
        assert_eq!(subpic.original_picture_width, 1920);
        assert_eq!(subpic.original_picture_height, 1080);

        let region_count = subpic.regions.len();
        let cfg_same = SpuUpdaterConfig {
            current: SpuUpdaterVideoState {
                video_dst: dst.clone(),
                display_width: 1920,
                display_height: 1080,
            },
            previous: Some(SpuUpdaterVideoState {
                video_dst: dst,
                display_width: 1920,
                display_height: 1080,
            }),
            pts: subpic.start,
        };
        osd_epg_update(subpic, &cfg_same);
        assert_eq!(subpic.regions.len(), region_count);
    }

    #[test]
    fn vout_osd_epg_returns_error_when_empty() {
        let input = InputItem::default();
        let mut vout = VoutThread::default();
        let err = vout_osd_epg(&mut vout, &input).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(vout.subpictures.is_empty());
    }
}
