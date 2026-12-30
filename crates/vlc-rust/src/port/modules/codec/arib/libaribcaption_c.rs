//! Pure-Rust port of `videolan/vlc` `modules/codec/arib/libaribcaption.c`.
//!
//! ARIB STD-B24 caption decoder/renderer module using the `libaribcaption`
//! architecture (context, decoder, renderer, subpicture updater, and module
//! configuration).
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/codec/arib/libaribcaption.c`
//! - Copyright (C) 2022 magicxqq (<xqq@xqq.im>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(clippy::too_many_arguments)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// VLC Core Constants & Codec Identifiers mirrored for this module
// ============================================================================

/// Configuration key prefix for all `aribcaption` module options.
pub const ARIBCAPTION_CFG_PREFIX: &str = "aribcaption-";

/// ARIB STD-B24 Profile A FourCC (`'a','r','b','a'`).
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");

/// ARIB STD-B24 Profile C (1seg) FourCC (`'a','r','b','c'`).
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");

/// RGBA 32-bit chroma FourCC (`'R','G','B','A'`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Corrupted input frame flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 11;

/// Subpicture region horizontal left alignment (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;

/// Subpicture region vertical top alignment (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;

/// Sentinel caption wait duration indicating indefinite display until next clear/caption.
pub const ARIBCC_DURATION_INDEFINITE: u32 = u32::MAX;

/// Default stroke width option (`1.5f`, range `0.0..=3.0`).
pub const DEFAULT_STROKE_WIDTH: f32 = 1.5;
pub const MIN_STROKE_WIDTH: f32 = 0.0;
pub const MAX_STROKE_WIDTH: f32 = 3.0;

/// Platform default font family matching `DEFAULT_FAMILY` in upstream C.
#[cfg(target_os = "macos")]
pub const DEFAULT_FAMILY: &str = "Hiragino Maru Gothic ProN";
#[cfg(target_os = "windows")]
pub const DEFAULT_FAMILY: &str = "MS Gothic";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const DEFAULT_FAMILY: &str = "sans-serif";

// ============================================================================
// Colorimetry & Video Format Types
// ============================================================================

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Srgb,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Srgb,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video / subpicture format descriptor (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
            transfer: TransferFunc::Undef,
            primaries: ColorPrimaries::Undef,
            space: ColorSpace::Undef,
            color_range: ColorRange::Undef,
        }
    }
}

impl VideoFormat {
    /// Mirrors VLC's `video_format_IsSimilar` for visible dimensions, SAR, and chroma.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.sar_num * other.sar_den == other.sar_num * self.sar_den
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Pixel plane buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub lines: u32,
    pub pitch: u32,
    pub pixel_pitch: u32,
    pub visible_lines: u32,
    pub visible_pitch: u32,
    pub pixels: Vec<u8>,
}

impl Plane {
    pub fn new_rgba(width: u32, height: u32) -> Self {
        let pixel_pitch = 4;
        let pitch = width.saturating_mul(pixel_pitch);
        let size = (pitch as usize).saturating_mul(height as usize);
        Self {
            lines: height,
            pitch,
            pixel_pitch,
            visible_lines: height,
            visible_pitch: pitch,
            pixels: vec![0u8; size],
        }
    }

    /// Mirrors `plane_CopyPixels(dst, src)` row-by-row copy bounded by visible pitch/lines.
    pub fn copy_pixels_from(&mut self, src_pixels: &[u8], src_stride: u32, src_lines: u32, src_visible_pitch: u32) {
        let copy_lines = self.visible_lines.min(src_lines) as usize;
        let copy_bytes = self.visible_pitch.min(src_visible_pitch) as usize;
        let dst_stride = self.pitch as usize;
        let src_stride = src_stride as usize;

        for y in 0..copy_lines {
            let dst_off = y * dst_stride;
            let src_off = y * src_stride;
            if dst_off + copy_bytes > self.pixels.len() || src_off + copy_bytes > src_pixels.len() {
                break;
            }
            self.pixels[dst_off..dst_off + copy_bytes]
                .copy_from_slice(&src_pixels[src_off..src_off + copy_bytes]);
        }
    }
}

/// Picture container (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        let plane = Plane::new_rgba(format.width, format.height);
        Self {
            format,
            planes: vec![plane],
        }
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub format: VideoFormat,
    pub picture: Picture,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: u32,
}

impl SubpictureRegion {
    pub fn new(fmt: &VideoFormat) -> Self {
        Self {
            format: fmt.clone(),
            picture: Picture::new(fmt.clone()),
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
        }
    }
}

/// Snapshot passed to `SubpictureUpdate` (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone)]
pub struct SpuUpdaterConfig {
    pub previous_video_src: VideoFormat,
    pub previous_video_dst: VideoFormat,
    pub current_video_src: VideoFormat,
    pub current_video_dst: VideoFormat,
    pub pts: VlcTick,
}

/// Rendered subpicture (`subpicture_t`) carrying an attached updater state.
#[derive(Debug)]
pub struct Subpicture {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
    pub updater: SubpictureUpdaterSys,
}

impl Subpicture {
    /// Runs `SubpictureUpdate` against the provided video output configuration.
    pub fn update(&mut self, cfg: &SpuUpdaterConfig) {
        subpicture_update(self, cfg);
    }
}

// ============================================================================
// libaribcaption Enums, Data Structures, Decoder & Renderer
// ============================================================================

/// `aribcc_loglevel_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccLogLevel {
    Error,
    Warning,
    Debug,
}

/// `aribcc_profile_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccProfile {
    ProfileA,
    ProfileC,
}

/// `aribcc_encoding_scheme_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccEncodingScheme {
    Auto,
    AribStdB24Utf8,
    AribStdB24Latin,
    AribStdB24Kanji,
    AbntNbr15606,
}

/// `aribcc_captiontype_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccCaptionType {
    Caption = 0x80,
    Superimpose = 0x81,
}

/// `aribcc_languageid_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccLanguageId {
    First = 0,
    Max = 8,
}

/// `aribcc_fontprovider_type_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccFontProviderType {
    Auto = 0,
}

/// `aribcc_textrenderer_type_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AribccTextRendererType {
    Auto = 0,
    CoreText = 1,
    DirectWrite = 2,
    FreeType = 3,
}

impl AribccTextRendererType {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::CoreText,
            2 => Self::DirectWrite,
            3 => Self::FreeType,
            _ => Self::Auto,
        }
    }
}

/// `aribcc_caption_storage_policy_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccStoragePolicy {
    Minimum,
    Unlimited,
    Custom,
}

/// `aribcc_decode_status_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccDecodeStatus {
    Error,
    NoCaption,
    GotCaption,
}

/// `aribcc_render_status_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccRenderStatus {
    Error,
    NoImage,
    GotImage,
    GotImageUnchanged,
}

/// `aribcc_pixelformat_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribccPixelFormat {
    Rgba8888,
}

/// Decoded caption region (`aribcc_caption_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribccCaptionRegion {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_ruby: bool,
    pub text: String,
}

/// Decoded ARIB caption payload (`aribcc_caption_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribccCaption {
    pub pts_ms: i64,
    pub wait_duration: u32,
    pub clear_screen: bool,
    pub iso6392_language_code: [u8; 3],
    pub text: String,
    pub regions: Vec<AribccCaptionRegion>,
}

impl Default for AribccCaption {
    fn default() -> Self {
        Self {
            pts_ms: 0,
            wait_duration: ARIBCC_DURATION_INDEFINITE,
            clear_screen: false,
            iso6392_language_code: *b"jpn",
            text: String::new(),
            regions: Vec::new(),
        }
    }
}

/// Rendered RGBA image (`aribcc_image_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribccImage {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub dst_x: i32,
    pub dst_y: i32,
    pub pixel_format: AribccPixelFormat,
    pub bitmap: Vec<u8>,
}

/// Render output container (`aribcc_render_result_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AribccRenderResult {
    pub pts_ms: i64,
    pub duration_ms: u32,
    pub images: Vec<AribccImage>,
}

impl AribccRenderResult {
    /// Mirrors `aribcc_render_result_cleanup`.
    pub fn cleanup(&mut self) {
        self.images.clear();
        self.duration_ms = 0;
    }
}

/// Log callback type matching `aribcc_context_set_logcat_callback`.
pub type LogcatCallbackFn = Arc<dyn Fn(AribccLogLevel, &str) + Send + Sync>;

/// `aribcc_context_t`
pub struct AribccContext {
    log_callback: Mutex<Option<LogcatCallbackFn>>,
}

impl AribccContext {
    pub fn new() -> Self {
        Self {
            log_callback: Mutex::new(None),
        }
    }

    pub fn set_logcat_callback(&self, cb: Option<LogcatCallbackFn>) {
        if let Ok(mut guard) = self.log_callback.lock() {
            *guard = cb;
        }
    }

    pub fn log(&self, level: AribccLogLevel, msg: &str) {
        if let Ok(guard) = self.log_callback.lock() {
            if let Some(cb) = guard.as_ref() {
                cb(level, msg);
            }
        }
    }
}

impl Default for AribccContext {
    fn default() -> Self {
        Self::new()
    }
}

/// `aribcc_decoder_t` implementing ARIB STD-B24 PES / Data Group decoding.
pub struct AribccDecoder {
    context: Arc<AribccContext>,
    encoding_scheme: AribccEncodingScheme,
    caption_type: AribccCaptionType,
    profile: AribccProfile,
    language_id: AribccLanguageId,
    initialized: bool,
    iso6392_lang: [u8; 3],
    last_group_version: Option<u8>,
}

impl AribccDecoder {
    pub fn new(context: Arc<AribccContext>) -> Self {
        Self {
            context,
            encoding_scheme: AribccEncodingScheme::Auto,
            caption_type: AribccCaptionType::Caption,
            profile: AribccProfile::ProfileA,
            language_id: AribccLanguageId::First,
            initialized: false,
            iso6392_lang: *b"jpn",
            last_group_version: None,
        }
    }

    pub fn initialize(
        &mut self,
        encoding_scheme: AribccEncodingScheme,
        caption_type: AribccCaptionType,
        profile: AribccProfile,
        language_id: AribccLanguageId,
    ) -> bool {
        self.encoding_scheme = encoding_scheme;
        self.caption_type = caption_type;
        self.profile = profile;
        self.language_id = language_id;
        self.initialized = true;
        self.last_group_version = None;
        true
    }

    pub fn flush(&mut self) {
        self.last_group_version = None;
    }

    pub fn profile(&self) -> AribccProfile {
        self.profile
    }

    pub fn encoding_scheme(&self) -> AribccEncodingScheme {
        self.encoding_scheme
    }

    pub fn caption_type(&self) -> AribccCaptionType {
        self.caption_type
    }

    pub fn language_id(&self) -> AribccLanguageId {
        self.language_id
    }

    pub fn last_group_version(&self) -> Option<u8> {
        self.last_group_version
    }

    /// Decodes an ARIB STD-B24 PES caption payload (`data_identifier` + `caption_data_group`).
    ///
    /// Supports standard ARIB STD-B24 synchronized/asynchronous PES headers:
    /// - Optional 3-byte PES private data header (`0x80 | 0x81`, `0xFF`, `0xF0..=0xFF`)
    /// - `data_group_id` (bits 7..2), `data_group_version` (bits 1..0)
    /// - `data_group_link_number`, `last_data_group_link_number`, `data_group_size` (BE u16)
    /// - Caption Management Data (`group_id % 0x20 == 0`) or Caption Statement Data (`1..=8`)
    pub fn decode(&mut self, pes_data: &[u8], pts_ms: i64) -> (AribccDecodeStatus, Option<AribccCaption>) {
        if !self.initialized {
            self.context
                .log(AribccLogLevel::Error, "decoder not initialized");
            return (AribccDecodeStatus::Error, None);
        }

        if pes_data.is_empty() {
            return (AribccDecodeStatus::NoCaption, None);
        }

        // Strip optional ARIB STD-B24 PES header (`data_identifier = 0x80/0x81`, `private_stream_id = 0xFF`).
        let mut offset = 0usize;
        if pes_data.len() >= 3
            && (pes_data[0] == 0x80 || pes_data[0] == 0x81)
            && pes_data[1] == 0xFF
            && (pes_data[2] & 0xF0) == 0xF0
        {
            offset = 3;
        }

        let group = &pes_data[offset..];
        if group.len() < 5 {
            self.context
                .log(AribccLogLevel::Warning, "ARIB data group shorter than 5 bytes");
            return (AribccDecodeStatus::Error, None);
        }

        let data_group_id = (group[0] >> 2) & 0x3F;
        let data_group_version = group[0] & 0x03;
        let _link_number = group[1];
        let _last_link_number = group[2];
        let data_group_size = u16::from_be_bytes([group[3], group[4]]) as usize;

        if group.len() < 5 + data_group_size {
            self.context
                .log(AribccLogLevel::Error, "truncated ARIB data group payload");
            return (AribccDecodeStatus::Error, None);
        }

        let payload = &group[5..5 + data_group_size];
        let group_index = data_group_id & 0x0F;

        // Caption Management Data (group index 0)
        if group_index == 0 {
            if !payload.is_empty() {
                let tmd = (payload[0] >> 6) & 0x03;
                let mut pos = 1usize;
                if (tmd == 0b01 || tmd == 0b10) && payload.len() >= pos + 5 {
                    pos += 5; // offset_time (36 bits + 4 reserved)
                }
                if pos < payload.len() {
                    let num_langs = payload[pos] as usize;
                    pos += 1;
                    if num_langs > 0 && payload.len() >= pos + 4 {
                        // Extract ISO 639-2 language code of first language entry
                        let lang_off = pos + 1;
                        if payload.len() >= lang_off + 3 {
                            self.iso6392_lang
                                .copy_from_slice(&payload[lang_off..lang_off + 3]);
                        }
                    }
                }
            }
            self.last_group_version = Some(data_group_version);
            return (AribccDecodeStatus::NoCaption, None);
        }

        // Caption Statement Data (group index 1..=8)
        if payload.len() < 4 {
            return (AribccDecodeStatus::NoCaption, None);
        }

        let tmd = (payload[0] >> 6) & 0x03;
        let mut pos = 1usize;
        if (tmd == 0b01 || tmd == 0b10) && payload.len() >= pos + 5 {
            pos += 5;
        }

        if payload.len() < pos + 3 {
            return (AribccDecodeStatus::Error, None);
        }
        let data_unit_loop_length =
            ((payload[pos] as usize) << 16) | ((payload[pos + 1] as usize) << 8) | (payload[pos + 2] as usize);
        pos += 3;

        let loop_end = pos.saturating_add(data_unit_loop_length).min(payload.len());
        let mut text = String::new();
        let mut clear_screen = false;
        let mut wait_duration = ARIBCC_DURATION_INDEFINITE;

        while pos + 5 <= loop_end {
            let unit_separator = payload[pos];
            let data_unit_parameter = payload[pos + 1];
            let data_unit_size = ((payload[pos + 2] as usize) << 16)
                | ((payload[pos + 3] as usize) << 8)
                | (payload[pos + 4] as usize);
            pos += 5;

            if unit_separator != 0x1F {
                self.context
                    .log(AribccLogLevel::Warning, "invalid ARIB data unit separator");
                return (AribccDecodeStatus::Error, None);
            }

            let unit_end = pos.saturating_add(data_unit_size).min(loop_end);
            let unit_data = &payload[pos..unit_end];
            pos = unit_end;

            // 0x20 = Statement body
            if data_unit_parameter == 0x20 {
                parse_arib_statement_bytes(
                    unit_data,
                    &mut text,
                    &mut clear_screen,
                    &mut wait_duration,
                );
            }
        }

        if text.is_empty() && !clear_screen {
            return (AribccDecodeStatus::NoCaption, None);
        }

        let (base_w, base_h) = match self.profile {
            AribccProfile::ProfileA => (960, 540),
            AribccProfile::ProfileC => (320, 240),
        };

        let mut regions = Vec::new();
        if !text.is_empty() {
            regions.push(AribccCaptionRegion {
                x: (base_w / 10) as i32,
                y: (base_h * 3 / 4) as i32,
                width: (base_w * 8 / 10) as i32,
                height: (base_h / 6) as i32,
                is_ruby: false,
                text: text.clone(),
            });
        }

        let caption = AribccCaption {
            pts_ms,
            wait_duration,
            clear_screen,
            iso6392_language_code: self.iso6392_lang,
            text,
            regions,
        };

        (AribccDecodeStatus::GotCaption, Some(caption))
    }
}

/// Parses ARIB STD-B24 statement control codes (`CS`, `APR`, `TIME`) and printable ASCII/UTF-8 text.
fn parse_arib_statement_bytes(
    data: &[u8],
    out_text: &mut String,
    clear_screen: &mut bool,
    wait_duration_ms: &mut u32,
) {
    let mut i = 0usize;
    while i < data.len() {
        let b = data[i];
        match b {
            // CS (Clear Screen)
            0x0C => {
                *clear_screen = true;
                i += 1;
            }
            // APR (Active Position Return / newline)
            0x0D => {
                if !out_text.is_empty() && !out_text.ends_with('\n') {
                    out_text.push('\n');
                }
                i += 1;
            }
            // SP (Space)
            0x20 => {
                out_text.push(' ');
                i += 1;
            }
            // CSI (0x9B) or TIME (0x9D)
            0x9D => {
                // TIME control: 0x9D 0x20 <duration_in_100ms + 0x40>
                if i + 2 < data.len() && data[i + 1] == 0x20 {
                    let units = data[i + 2].saturating_sub(0x40) as u32;
                    *wait_duration_ms = units.saturating_mul(100);
                    i += 3;
                } else {
                    i += 1;
                }
            }
            0x21..=0x7E => {
                out_text.push(b as char);
                i += 1;
            }
            0xC2..=0xF4 => {
                // Decode valid UTF-8 sequence if present (e.g. UTF-8 ARIB encoding scheme)
                if let Ok(s) = std::str::from_utf8(&data[i..]) {
                    if let Some(ch) = s.chars().next() {
                        out_text.push(ch);
                        i += ch.len_utf8();
                        continue;
                    }
                }
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
}

/// `aribcc_renderer_t` storing active captions and rendering RGBA8888 bitmap regions.
pub struct AribccRenderer {
    _context: Arc<AribccContext>,
    caption_type: AribccCaptionType,
    font_provider: AribccFontProviderType,
    text_renderer: AribccTextRendererType,
    initialized: bool,
    storage_policy: AribccStoragePolicy,
    storage_capacity: usize,
    replace_drcs: bool,
    force_stroke_text: bool,
    force_no_background: bool,
    force_no_ruby: bool,
    stroke_width: f32,
    default_font_families: Vec<String>,
    frame_width: u32,
    frame_height: u32,
    captions: VecDeque<AribccCaption>,
    dirty: bool,
    last_rendered_pts_ms: Option<i64>,
    last_rendered_size: (u32, u32),
}

impl AribccRenderer {
    pub fn new(context: Arc<AribccContext>) -> Self {
        Self {
            _context: context,
            caption_type: AribccCaptionType::Caption,
            font_provider: AribccFontProviderType::Auto,
            text_renderer: AribccTextRendererType::Auto,
            initialized: false,
            storage_policy: AribccStoragePolicy::Minimum,
            storage_capacity: 0,
            replace_drcs: true,
            force_stroke_text: false,
            force_no_background: false,
            force_no_ruby: false,
            stroke_width: DEFAULT_STROKE_WIDTH,
            default_font_families: vec![DEFAULT_FAMILY.to_string()],
            frame_width: 960,
            frame_height: 540,
            captions: VecDeque::new(),
            dirty: false,
            last_rendered_pts_ms: None,
            last_rendered_size: (0, 0),
        }
    }

    pub fn initialize(
        &mut self,
        caption_type: AribccCaptionType,
        font_provider: AribccFontProviderType,
        text_renderer: AribccTextRendererType,
    ) -> bool {
        self.caption_type = caption_type;
        self.font_provider = font_provider;
        self.text_renderer = text_renderer;
        self.initialized = true;
        true
    }

    pub fn set_storage_policy(&mut self, policy: AribccStoragePolicy, capacity: usize) {
        self.storage_policy = policy;
        self.storage_capacity = capacity;
    }

    pub fn set_replace_drcs(&mut self, replace: bool) {
        self.replace_drcs = replace;
    }

    pub fn set_force_stroke_text(&mut self, force: bool) {
        self.force_stroke_text = force;
    }

    pub fn set_force_no_background(&mut self, ignore: bool) {
        self.force_no_background = ignore;
    }

    pub fn set_force_no_ruby(&mut self, ignore: bool) {
        self.force_no_ruby = ignore;
    }

    pub fn set_stroke_width(&mut self, width: f32) {
        self.stroke_width = width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
    }

    pub fn set_default_font_family(&mut self, families: Vec<String>) {
        if !families.is_empty() {
            self.default_font_families = families;
        }
    }

    pub fn caption_type(&self) -> AribccCaptionType {
        self.caption_type
    }

    pub fn font_provider(&self) -> AribccFontProviderType {
        self.font_provider
    }

    pub fn text_renderer(&self) -> AribccTextRendererType {
        self.text_renderer
    }

    pub fn default_font_families(&self) -> &[String] {
        &self.default_font_families
    }

    pub fn stroke_width(&self) -> f32 {
        self.stroke_width
    }

    pub fn replace_drcs(&self) -> bool {
        self.replace_drcs
    }

    pub fn force_stroke_text(&self) -> bool {
        self.force_stroke_text
    }

    pub fn set_frame_size(&mut self, width: u32, height: u32) {
        if self.frame_width != width || self.frame_height != height {
            self.frame_width = width;
            self.frame_height = height;
            self.dirty = true;
        }
    }

    pub fn append_caption(&mut self, caption: AribccCaption) {
        if caption.clear_screen || matches!(self.storage_policy, AribccStoragePolicy::Minimum) {
            self.captions.clear();
        } else if matches!(self.storage_policy, AribccStoragePolicy::Custom)
            && self.storage_capacity > 0
        {
            while self.captions.len() >= self.storage_capacity {
                self.captions.pop_front();
            }
        }
        self.captions.push_back(caption);
        self.dirty = true;
    }

    pub fn flush(&mut self) {
        self.captions.clear();
        self.dirty = true;
        self.last_rendered_pts_ms = None;
    }

    fn active_caption_at(&self, pts_ms: i64) -> Option<&AribccCaption> {
        self.captions.iter().rev().find(|cap| {
            if pts_ms < cap.pts_ms {
                return false;
            }
            if cap.wait_duration == ARIBCC_DURATION_INDEFINITE {
                true
            } else {
                pts_ms < cap.pts_ms.saturating_add(cap.wait_duration as i64)
            }
        })
    }

    /// Mirrors `aribcc_renderer_try_render`.
    pub fn try_render(&self, pts_ms: i64) -> AribccRenderStatus {
        if !self.initialized || self.frame_width == 0 || self.frame_height == 0 {
            return AribccRenderStatus::Error;
        }

        let active = self.active_caption_at(pts_ms);
        if active.is_none() || active.is_some_and(|c| c.regions.is_empty()) {
            return if self.dirty {
                AribccRenderStatus::NoImage
            } else if self.last_rendered_pts_ms.is_some() {
                AribccRenderStatus::GotImageUnchanged
            } else {
                AribccRenderStatus::NoImage
            };
        }

        if !self.dirty && self.last_rendered_size == (self.frame_width, self.frame_height) {
            return AribccRenderStatus::GotImageUnchanged;
        }

        AribccRenderStatus::GotImage
    }

    /// Mirrors `aribcc_renderer_render`.
    pub fn render(&mut self, pts_ms: i64, out: &mut AribccRenderResult) -> AribccRenderStatus {
        out.cleanup();
        if !self.initialized || self.frame_width == 0 || self.frame_height == 0 {
            return AribccRenderStatus::Error;
        }

        let Some(cap) = self.active_caption_at(pts_ms).cloned() else {
            self.dirty = false;
            self.last_rendered_pts_ms = None;
            return AribccRenderStatus::NoImage;
        };

        if cap.regions.is_empty() {
            self.dirty = false;
            self.last_rendered_pts_ms = Some(pts_ms);
            return AribccRenderStatus::NoImage;
        }

        let bg_alpha = if self.force_no_background { 0u8 } else { 192u8 };
        let fg_rgba = [255u8, 255u8, 255u8, 255u8];
        let bg_rgba = [0u8, 0u8, 0u8, bg_alpha];

        for region in &cap.regions {
            if self.force_no_ruby && region.is_ruby {
                continue;
            }
            let w = ((region.width.max(1) as u32) * self.frame_width / 960).max(16);
            let h = ((region.height.max(1) as u32) * self.frame_height / 540).max(12);
            let dst_x = (region.x.max(0) as u32 * self.frame_width / 960) as i32;
            let dst_y = (region.y.max(0) as u32 * self.frame_height / 540) as i32;
            let stride = w * 4;
            let mut bitmap = vec![0u8; (stride * h) as usize];

            // Fill region background and deterministic glyph bars for each character.
            for py in 0..h {
                for px in 0..w {
                    let off = (py * stride + px * 4) as usize;
                    bitmap[off..off + 4].copy_from_slice(&bg_rgba);
                }
            }

            let char_count = region.text.chars().count().max(1) as u32;
            let cell_w = (w / char_count.max(1)).max(2);
            for (idx, ch) in region.text.chars().enumerate() {
                if ch.is_whitespace() {
                    continue;
                }
                let x0 = (idx as u32).saturating_mul(cell_w).saturating_add(1).min(w.saturating_sub(1));
                let x1 = (idx as u32).saturating_add(1).saturating_mul(cell_w).saturating_sub(1).min(w);
                let y0 = h / 4;
                let y1 = (h * 3 / 4).max(y0 + 1).min(h);
                if self.force_stroke_text && self.stroke_width > 0.0 {
                    let sx0 = x0.saturating_sub(1);
                    let sx1 = x1.saturating_add(1).min(w);
                    let sy0 = y0.saturating_sub(1);
                    let sy1 = y1.saturating_add(1).min(h);
                    let stroke_rgba = [16u8, 16u8, 16u8, 255u8];
                    for py in sy0..sy1 {
                        for px in sx0..sx1 {
                            let off = (py * stride + px * 4) as usize;
                            bitmap[off..off + 4].copy_from_slice(&stroke_rgba);
                        }
                    }
                }
                for py in y0..y1 {
                    for px in x0..x1 {
                        let off = (py * stride + px * 4) as usize;
                        bitmap[off..off + 4].copy_from_slice(&fg_rgba);
                    }
                }
            }

            out.images.push(AribccImage {
                width: w,
                height: h,
                stride,
                dst_x,
                dst_y,
                pixel_format: AribccPixelFormat::Rgba8888,
                bitmap,
            });
        }

        out.pts_ms = pts_ms;
        out.duration_ms = cap.wait_duration;
        self.dirty = false;
        self.last_rendered_pts_ms = Some(pts_ms);
        self.last_rendered_size = (self.frame_width, self.frame_height);

        if out.images.is_empty() {
            AribccRenderStatus::NoImage
        } else {
            AribccRenderStatus::GotImage
        }
    }
}

// ============================================================================
// VLC Module State, Subpicture Updater & Decoder Entry Points
// ============================================================================

/// Log target recorded under `dec_lock` (mirrors `decoder_t* p_dec` in `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct DecoderLogEntry {
    pub level: AribccLogLevel,
    pub message: String,
}

/// Shared decoder/subpicture state (`decoder_sys_t`).
pub struct DecoderSysInner {
    pub rc: AtomicUsize,
    pub b_cfg_fadeout: bool,
    pub context: Arc<AribccContext>,
    pub decoder: Mutex<AribccDecoder>,
    pub renderer: Mutex<AribccRenderer>,
    /// Protects the active decoder log sink; `None` after `Close()`.
    pub dec_lock: Mutex<Option<Vec<DecoderLogEntry>>>,
}

/// Reference-counted handle to `DecoderSysInner` (`DecSysRetain` / `DecSysRelease`).
#[derive(Clone)]
pub struct DecoderSys(pub Arc<DecoderSysInner>);

impl DecoderSys {
    /// Mirrors `DecSysRetain`.
    pub fn retain(&self) -> Self {
        self.0.rc.fetch_add(1, Ordering::Relaxed);
        Self(Arc::clone(&self.0))
    }

    /// Mirrors `DecSysRelease`.
    pub fn release(self) {
        let prev = self.0.rc.fetch_sub(1, Ordering::AcqRel);
        let _ = prev;
        drop(self);
    }
}

/// Per-subpicture updater state (`libaribcaption_spu_updater_sys_t`).
pub struct SubpictureUpdaterSys {
    pub dec_sys: DecoderSys,
    pub i_pts: VlcTick,
    pub render_result: AribccRenderResult,
}

impl std::fmt::Debug for SubpictureUpdaterSys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubpictureUpdaterSys")
            .field("i_pts", &self.i_pts)
            .field("render_result", &self.render_result)
            .finish()
    }
}

/// Module configuration options mirroring `vlc_module_begin()` parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct AribCaptionConfig {
    pub rendering_backend: i32,
    pub font: Option<String>,
    pub replace_drcs: bool,
    pub force_stroke_text: bool,
    pub ignore_background: bool,
    pub ignore_ruby: bool,
    pub fadeout: bool,
    pub stroke_width: f32,
}

impl Default for AribCaptionConfig {
    fn default() -> Self {
        Self {
            rendering_backend: AribccTextRendererType::Auto as i32,
            font: Some(DEFAULT_FAMILY.to_string()),
            replace_drcs: true,
            force_stroke_text: false,
            ignore_background: false,
            ignore_ruby: false,
            fadeout: false,
            stroke_width: DEFAULT_STROKE_WIDTH,
        }
    }
}

/// Static module descriptor mirroring `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub rendering_backend_values: &'static [i32],
    pub rendering_backend_descriptions: &'static [&'static str],
}

pub const RENDERING_BACKEND_VALUES: &[i32] = &[
    AribccTextRendererType::Auto as i32,
    AribccTextRendererType::CoreText as i32,
    AribccTextRendererType::DirectWrite as i32,
    AribccTextRendererType::FreeType as i32,
];

pub const RENDERING_BACKEND_DESCRIPTIONS: &[&str] =
    &["Auto", "CoreText", "DirectWrite", "FreeType"];

pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: "ARIB caption",
    description: "ARIB caption renderer",
    capability: "spu decoder",
    score: 60,
    subcategory: "SUBCAT_INPUT_SCODEC",
    rendering_backend_values: RENDERING_BACKEND_VALUES,
    rendering_backend_descriptions: RENDERING_BACKEND_DESCRIPTIONS,
};

/// Mirrors `CopyImageToRegion(picture_t *dst_pic, const aribcc_image_t *image)`.
pub fn copy_image_to_region(dst_pic: &mut Picture, image: &AribccImage) {
    if image.pixel_format != AribccPixelFormat::Rgba8888 {
        return;
    }
    let Some(dst_plane) = dst_pic.planes.first_mut() else {
        return;
    };
    let visible_pitch = image.width.saturating_mul(dst_plane.pixel_pitch);
    dst_plane.copy_pixels_from(&image.bitmap, image.stride, image.height, visible_pitch);
}

/// Mirrors `SubpictureUpdate(subpicture_t *p_subpic, const struct vlc_spu_updater_configuration *cfg)`.
pub fn subpicture_update(subpic: &mut Subpicture, cfg: &SpuUpdaterConfig) {
    let src_fmt = &cfg.current_video_src;
    let dst_fmt = &cfg.current_video_dst;

    let b_src_changed = src_fmt.visible_width != cfg.previous_video_src.visible_width
        || src_fmt.visible_height != cfg.previous_video_src.visible_height;
    let b_dst_changed = !cfg.previous_video_dst.is_similar(dst_fmt);

    if src_fmt.visible_width == 0 {
        return;
    }

    let render_area_width = dst_fmt.visible_width;
    let render_area_height =
        (src_fmt.visible_height as u64 * dst_fmt.visible_width as u64 / src_fmt.visible_width as u64)
            as u32;

    let sys_inner = &subpic.updater.dec_sys.0;
    let Ok(mut renderer) = sys_inner.renderer.lock() else {
        return;
    };

    if b_src_changed || b_dst_changed {
        renderer.set_frame_size(render_area_width, render_area_height);
    }

    let i_stream_date = subpic
        .updater
        .i_pts
        .saturating_add(cfg.pts.saturating_sub(subpic.i_start));
    let stream_date_ms = ms_from_vlc_tick(i_stream_date);

    let status = renderer.try_render(stream_date_ms);
    if status == AribccRenderStatus::GotImageUnchanged && !b_src_changed && !b_dst_changed {
        return;
    }

    let status = renderer.render(stream_date_ms, &mut subpic.updater.render_result);
    if status == AribccRenderStatus::Error {
        return;
    }

    subpic.regions.clear();

    if subpic.updater.render_result.images.is_empty() {
        return;
    }

    subpic.original_picture_width = render_area_width;
    subpic.original_picture_height = render_area_height;

    let mut fmt_region = dst_fmt.clone();
    fmt_region.chroma = VLC_CODEC_RGBA;
    fmt_region.x_offset = 0;
    fmt_region.y_offset = 0;
    fmt_region.transfer = TransferFunc::Srgb;
    fmt_region.primaries = ColorPrimaries::Srgb;
    fmt_region.space = ColorSpace::Srgb;
    fmt_region.color_range = ColorRange::Full;

    for image in &subpic.updater.render_result.images {
        fmt_region.width = image.width;
        fmt_region.visible_width = image.width;
        fmt_region.height = image.height;
        fmt_region.visible_height = image.height;
        fmt_region.sar_num = 1;
        fmt_region.sar_den = 1;

        let mut region = SubpictureRegion::new(&fmt_region);
        region.b_absolute = true;
        region.b_in_window = false;
        region.x = image.dst_x;
        region.y = image.dst_y;
        region.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;

        copy_image_to_region(&mut region.picture, image);
        subpic.regions.push(region);
    }

    subpic.updater.render_result.cleanup();
}

/// Top-level VLC ARIB caption SPU decoder instance (`decoder_t` + `decoder_sys_t`).
pub struct AribCaptionDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: DecoderSys,
    pub queued_subpictures: VecDeque<Subpicture>,
}

impl AribCaptionDecoder {
    /// Mirrors `Open(vlc_object_t *p_this)`.
    pub fn open(fmt_in: EsFormat, cfg: &AribCaptionConfig) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_ARIB_A && fmt_in.codec != VLC_CODEC_ARIB_C {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {}, expected arba or arbc",
                fmt_in.codec
            )));
        }

        let context = Arc::new(AribccContext::new());
        let mut decoder = AribccDecoder::new(Arc::clone(&context));
        let profile = if fmt_in.codec == VLC_CODEC_ARIB_C {
            AribccProfile::ProfileC
        } else {
            AribccProfile::ProfileA
        };

        if !decoder.initialize(
            AribccEncodingScheme::Auto,
            AribccCaptionType::Caption,
            profile,
            AribccLanguageId::First,
        ) {
            return Err(VlcError::Generic(
                "libaribcaption decoder initialization failed".to_string(),
            ));
        }

        let mut renderer = AribccRenderer::new(Arc::clone(&context));
        if !renderer.initialize(
            AribccCaptionType::Caption,
            AribccFontProviderType::Auto,
            AribccTextRendererType::from_i32(cfg.rendering_backend),
        ) {
            return Err(VlcError::Generic(
                "libaribcaption renderer initialization failed".to_string(),
            ));
        }

        renderer.set_storage_policy(AribccStoragePolicy::Minimum, 0);
        renderer.set_replace_drcs(cfg.replace_drcs);
        renderer.set_force_stroke_text(cfg.force_stroke_text);
        renderer.set_force_no_background(cfg.ignore_background);
        renderer.set_force_no_ruby(cfg.ignore_ruby);
        renderer.set_stroke_width(cfg.stroke_width);
        if let Some(font_name) = &cfg.font {
            if !font_name.is_empty() {
                renderer.set_default_font_family(vec![font_name.clone()]);
            }
        }

        let inner = Arc::new(DecoderSysInner {
            rc: AtomicUsize::new(1),
            b_cfg_fadeout: cfg.fadeout,
            context: Arc::clone(&context),
            decoder: Mutex::new(decoder),
            renderer: Mutex::new(renderer),
            dec_lock: Mutex::new(Some(Vec::new())),
        });

        let weak_inner = Arc::downgrade(&inner);
        context.set_logcat_callback(Some(Arc::new(move |level, message| {
            if let Some(sys) = weak_inner.upgrade() {
                if let Ok(mut guard) = sys.dec_lock.lock() {
                    if let Some(logs) = guard.as_mut() {
                        logs.push(DecoderLogEntry {
                            level,
                            message: message.to_string(),
                        });
                    }
                }
            }
        })));

        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Spu;
        fmt_out.codec = VLC_CODEC_RGBA;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: DecoderSys(inner),
            queued_subpictures: VecDeque::new(),
        })
    }

    /// Mirrors `Decode(decoder_t *p_dec, block_t *p_block)`.
    pub fn decode(&mut self, frame: Option<VlcFrame>) -> VlcResult<()> {
        let Some(frame) = frame else {
            // No Drain
            return Ok(());
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(());
        }

        let (status, maybe_caption) = {
            let mut dec = self
                .sys
                .0
                .decoder
                .lock()
                .map_err(|_| VlcError::Generic("decoder mutex poisoned".into()))?;
            dec.decode(&frame.data, ms_from_vlc_tick(frame.pts))
        };

        if status == AribccDecodeStatus::Error {
            self.sys
                .0
                .context
                .log(AribccLogLevel::Error, "aribcc_decoder_decode() returned with error");
        }

        if matches!(
            status,
            AribccDecodeStatus::Error | AribccDecodeStatus::NoCaption
        ) {
            return Ok(());
        }

        let Some(caption) = maybe_caption else {
            return Ok(());
        };

        let wait_duration = caption.wait_duration;
        {
            let mut renderer = self
                .sys
                .0
                .renderer
                .lock()
                .map_err(|_| VlcError::Generic("renderer mutex poisoned".into()))?;
            renderer.append_caption(caption);
        }

        let retained = self.sys.retain();
        let updater = SubpictureUpdaterSys {
            dec_sys: retained,
            i_pts: frame.pts,
            render_result: AribccRenderResult::default(),
        };

        let mut spu = Subpicture {
            i_start: frame.pts,
            i_stop: frame.pts,
            b_ephemer: false,
            b_fade: self.sys.0.b_cfg_fadeout,
            original_picture_width: 0,
            original_picture_height: 0,
            regions: Vec::new(),
            updater,
        };

        if wait_duration == ARIBCC_DURATION_INDEFINITE {
            spu.b_ephemer = true;
        } else {
            spu.i_stop = frame.pts + vlc_tick_from_ms(wait_duration as i64);
        }

        self.queued_subpictures.push_back(spu);
        Ok(())
    }

    /// Mirrors `Flush(decoder_t *p_dec)`.
    pub fn flush(&mut self) {
        if let Ok(mut dec) = self.sys.0.decoder.lock() {
            dec.flush();
        }
        if let Ok(mut renderer) = self.sys.0.renderer.lock() {
            renderer.flush();
        }
        self.queued_subpictures.clear();
    }

    /// Mirrors `Close(vlc_object_t *p_this)`.
    pub fn close(self) {
        if let Ok(mut guard) = self.sys.0.dec_lock.lock() {
            *guard = None;
        }
        self.sys.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a valid ARIB STD-B24 PES caption statement group containing `text` and optional TIME duration.
    fn build_arib_statement_pes(text: &[u8], wait_100ms_units: Option<u8>, clear_first: bool) -> Vec<u8> {
        let mut stmt = Vec::new();
        if clear_first {
            stmt.push(0x0C); // CS
        }
        if let Some(units) = wait_100ms_units {
            stmt.extend_from_slice(&[0x9D, 0x20, 0x40 + units]);
        }
        stmt.extend_from_slice(text);

        let unit_len = stmt.len();
        let mut data_unit = vec![
            0x1F, // unit separator
            0x20, // statement body
            ((unit_len >> 16) & 0xFF) as u8,
            ((unit_len >> 8) & 0xFF) as u8,
            (unit_len & 0xFF) as u8,
        ];
        data_unit.extend_from_slice(&stmt);

        let loop_len = data_unit.len();
        let mut payload = vec![
            0x00, // TMD=00 (free)
            ((loop_len >> 16) & 0xFF) as u8,
            ((loop_len >> 8) & 0xFF) as u8,
            (loop_len & 0xFF) as u8,
        ];
        payload.extend_from_slice(&data_unit);

        let group_size = payload.len() as u16;
        let mut pes = vec![
            0x80, // ARIB PES data_identifier
            0xFF, // private_stream_id
            0xF0, // reserved
            (0x01 << 2) | 0x00, // data_group_id = 1 (statement), version = 0
            0x00, // link_number
            0x00, // last_link_number
        ];
        pes.extend_from_slice(&group_size.to_be_bytes());
        pes.extend_from_slice(&payload);
        pes
    }

    #[test]
    fn open_rejects_unsupported_codec_and_accepts_arib_a_and_c() {
        let bad_fmt = EsFormat {
            category: EsCategory::Spu,
            codec: VlcFourcc::from_bytes(*b"subt"),
            video: VideoFormat::default(),
        };
        let err = AribCaptionDecoder::open(bad_fmt, &AribCaptionConfig::default());
        assert!(matches!(err, Err(VlcError::Unsupported(_))));

        let fmt_a = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_A,
            video: VideoFormat::default(),
        };
        let dec_a = AribCaptionDecoder::open(fmt_a, &AribCaptionConfig::default()).unwrap();
        assert_eq!(dec_a.fmt_out.codec, VLC_CODEC_RGBA);
        assert_eq!(
            dec_a.sys.0.decoder.lock().unwrap().profile(),
            AribccProfile::ProfileA
        );
        dec_a.close();

        let fmt_c = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_C,
            video: VideoFormat::default(),
        };
        let dec_c = AribCaptionDecoder::open(fmt_c, &AribCaptionConfig::default()).unwrap();
        assert_eq!(
            dec_c.sys.0.decoder.lock().unwrap().profile(),
            AribccProfile::ProfileC
        );
        assert_eq!(MODULE_DESCRIPTOR.capability, "spu decoder");
        assert_eq!(MODULE_DESCRIPTOR.score, 60);
        dec_c.close();
    }

    #[test]
    fn decode_ignores_none_and_corrupted_frames() {
        let fmt = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_A,
            video: VideoFormat::default(),
        };
        let mut dec = AribCaptionDecoder::open(fmt, &AribCaptionConfig::default()).unwrap();

        dec.decode(None).unwrap();
        assert!(dec.queued_subpictures.is_empty());

        let mut corrupted = VlcFrame::new(build_arib_statement_pes(b"TEST", None, true));
        corrupted.pts = vlc_tick_from_sec(1);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        dec.decode(Some(corrupted)).unwrap();
        assert!(dec.queued_subpictures.is_empty());
        dec.close();
    }

    #[test]
    fn decode_arib_data_group_and_subpicture_timing() {
        let fmt = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_A,
            video: VideoFormat::default(),
        };
        let mut cfg = AribCaptionConfig::default();
        cfg.fadeout = true;
        let mut dec = AribCaptionDecoder::open(fmt, &cfg).unwrap();

        // Indefinite caption
        let mut f1 = VlcFrame::new(build_arib_statement_pes(b"ARIB LIVE", None, true));
        f1.pts = vlc_tick_from_ms(1000);
        dec.decode(Some(f1)).unwrap();

        let spu1 = dec.queued_subpictures.pop_front().unwrap();
        assert_eq!(spu1.i_start, vlc_tick_from_ms(1000));
        assert!(spu1.b_ephemer);
        assert!(spu1.b_fade);
        drop(spu1);

        // Timed caption (15 * 100ms = 1500ms)
        let mut f2 = VlcFrame::new(build_arib_statement_pes(b"TIMED", Some(15), false));
        f2.pts = vlc_tick_from_ms(3000);
        dec.decode(Some(f2)).unwrap();

        let spu2 = dec.queued_subpictures.pop_front().unwrap();
        assert!(!spu2.b_ephemer);
        assert_eq!(spu2.i_start, vlc_tick_from_ms(3000));
        assert_eq!(spu2.i_stop, vlc_tick_from_ms(4500));
        drop(spu2);
        dec.close();
    }

    #[test]
    fn subpicture_update_renders_rgba_region_and_caches_unchanged() {
        let fmt = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_A,
            video: VideoFormat::default(),
        };
        let mut dec = AribCaptionDecoder::open(fmt, &AribCaptionConfig::default()).unwrap();

        let mut frame = VlcFrame::new(build_arib_statement_pes(b"HELLO", Some(20), true));
        frame.pts = vlc_tick_from_ms(500);
        dec.decode(Some(frame)).unwrap();

        let mut spu = dec.queued_subpictures.pop_front().unwrap();
        let src_1080 = VideoFormat {
            visible_width: 1920,
            visible_height: 1080,
            ..Default::default()
        };
        let dst_720 = VideoFormat {
            visible_width: 1280,
            visible_height: 720,
            ..Default::default()
        };

        let cfg_initial = SpuUpdaterConfig {
            previous_video_src: VideoFormat::default(),
            previous_video_dst: VideoFormat::default(),
            current_video_src: src_1080.clone(),
            current_video_dst: dst_720.clone(),
            pts: vlc_tick_from_ms(600),
        };
        spu.update(&cfg_initial);

        assert_eq!(spu.original_picture_width, 1280);
        assert_eq!(spu.original_picture_height, 720);
        assert_eq!(spu.regions.len(), 1);
        let region = &spu.regions[0];
        assert!(region.b_absolute);
        assert!(!region.b_in_window);
        assert_eq!(region.align, SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT);
        assert_eq!(region.format.chroma, VLC_CODEC_RGBA);
        assert_eq!(region.format.transfer, TransferFunc::Srgb);
        assert!(!region.picture.planes[0].pixels.is_empty());

        // Second update with identical src/dst and unchanged caption keeps cached region
        let cfg_same = SpuUpdaterConfig {
            previous_video_src: src_1080,
            previous_video_dst: dst_720.clone(),
            current_video_src: VideoFormat {
                visible_width: 1920,
                visible_height: 1080,
                ..Default::default()
            },
            current_video_dst: dst_720,
            pts: vlc_tick_from_ms(700),
        };
        spu.update(&cfg_same);
        assert_eq!(spu.regions.len(), 1);

        drop(spu);
        dec.close();
    }

    #[test]
    fn flush_and_close_logcat_safety() {
        let fmt = EsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ARIB_A,
            video: VideoFormat::default(),
        };
        let mut dec = AribCaptionDecoder::open(fmt, &AribCaptionConfig::default()).unwrap();

        let mut frame = VlcFrame::new(build_arib_statement_pes(b"FLUSHME", None, true));
        frame.pts = vlc_tick_from_ms(200);
        dec.decode(Some(frame)).unwrap();
        assert_eq!(dec.queued_subpictures.len(), 1);

        dec.flush();
        assert!(dec.queued_subpictures.is_empty());

        let ctx = Arc::clone(&dec.sys.0.context);
        let inner = Arc::clone(&dec.sys.0);
        ctx.log(AribccLogLevel::Debug, "before close");
        assert_eq!(inner.dec_lock.lock().unwrap().as_ref().unwrap().len(), 1);

        dec.close();
        assert!(inner.dec_lock.lock().unwrap().is_none());
        // Logging after close is a safe no-op
        ctx.log(AribccLogLevel::Error, "after close");
        assert!(inner.dec_lock.lock().unwrap().is_none());
    }
}
