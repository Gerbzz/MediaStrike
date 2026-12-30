//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/substtml.c` (TTML subtitles decoder).
//!
//! Upstream source: `modules/codec/ttml/substtml.c`
//! Copyright (C) 2015-2017 VLC authors and VideoLAN
//! Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>,
//!          Sushma Reddy <sushma.reddy@research.iiit.ac.in>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Default horizontal TTML cell resolution (`TTML_DEFAULT_CELL_RESOLUTION_H`).
pub const TTML_DEFAULT_CELL_RESOLUTION_H: u32 = 32;
/// Default vertical TTML cell resolution (`TTML_DEFAULT_CELL_RESOLUTION_V`).
pub const TTML_DEFAULT_CELL_RESOLUTION_V: u32 = 15;
/// Ratio converting line height to font height (`TTML_LINE_TO_HEIGHT_RATIO`).
pub const TTML_LINE_TO_HEIGHT_RATIO: f32 = 1.06;
/// Default TTML frame rate for frame-based time expressions (`TT_FRAME_RATE`).
pub const TT_FRAME_RATE: u32 = 30;

/// Primary TTML XML namespace (`TT_NS`).
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
/// TTML parameter XML namespace (`TT_NS_PARAMETER`).
pub const TT_NS_PARAMETER: &str = "http://www.w3.org/ns/ttml#parameter";
/// TTML styling XML namespace (`TT_NS_STYLING`).
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";
/// TTML metadata XML namespace (`TT_NS_METADATA`).
pub const TT_NS_METADATA: &str = "http://www.w3.org/ns/ttml#metadata";
/// Standard XML namespace (`TT_NS_XML`).
pub const TT_NS_XML: &str = "http://www.w3.org/XML/1998/namespace";
/// SMPTE-TT extension XML namespace (`TT_NS_SMPTE_TT_EXT`).
pub const TT_NS_SMPTE_TT_EXT: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";

/// TTML elementary stream codec FourCC (`VLC_CODEC_TTML`).
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
/// TTML-in-PES (EN 303 560) codec FourCC (`VLC_CODEC_TTML_TS`).
pub const VLC_CODEC_TTML_TS: VlcFourcc = VlcFourcc::from_bytes(*b"ttm2");
/// PNG codec FourCC (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// RGBA chroma FourCC (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Corrupted block flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Subpicture alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: u32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Subpicture updater region flags (`substext_updater_region_flags_e`).
pub const UPDT_REGION_ORIGIN_X_IS_RATIO: u32 = 1 << 0;
pub const UPDT_REGION_ORIGIN_Y_IS_RATIO: u32 = 1 << 1;
pub const UPDT_REGION_EXTENT_X_IS_RATIO: u32 = 1 << 2;
pub const UPDT_REGION_EXTENT_Y_IS_RATIO: u32 = 1 << 3;
pub const UPDT_REGION_IGNORE_BACKGROUND: u32 = 1 << 4;
pub const UPDT_REGION_USES_GRID_COORDINATES: u32 = 1 << 5;
pub const UPDT_REGION_USES_16_9_GRID: u32 = 1 << 6;
pub const UPDT_REGION_FIXED_DONE: u32 = 1 << 31;

/// TTML image updater region flags (`ttml_image_updater_region_flags_e`).
pub const ORIGIN_X_IS_RATIO: u32 = UPDT_REGION_ORIGIN_X_IS_RATIO;
pub const ORIGIN_Y_IS_RATIO: u32 = UPDT_REGION_ORIGIN_Y_IS_RATIO;
pub const EXTENT_X_IS_RATIO: u32 = UPDT_REGION_EXTENT_X_IS_RATIO;
pub const EXTENT_Y_IS_RATIO: u32 = UPDT_REGION_EXTENT_Y_IS_RATIO;

/// Text style alpha constants (`STYLE_ALPHA_*`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Text style feature flags (`STYLE_HAS_*`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u16 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;
pub const STYLE_HAS_WRAP_INFO: u16 = 1 << 9;
pub const STYLE_HAS_BLENDING_MODE: u16 = 1 << 10;

/// Text style formatting flags (`STYLE_*`).
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;
pub const STYLE_SHADOW: u16 = 1 << 3;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_STRIKEOUT: u16 = 1 << 6;

/// Unicode BIDI direction bitflags.
pub const UNICODE_BIDI_LTR: u32 = 0;
pub const UNICODE_BIDI_RTL: u32 = 1;
pub const UNICODE_BIDI_EMBEDDED: u32 = 2;
pub const UNICODE_BIDI_OVERRIDE: u32 = 4;

/// EN 303 560 PES payload segment types.
pub const TTML_UNCOMPRESSED_DOCUMENT: u8 = 0x01;
pub const TTML_GZIP_COMPRESSED_DOCUMENT: u8 = 0x02;

/// Unit of a TTML length expression.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TtmlUnit {
    #[default]
    Unknown = 0,
    Percent,
    Cell,
    Pixels,
}

/// Parsed TTML length value (`ttml_length_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TtmlLength {
    pub value: f32,
    pub unit: TtmlUnit,
}

/// TTML `tts:display` value.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TtmlDisplay {
    #[default]
    Unknown = 0,
    Auto,
    None,
}

/// Line wrapping mode (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StyleWrapInfo {
    #[default]
    Default = 0,
    Char,
    None,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StyleBlendingMode {
    #[default]
    Default = 0,
    Transparent,
}

/// Text formatting style (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub spacing: i32,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub outline_width: i32,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub shadow_width: i32,
    pub background_color: u32,
    pub background_alpha: u8,
    pub wrapinfo: StyleWrapInfo,
    pub blending_mode: StyleBlendingMode,
}

impl TextStyle {
    /// Creates an empty style (`text_style_Create(STYLE_NO_DEFAULTS)`).
    pub fn new_no_defaults() -> Self {
        Self::default()
    }

    /// Merges `src` into `self` (`text_style_Merge`).
    pub fn merge(&mut self, src: &Self, override_existing: bool) {
        if src.fontname.is_some() && (override_existing || self.fontname.is_none()) {
            self.fontname = src.fontname.clone();
        }
        if src.monofontname.is_some() && (override_existing || self.monofontname.is_none()) {
            self.monofontname = src.monofontname.clone();
        }
        if src.font_relsize != 0.0 && (override_existing || self.font_relsize == 0.0) {
            self.font_relsize = src.font_relsize;
        }
        if src.font_size != 0 && (override_existing || self.font_size == 0) {
            self.font_size = src.font_size;
        }
        if (src.features & STYLE_HAS_FONT_COLOR) != 0
            && (override_existing || (self.features & STYLE_HAS_FONT_COLOR) == 0)
        {
            self.font_color = src.font_color;
            self.features |= STYLE_HAS_FONT_COLOR;
        }
        if (src.features & STYLE_HAS_FONT_ALPHA) != 0
            && (override_existing || (self.features & STYLE_HAS_FONT_ALPHA) == 0)
        {
            self.font_alpha = src.font_alpha;
            self.features |= STYLE_HAS_FONT_ALPHA;
        }
        if (src.features & STYLE_HAS_BACKGROUND_COLOR) != 0
            && (override_existing || (self.features & STYLE_HAS_BACKGROUND_COLOR) == 0)
        {
            self.background_color = src.background_color;
            self.features |= STYLE_HAS_BACKGROUND_COLOR;
        }
        if (src.features & STYLE_HAS_BACKGROUND_ALPHA) != 0
            && (override_existing || (self.features & STYLE_HAS_BACKGROUND_ALPHA) == 0)
        {
            self.background_alpha = src.background_alpha;
            self.features |= STYLE_HAS_BACKGROUND_ALPHA;
        }
        if (src.features & STYLE_HAS_OUTLINE_COLOR) != 0
            && (override_existing || (self.features & STYLE_HAS_OUTLINE_COLOR) == 0)
        {
            self.outline_color = src.outline_color;
            self.features |= STYLE_HAS_OUTLINE_COLOR;
        }
        if (src.features & STYLE_HAS_OUTLINE_ALPHA) != 0
            && (override_existing || (self.features & STYLE_HAS_OUTLINE_ALPHA) == 0)
        {
            self.outline_alpha = src.outline_alpha;
            self.features |= STYLE_HAS_OUTLINE_ALPHA;
        }
        if src.outline_width != 0 && (override_existing || self.outline_width == 0) {
            self.outline_width = src.outline_width;
        }
        if (src.features & STYLE_HAS_FLAGS) != 0 {
            if override_existing {
                self.style_flags = src.style_flags;
            } else {
                self.style_flags |= src.style_flags;
            }
            self.features |= STYLE_HAS_FLAGS;
        }
    }
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }
}

/// 2D floating-point coordinate/size pair.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Coord2D {
    pub x: f32,
    pub y: f32,
}

/// Subtitle region descriptor (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubstextUpdaterRegion {
    pub origin: Coord2D,
    pub extent: Coord2D,
    pub flags: u32,
    pub align: u32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: u32,
    pub region_style: Option<TextStyle>,
    pub segments: Vec<TextSegment>,
}

impl Default for SubstextUpdaterRegion {
    fn default() -> Self {
        Self {
            origin: Coord2D::default(),
            extent: Coord2D::default(),
            flags: 0,
            align: SUBPICTURE_ALIGN_BOTTOM,
            absolute: false,
            in_window: false,
            inner_align: 0,
            region_style: None,
            segments: Vec::new(),
        }
    }
}

/// Decoded video format dimensions for image subpictures (`video_format_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Decoded picture payload (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPicture {
    pub format: VideoFormat,
    pub encoded_png: Vec<u8>,
}

/// SMPTE-TT bitmap region (`ttml_image_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtmlImageUpdaterRegion {
    pub origin: Coord2D,
    pub extent: Coord2D,
    pub flags: u32,
    pub picture: DecodedPicture,
}

/// Combined TTML style state (`ttml_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtmlStyle {
    pub font_style: Option<TextStyle>,
    pub font_size: TtmlLength,
    pub extent_h: TtmlLength,
    pub extent_v: TtmlLength,
    pub origin_h: TtmlLength,
    pub origin_v: TtmlLength,
    pub text_align: u32,
    pub text_align_set: bool,
    pub direction: u32,
    pub direction_set: bool,
    pub preserve_space: bool,
    pub display: TtmlDisplay,
}

impl Default for TtmlStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl TtmlStyle {
    /// Creates a new `TtmlStyle` with default 1c font size (`ttml_style_New`).
    pub fn new() -> Self {
        Self {
            font_style: Some(TextStyle::new_no_defaults()),
            font_size: TtmlLength {
                value: 1.0,
                unit: TtmlUnit::Cell,
            },
            extent_h: TtmlLength::default(),
            extent_v: TtmlLength::default(),
            origin_h: TtmlLength::default(),
            origin_v: TtmlLength::default(),
            text_align: 0,
            text_align_set: false,
            direction: 0,
            direction_set: false,
            preserve_space: false,
            display: TtmlDisplay::Unknown,
        }
    }

    /// Merges `src` into `self` (`ttml_style_Merge`).
    pub fn merge_from(&mut self, src: &Self) {
        if let Some(src_font) = &src.font_style {
            match &mut self.font_style {
                Some(dst_font) => dst_font.merge(src_font, true),
                None => self.font_style = Some(src_font.clone()),
            }
        }
        if src.direction_set {
            self.direction_set = true;
            self.direction = src.direction;
        }
        if src.display != TtmlDisplay::Unknown {
            self.display = src.display;
        }
    }
}

/// Active TTML region state during rendering (`ttml_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtmlRegion {
    pub updt: SubstextUpdaterRegion,
    pub bgbitmap: Vec<u8>,
}

impl TtmlRegion {
    /// Creates a root or named TTML region (`ttml_region_New`).
    pub fn new(is_root: bool) -> Self {
        let mut updt = SubstextUpdaterRegion {
            align: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
            ..SubstextUpdaterRegion::default()
        };
        if is_root {
            updt.inner_align = SUBPICTURE_ALIGN_BOTTOM;
            updt.extent.x = 1.0;
            updt.extent.y = 1.0;
            updt.flags = UPDT_REGION_EXTENT_X_IS_RATIO | UPDT_REGION_EXTENT_Y_IS_RATIO;
        } else {
            updt.inner_align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;
        }
        Self {
            updt,
            bgbitmap: Vec::new(),
        }
    }
}

/// TTML time instant (`tt_time_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtmlTime {
    pub base: VlcTick,
    pub frames: u32,
}

impl Default for TtmlTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl TtmlTime {
    pub const fn invalid() -> Self {
        Self {
            base: -1,
            frames: 0,
        }
    }

    pub const fn from_tick(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    pub const fn convert(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base + ((self.frames as i64) * CLOCK_FREQ) / (TT_FRAME_RATE as i64)
        }
    }

    pub fn add(mut self, other: Self) -> Self {
        self.base += other.base;
        self.frames += other.frames;
        self.base += ((self.frames / TT_FRAME_RATE) as i64) * CLOCK_FREQ;
        self.frames %= TT_FRAME_RATE;
        self
    }

    pub fn sub(mut self, other: Self) -> Self {
        if other.frames > self.frames {
            let diff = 1 + (other.frames - self.frames) / TT_FRAME_RATE;
            self.base -= vlc_tick_from_sec(diff as i64);
            self.frames += diff * TT_FRAME_RATE;
        }
        self.frames -= other.frames;
        self.base -= other.base;
        self
    }
}

impl Ord for TtmlTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.convert().cmp(&other.convert())
    }
}

impl PartialOrd for TtmlTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// TTML container timing mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TtmlTimingsType {
    #[default]
    Unspec = 0,
    Parallel,
    Sequential,
}

/// Resolved temporal extent of a TTML node (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TtmlTimings {
    pub kind: TtmlTimingsType,
    pub begin: TtmlTime,
    pub end: TtmlTime,
    pub dur: TtmlTime,
}

impl TtmlTimings {
    /// Returns true if `time` falls inside `[begin, end)` (`tt_timings_Contains`).
    pub fn contains(&self, time: &TtmlTime) -> bool {
        if self.begin.is_valid() && time < &self.begin {
            return false;
        }
        if self.end.is_valid() && time >= &self.end {
            return false;
        }
        true
    }
}

/// Registered XML namespace prefix table (`tt_namespaces_t`).
#[derive(Debug, Clone, Default)]
pub struct TtmlNamespaces {
    entries: Vec<(String, String)>,
}

impl TtmlNamespaces {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, prefix: &str, uri: &str) {
        if let Some(existing) = self.entries.iter_mut().find(|(p, _)| p == prefix) {
            existing.1 = uri.to_string();
        } else {
            self.entries.push((prefix.to_string(), uri.to_string()));
        }
    }

    /// Resolves the namespace URI for a qualified attribute/element name or prefix (`tt_namespaces_GetURI`).
    pub fn get_uri<'a>(&'a self, qname: &str) -> Option<&'a str> {
        if let Some((prefix, _)) = qname.split_once(':') {
            if prefix == "xml" {
                return Some(TT_NS_XML);
            }
            self.entries
                .iter()
                .rev()
                .find(|(p, _)| p == prefix)
                .map(|(_, u)| u.as_str())
        } else {
            self.entries
                .iter()
                .rev()
                .find(|(p, _)| p.is_empty())
                .map(|(_, u)| u.as_str())
                .or(Some(TT_NS))
        }
    }
}

/// Child of a `TtmlNode`.
#[derive(Debug, Clone, PartialEq)]
pub enum TtmlChild {
    Element(TtmlNode),
    Text(String),
}

/// Parsed TTML XML element node (`tt_node_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TtmlNode {
    pub name: String,
    pub namespace: Option<String>,
    pub attrs: Vec<(String, String)>,
    pub timings: TtmlTimings,
    pub children: Vec<TtmlChild>,
}

impl TtmlNode {
    /// Matches local name and optional namespace (`tt_node_Match`).
    pub fn matches(&self, local_name: &str, namespace: Option<&str>) -> bool {
        if tt_local_name(&self.name) != local_name {
            return false;
        }
        match namespace {
            Some(ns) => self.namespace.as_deref().unwrap_or(TT_NS) == ns,
            None => true,
        }
    }

    /// Looks up an attribute by local name and optional namespace (`tt_node_GetAttribute`).
    pub fn get_attribute<'a>(
        &'a self,
        nss: &TtmlNamespaces,
        attr_name: &str,
        namespace: Option<&str>,
    ) -> Option<&'a str> {
        for (k, v) in &self.attrs {
            if tt_local_name(k) != attr_name {
                continue;
            }
            if let Some(expected_ns) = namespace {
                if nss.get_uri(k) == Some(expected_ns) {
                    return Some(v.as_str());
                }
            } else {
                return Some(v.as_str());
            }
        }
        None
    }
}

/// TTML rendering context (`ttml_context_t`).
#[derive(Debug, Clone)]
pub struct TtmlContext<'a> {
    pub root_node: &'a TtmlNode,
    pub regions: HashMap<String, TtmlRegion>,
    pub region_order: Vec<String>,
    pub root_extent_h: TtmlLength,
    pub root_extent_v: TtmlLength,
    pub cell_resolution_h: u32,
    pub cell_resolution_v: u32,
}

/// EN 303 560 TTML-in-PES stream reassembly state (`struct ttml_in_pes_ctx`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtmlInPesCtx {
    pub offset: VlcTick,
    pub prev_block_time: VlcTick,
    pub prev_segment_start_time: VlcTick,
}

impl Default for TtmlInPesCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl TtmlInPesCtx {
    pub fn new() -> Self {
        Self {
            offset: 0,
            prev_block_time: -1,
            prev_segment_start_time: -1,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// Decoded subpicture payload produced by the TTML decoder.
#[derive(Debug, Clone, PartialEq)]
pub enum TtmlSubpictureKind {
    Text {
        regions: Vec<SubstextUpdaterRegion>,
        margin_ratio: f32,
        default_inner_align: u32,
    },
    Bitmap {
        regions: Vec<TtmlImageUpdaterRegion>,
    },
}

/// Subpicture produced for a resolved TTML timing slice (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtmlSubpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub kind: TtmlSubpictureKind,
}

/// TTML subtitle decoder (`decoder_t` + `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct TtmlDecoder {
    pub codec: VlcFourcc,
    pub align: u32,
    pub pes: TtmlInPesCtx,
    pub decoded_spus: Vec<TtmlSubpicture>,
}

impl TtmlDecoder {
    /// Probes and opens the TTML decoder (`tt_OpenDecoder`).
    pub fn open(codec: VlcFourcc, ttml_align: u32) -> VlcResult<Self> {
        if codec != VLC_CODEC_TTML && codec != VLC_CODEC_TTML_TS {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {codec} for TTML decoder"
            )));
        }
        Ok(Self {
            codec,
            align: ttml_align,
            pes: TtmlInPesCtx::new(),
            decoded_spus: Vec::new(),
        })
    }

    /// Returns true when input is EN 303 560 TTML-in-PES (`TTML_in_PES`).
    pub fn is_in_pes(&self) -> bool {
        self.codec == VLC_CODEC_TTML_TS
    }

    /// Flushes decoder state between seeks (`Flush`).
    pub fn flush(&mut self) {
        self.pes.reset();
        self.decoded_spus.clear();
    }

    /// Decodes a single frame/block, dispatching raw TTML or PES encapsulation (`DecodeBlock` / `DecodePESBlock`).
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Vec<TtmlSubpicture>> {
        let Some(frame) = block else {
            return Ok(Vec::new());
        };
        let prev_len = self.decoded_spus.len();
        if self.is_in_pes() {
            self.parse_pes_encap(frame)?;
        } else {
            self.parse_block(frame)?;
        }
        Ok(self.decoded_spus[prev_len..].to_vec())
    }

    /// Parses and queues subpictures for one TTML XML block (`ParseBlock`).
    pub fn parse_block(&mut self, block: &VlcFrame) -> VlcResult<()> {
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(());
        }
        if block.pts == VLC_TICK_INVALID {
            return Ok(());
        }

        let mut namespaces = TtmlNamespaces::new();
        let Some(mut root_node) = parse_ttml(&mut namespaces, &block.data) else {
            return Ok(());
        };

        let temporal_extent = TtmlTimings {
            kind: TtmlTimingsType::Parallel,
            begin: TtmlTime::from_tick(0),
            end: TtmlTime::invalid(),
            dur: TtmlTime::invalid(),
        };
        let timings = resolve_timings(&mut root_node, &temporal_extent);

        let mut block_start_time = block.dts - self.pes.offset;
        if self.is_in_pes() && block_start_time < self.pes.prev_segment_start_time {
            block_start_time = self.pes.prev_segment_start_time;
        }

        for pair in timings.windows(2) {
            let t0 = pair[0];
            let t1 = pair[1];
            let t0_tick = t0.convert();

            if t0_tick + VLC_TICK_0 < block_start_time {
                continue;
            }
            if !self.is_in_pes() && t0_tick + VLC_TICK_0 > block_start_time + block.length {
                break;
            }
            if self.is_in_pes() && self.pes.prev_segment_start_time < t0_tick {
                self.pes.prev_segment_start_time = t0_tick;
            }

            let regions = generate_regions(&namespaces, &root_node, t0);
            if regions.is_empty() {
                continue;
            }

            let start = self.pes.offset + VLC_TICK_0 + t0_tick;
            let stop = self.pes.offset + VLC_TICK_0 + t1.convert() - 1;

            let is_bitmap = !regions[0].bgbitmap.is_empty() && regions[0].updt.segments.is_empty();
            let kind = if is_bitmap {
                TtmlSubpictureKind::Bitmap {
                    regions: ttml_regions_to_spu_bitmap_regions(&regions),
                }
            } else {
                let (text_regions, default_inner_align) =
                    ttml_regions_to_spu_text_regions(self.align, regions);
                TtmlSubpictureKind::Text {
                    regions: text_regions,
                    margin_ratio: 0.0,
                    default_inner_align,
                }
            };

            self.decoded_spus.push(TtmlSubpicture {
                start,
                stop,
                ephemer: true,
                kind,
            });
        }

        Ok(())
    }

    /// Parses EN 303 560 PES-encapsulated TTML payload (`ParsePESEncap`).
    fn parse_pes_encap(&mut self, block: &VlcFrame) -> VlcResult<()> {
        if block.data.len() < 7 {
            return Err(VlcError::Generic("PES TTML payload shorter than 7 bytes".into()));
        }
        if block.dts == self.pes.prev_block_time {
            return Ok(());
        }

        let d = &block.data;
        let dw = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as i64;
        let w = u16::from_be_bytes([d[4], d[5]]) as i64;
        let segment_base = ((dw << 16) | w) * 100;
        let num_segments = d[6];

        let mut remaining = &d[7..];
        self.pes.offset = (block.dts - VLC_TICK_0) - segment_base;

        for _ in 0..num_segments {
            if remaining.len() < 3 {
                break;
            }
            let seg_type = remaining[0];
            let seg_size = u16::from_be_bytes([remaining[1], remaining[2]]) as usize;
            if seg_size > remaining.len() - 3 {
                break;
            }
            let payload = &remaining[3..3 + seg_size];
            if seg_type == TTML_UNCOMPRESSED_DOCUMENT {
                let seg_frame = VlcFrame {
                    data: payload.to_vec(),
                    pts: block.pts,
                    dts: block.dts,
                    length: block.length,
                    flags: block.flags,
                    nb_samples: block.nb_samples,
                };
                self.parse_block(&seg_frame)?;
            }
            // Note: TTML_GZIP_COMPRESSED_DOCUMENT (0x02) requires external inflate stream filter.
            remaining = &remaining[3 + seg_size..];
        }

        self.pes.prev_block_time = block.dts;
        Ok(())
    }
}

/// Returns the local name portion after `:` in an XML qualified name (`tt_LocalName`).
pub fn tt_local_name(qname: &str) -> &str {
    match qname.find(':') {
        Some(idx) => &qname[idx + 1..],
        None => qname,
    }
}

/// Parses a TTML length string such as `"10%"`, `"2c"`, `"1.5r"`, or `"24px"` (`ttml_read_length`).
pub fn ttml_read_length(s: &str) -> TtmlLength {
    let trimmed = s.trim_start();
    let (val, rest) = parse_c_float_prefix(trimmed);
    let unit = if rest.starts_with('c') || rest.starts_with('r') {
        TtmlUnit::Cell
    } else if rest.starts_with('%') {
        TtmlUnit::Percent
    } else if rest.starts_with("px") {
        TtmlUnit::Pixels
    } else {
        TtmlUnit::Unknown
    };
    TtmlLength { value: val, unit }
}

/// Rebases percent or cell length against a reference extent (`ttml_rebase_length`).
pub fn ttml_rebase_length(
    cell_resolution: u32,
    mut value: TtmlLength,
    reference: TtmlLength,
) -> TtmlLength {
    if value.unit == TtmlUnit::Percent {
        value.value *= reference.value / 100.0;
        value.unit = reference.unit;
    } else if value.unit == TtmlUnit::Cell {
        value.value *= reference.value / (cell_resolution as f32);
        value.unit = reference.unit;
    }
    value
}

/// Parses two space-separated TTML lengths (`ttml_read_coords`).
pub fn ttml_read_coords(value: &str) -> Option<(TtmlLength, TtmlLength)> {
    let mut parts = value.split(' ').filter(|s| !s.is_empty());
    let first = parts.next().map(ttml_read_length)?;
    let second = parts.next().map(ttml_read_length)?;
    if first.unit != TtmlUnit::Unknown && second.unit != TtmlUnit::Unknown {
        Some((first, second))
    } else {
        None
    }
}

/// Parses an HTML/CSS/TTML color string into `0xAARRGGBB` (`vlc_html_color`).
pub fn vlc_html_color(input: &str) -> Option<u32> {
    let s = input.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u32::from_str_radix(&hex[0..1], 16).ok()?;
                let g = u32::from_str_radix(&hex[1..2], 16).ok()?;
                let b = u32::from_str_radix(&hex[2..3], 16).ok()?;
                Some(0xFF00_0000 | ((r * 17) << 16) | ((g * 17) << 8) | (b * 17))
            }
            4 => {
                let r = u32::from_str_radix(&hex[0..1], 16).ok()?;
                let g = u32::from_str_radix(&hex[1..2], 16).ok()?;
                let b = u32::from_str_radix(&hex[2..3], 16).ok()?;
                let a = u32::from_str_radix(&hex[3..4], 16).ok()?;
                Some(((a * 17) << 24) | ((r * 17) << 16) | ((g * 17) << 8) | (b * 17))
            }
            6 => {
                let rgb = u32::from_str_radix(hex, 16).ok()?;
                Some(0xFF00_0000 | rgb)
            }
            8 => {
                let rgba = u32::from_str_radix(hex, 16).ok()?;
                let rgb = (rgba >> 8) & 0x00FF_FFFF;
                let a = rgba & 0xFF;
                Some((a << 24) | rgb)
            }
            _ => None,
        };
    }

    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let mut nums = inner.split(',').map(|p| p.trim().parse::<u8>().ok());
        let r = nums.next()?? as u32;
        let g = nums.next()?? as u32;
        let b = nums.next()?? as u32;
        if nums.next().is_some() {
            return None;
        }
        return Some(0xFF00_0000 | (r << 16) | (g << 8) | b);
    }
    if let Some(inner) = lower.strip_prefix("rgba(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 4 {
            return None;
        }
        let r = parts[0].parse::<u8>().ok()? as u32;
        let g = parts[1].parse::<u8>().ok()? as u32;
        let b = parts[2].parse::<u8>().ok()? as u32;
        let a = if let Ok(byte_a) = parts[3].parse::<u8>() {
            byte_a as u32
        } else if let Ok(flt_a) = parts[3].parse::<f32>() {
            (flt_a.clamp(0.0, 1.0) * 255.0).round() as u32
        } else {
            return None;
        };
        return Some((a << 24) | (r << 16) | (g << 8) | b);
    }

    match lower.as_str() {
        "transparent" => Some(0x0000_0000),
        "black" => Some(0xFF00_0000),
        "silver" => Some(0xFFC0_C0C0),
        "gray" | "grey" => Some(0xFF80_8080),
        "white" => Some(0xFFFF_FFFF),
        "maroon" => Some(0xFF80_0000),
        "red" => Some(0xFFFF_0000),
        "purple" => Some(0xFF80_0080),
        "fuchsia" | "magenta" => Some(0xFFFF_00FF),
        "green" => Some(0xFF00_8000),
        "lime" => Some(0xFF00_FF00),
        "olive" => Some(0xFF80_8000),
        "yellow" => Some(0xFFFF_FF00),
        "navy" => Some(0xFF00_0080),
        "blue" => Some(0xFF00_00FF),
        "teal" => Some(0xFF00_8080),
        "aqua" | "cyan" => Some(0xFF00_FFFF),
        "orange" => Some(0xFFFF_A500),
        _ => None,
    }
}

/// Applies text-level TTML styling attributes to `TextStyle` (`FillTextStyle`).
pub fn fill_text_style(attr: &str, val: &str, text_style: &mut TextStyle) {
    if attr.eq_ignore_ascii_case("fontFamily") {
        text_style.fontname = Some(val.to_string());
    } else if attr.eq_ignore_ascii_case("opacity") {
        let alpha = parse_c_atoi(val) as u8;
        text_style.background_alpha = alpha;
        text_style.font_alpha = alpha;
        text_style.features |= STYLE_HAS_BACKGROUND_ALPHA | STYLE_HAS_FONT_ALPHA;
    } else if attr.eq_ignore_ascii_case("color") {
        let color = vlc_html_color(val).unwrap_or(0);
        text_style.font_color = color & 0x00FF_FFFF;
        text_style.font_alpha = ((color & 0xFF00_0000) >> 24) as u8;
        text_style.features |= STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA;
    } else if attr.eq_ignore_ascii_case("backgroundColor") {
        let color = vlc_html_color(val).unwrap_or(0);
        text_style.background_color = color & 0x00FF_FFFF;
        text_style.background_alpha = ((color & 0xFF00_0000) >> 24) as u8;
        text_style.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;
        text_style.style_flags |= STYLE_BACKGROUND;
    } else if attr.eq_ignore_ascii_case("fontStyle") {
        if val.eq_ignore_ascii_case("italic") || val.eq_ignore_ascii_case("oblique") {
            text_style.style_flags |= STYLE_ITALIC;
        } else {
            text_style.style_flags &= !STYLE_ITALIC;
        }
        text_style.features |= STYLE_HAS_FLAGS;
    } else if attr.eq_ignore_ascii_case("fontWeight") {
        if val.eq_ignore_ascii_case("bold") {
            text_style.style_flags |= STYLE_BOLD;
        } else {
            text_style.style_flags &= !STYLE_BOLD;
        }
        text_style.features |= STYLE_HAS_FLAGS;
    } else if attr.eq_ignore_ascii_case("textDecoration") {
        if val.eq_ignore_ascii_case("underline") {
            text_style.style_flags |= STYLE_UNDERLINE;
        } else if val.eq_ignore_ascii_case("noUnderline") {
            text_style.style_flags &= !STYLE_UNDERLINE;
        }
        if val.eq_ignore_ascii_case("lineThrough") {
            text_style.style_flags |= STYLE_STRIKEOUT;
        } else if val.eq_ignore_ascii_case("noLineThrough") {
            text_style.style_flags &= !STYLE_STRIKEOUT;
        }
        text_style.features |= STYLE_HAS_FLAGS;
    } else if attr.eq_ignore_ascii_case("textOutline") {
        let mut tokens = val.split(' ').filter(|t| !t.is_empty());
        if let Some(color_tok) = tokens.next() {
            if let Some(color) = vlc_html_color(color_tok) {
                text_style.outline_color = color & 0x00FF_FFFF;
                text_style.outline_alpha = ((color & 0xFF00_0000) >> 24) as u8;
                if let Some(width_tok) = tokens.next() {
                    if let Some(width) = parse_c_strtol_prefix(width_tok) {
                        text_style.outline_width = width;
                    }
                }
            }
        }
    }
}

fn fill_coord(v: TtmlLength, flag: u32, out_val: &mut f32, flags: &mut u32) {
    *out_val = v.value;
    if v.unit == TtmlUnit::Percent {
        *out_val /= 100.0;
        *flags |= flag;
    } else {
        *flags &= !flag;
    }
}

fn fill_updater_coords(
    cell_resolution_h: u32,
    cell_resolution_v: u32,
    h: TtmlLength,
    v: TtmlLength,
    is_origin: bool,
    updt: &mut SubstextUpdaterRegion,
) {
    let base = TtmlLength {
        value: 100.0,
        unit: TtmlUnit::Percent,
    };
    let x = ttml_rebase_length(cell_resolution_h, h, base);
    let y = ttml_rebase_length(cell_resolution_v, v, base);
    if is_origin {
        fill_coord(x, UPDT_REGION_ORIGIN_X_IS_RATIO, &mut updt.origin.x, &mut updt.flags);
        fill_coord(y, UPDT_REGION_ORIGIN_Y_IS_RATIO, &mut updt.origin.y, &mut updt.flags);
        updt.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;
    } else {
        fill_coord(x, UPDT_REGION_EXTENT_X_IS_RATIO, &mut updt.extent.x, &mut updt.flags);
        fill_coord(y, UPDT_REGION_EXTENT_Y_IS_RATIO, &mut updt.extent.y, &mut updt.flags);
    }
}

fn fill_region_style(
    ctx: &TtmlContext<'_>,
    attr: &str,
    namespace: &str,
    val: &str,
    region: &mut TtmlRegion,
) {
    if namespace != TT_NS_STYLING {
        return;
    }

    if attr.eq_ignore_ascii_case("displayAlign") {
        region.updt.inner_align &= !(SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM);
        if val.eq_ignore_ascii_case("after") {
            region.updt.inner_align |= SUBPICTURE_ALIGN_BOTTOM;
        } else if !val.eq_ignore_ascii_case("center") {
            region.updt.inner_align |= SUBPICTURE_ALIGN_TOP;
        }
    } else if attr.eq_ignore_ascii_case("origin") || attr.eq_ignore_ascii_case("extent") {
        if let Some((x, y)) = ttml_read_coords(val) {
            let is_origin = attr.as_bytes().first().copied().map(|c| c == b'o' || c == b'O').unwrap_or(false);
            fill_updater_coords(
                ctx.cell_resolution_h,
                ctx.cell_resolution_v,
                x,
                y,
                is_origin,
                &mut region.updt,
            );
        }
    }
}

fn compute_ttml_styles(ctx: &TtmlContext<'_>, style: &mut TtmlStyle) {
    let Some(text_style) = style.font_style.as_mut() else {
        return;
    };
    let mut len = style.font_size;

    if len.unit == TtmlUnit::Percent {
        len.value /= 100.0;
        len.unit = TtmlUnit::Cell;
    }

    if len.unit == TtmlUnit::Cell {
        len = ttml_rebase_length(ctx.cell_resolution_v, len, ctx.root_extent_v);
    }

    if len.unit == TtmlUnit::Percent {
        text_style.font_relsize = len.value / TTML_LINE_TO_HEIGHT_RATIO;
    } else if len.unit == TtmlUnit::Pixels {
        text_style.font_size = len.value as i32;
    }
}

/// Applies one TTML attribute to a `TtmlStyle` (`FillTTMLStyle`).
pub fn fill_ttml_style(attr: &str, namespace: &str, val: &str, style: &mut TtmlStyle) {
    if namespace == TT_NS_XML {
        if attr.eq_ignore_ascii_case("space") {
            style.preserve_space = val == "preserve";
        }
        return;
    }

    if namespace != TT_NS_STYLING {
        return;
    }

    if attr.eq_ignore_ascii_case("extent") {
        if let Some((h, v)) = ttml_read_coords(val) {
            style.extent_h = h;
            style.extent_v = v;
        }
    } else if attr.eq_ignore_ascii_case("origin") {
        if let Some((h, v)) = ttml_read_coords(val) {
            style.origin_h = h;
            style.origin_v = v;
        }
    } else if attr.eq_ignore_ascii_case("textAlign") {
        style.text_align &= !(SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT);
        if val.eq_ignore_ascii_case("left") || (!val.eq_ignore_ascii_case("right")
            && !val.eq_ignore_ascii_case("end")
            && !val.eq_ignore_ascii_case("center"))
        {
            style.text_align |= SUBPICTURE_ALIGN_LEFT;
        } else if val.eq_ignore_ascii_case("right") || val.eq_ignore_ascii_case("end") {
            style.text_align |= SUBPICTURE_ALIGN_RIGHT;
        }
        style.text_align_set = true;
    } else if attr.eq_ignore_ascii_case("fontSize") {
        let len = ttml_read_length(val);
        if len.unit != TtmlUnit::Unknown && len.value > 0.0 {
            style.font_size = len;
        }
    } else if attr.eq_ignore_ascii_case("direction") {
        if val.eq_ignore_ascii_case("rtl") {
            style.direction |= UNICODE_BIDI_RTL;
            style.direction_set = true;
        } else if val.eq_ignore_ascii_case("ltr") {
            style.direction |= UNICODE_BIDI_LTR;
            style.direction_set = true;
        }
    } else if attr.eq_ignore_ascii_case("unicodeBidi") {
        if val.eq_ignore_ascii_case("bidiOverride") {
            style.direction |= UNICODE_BIDI_OVERRIDE & !UNICODE_BIDI_EMBEDDED;
        } else if val.eq_ignore_ascii_case("embed") {
            style.direction |= UNICODE_BIDI_EMBEDDED & !UNICODE_BIDI_OVERRIDE;
        }
    } else if attr.eq_ignore_ascii_case("writingMode") {
        if val.eq_ignore_ascii_case("rl") || val.eq_ignore_ascii_case("rltb") {
            style.direction = UNICODE_BIDI_RTL | UNICODE_BIDI_OVERRIDE;
            style.direction_set = true;
        } else if val.eq_ignore_ascii_case("lr") || val.eq_ignore_ascii_case("lrtb") {
            style.direction = UNICODE_BIDI_LTR | UNICODE_BIDI_OVERRIDE;
            style.direction_set = true;
        }
    } else if attr == "display" {
        if val == "none" {
            style.display = TtmlDisplay::None;
        } else {
            style.display = TtmlDisplay::Auto;
        }
    } else if let Some(font_style) = style.font_style.as_mut() {
        fill_text_style(attr, val, font_style);
    }
}

fn dictionary_merge(
    src: &[(String, String)],
    dst: &mut Vec<(String, String)>,
    override_existing: bool,
) {
    for (k, v) in src {
        if let Some(pos) = dst.iter().position(|(dk, _)| dk == k) {
            if override_existing {
                dst[pos].1 = v.clone();
            }
        } else {
            dst.push((k.clone(), v.clone()));
        }
    }
}

/// Depth-bounded XML node search by element local name, namespace, and optional `xml:id` (`FindNode`).
pub fn find_node<'a>(
    nss: &TtmlNamespaces,
    node: &'a TtmlNode,
    nodename: &str,
    namespace: Option<&str>,
    maxdepth: usize,
    id: Option<&str>,
) -> Option<&'a TtmlNode> {
    if node.matches(nodename, namespace) {
        if let Some(target_id) = id {
            let found_id = node
                .get_attribute(nss, "id", Some(TT_NS_XML))
                .or_else(|| node.get_attribute(nss, "id", None));
            if found_id == Some(target_id) {
                return Some(node);
            }
        } else {
            return Some(node);
        }
    }

    if maxdepth == 0 {
        return None;
    }

    for child in &node.children {
        if let TtmlChild::Element(el) = child {
            if let Some(found) = find_node(nss, el, nodename, namespace, maxdepth - 1, id) {
                return Some(found);
            }
        }
    }
    None
}

fn dict_merge_with_style_id(
    ctx: &TtmlContext<'_>,
    nss: &TtmlNamespaces,
    styles: &str,
    dst: &mut Vec<(String, String)>,
) {
    let mut tempdict: Vec<(String, String)> = Vec::new();
    for id in styles.split(' ').filter(|s| !s.is_empty()) {
        if let Some(node) = find_node(nss, ctx.root_node, "style", Some(TT_NS), usize::MAX, Some(id))
        {
            dictionary_merge(&node.attrs, &mut tempdict, true);
        }
    }
    if !tempdict.is_empty() {
        dictionary_merge(&tempdict, dst, false);
    }
}

fn dict_merge_with_region_id(
    ctx: &TtmlContext<'_>,
    nss: &TtmlNamespaces,
    id: &str,
    dst: &mut Vec<(String, String)>,
) {
    let Some(region_node) = find_node(nss, ctx.root_node, "region", Some(TT_NS), usize::MAX, Some(id))
    else {
        return;
    };

    dictionary_merge(&region_node.attrs, dst, false);

    if let Some(style_id) = region_node.get_attribute(nss, "style", None) {
        dict_merge_with_style_id(ctx, nss, style_id, dst);
    }

    for child in &region_node.children {
        if let TtmlChild::Element(el) = child {
            if el.matches("style", Some(TT_NS)) {
                dictionary_merge(&el.attrs, dst, false);
            }
        }
    }
}

fn dict_to_ttml_style(
    ctx: &TtmlContext<'_>,
    nss: &TtmlNamespaces,
    dict: &[(String, String)],
    style: &mut TtmlStyle,
) {
    for (k, v) in dict {
        let Some(ns) = nss.get_uri(k) else {
            continue;
        };
        let local = tt_local_name(k);
        fill_ttml_style(local, ns, v, style);
    }
    compute_ttml_styles(ctx, style);
}

fn inherit_ttml_styles(
    ctx: &TtmlContext<'_>,
    nss: &TtmlNamespaces,
    ancestors: &[&TtmlNode],
) -> Option<TtmlStyle> {
    if ancestors.is_empty() {
        return None;
    }
    let mut merged: Vec<(String, String)> = Vec::new();
    for node in ancestors.iter().rev() {
        dictionary_merge(&node.attrs, &mut merged, false);
        if let Some(style_id) = node.get_attribute(nss, "style", None) {
            dict_merge_with_style_id(ctx, nss, style_id, &mut merged);
        }
        if let Some(region_id) = node.get_attribute(nss, "region", None) {
            dict_merge_with_region_id(ctx, nss, region_id, &mut merged);
        }
    }

    if merged.is_empty() {
        return None;
    }

    let mut style = TtmlStyle::new();
    dict_to_ttml_style(ctx, nss, &merged, &mut style);
    Some(style)
}

/// Wraps text with Unicode BIDI isolate/embedding/override markers (`BIDIConvert`).
pub fn bidi_convert(text: &mut String, direction: u32) {
    const BIDI_MARKERS: [(&str, &str); 6] = [
        ("\u{2066}", "\u{2069}"),
        ("\u{2067}", "\u{2069}"),
        ("\u{202A}", "\u{202C}"),
        ("\u{202B}", "\u{202C}"),
        ("\u{202D}", "\u{202C}"),
        ("\u{202E}", "\u{202C}"),
    ];
    let Some(&(start, end)) = BIDI_MARKERS.get(direction as usize) else {
        return;
    };
    *text = format!("{start}{text}{end}");
}

/// Replaces newlines with spaces when `xml:space="preserve"` is not set (`StripSpacing`).
pub fn strip_spacing(text: &mut String) {
    if text.contains('\n') {
        *text = text.replace('\n', " ");
    }
}

fn get_or_create_region_key(
    ctx: &mut TtmlContext<'_>,
    nss: &TtmlNamespaces,
    region_id: Option<&str>,
) -> String {
    let key = region_id.unwrap_or("").to_string();
    if !ctx.regions.contains_key(&key) {
        if let Some(rid) = region_id.filter(|s| !s.is_empty()) {
            let mut merged: Vec<(String, String)> = Vec::new();
            dict_merge_with_region_id(ctx, nss, rid, &mut merged);
            let mut region = TtmlRegion::new(false);
            for (k, v) in &merged {
                let Some(ns) = nss.get_uri(k) else {
                    continue;
                };
                let local = tt_local_name(k);
                fill_region_style(ctx, local, ns, v, &mut region);
            }
            ctx.regions.insert(key.clone(), region);
            ctx.region_order.push(key.clone());
        } else {
            let region = TtmlRegion::new(true);
            ctx.regions.insert(key.clone(), region);
            ctx.region_order.push(key.clone());
        }
    }
    key
}

fn append_line_break_to_region(region: &mut TtmlRegion) {
    region.updt.segments.push(TextSegment::new("\n"));
}

fn append_text_to_region(
    ctx: &mut TtmlContext<'_>,
    nss: &TtmlNamespaces,
    text: &str,
    ancestors: &[&TtmlNode],
    set_styles: Option<&TtmlStyle>,
    region_key: &str,
) {
    let mut segment = TextSegment::new(text);
    let mut preserve_space = false;

    if let Some(mut s) = inherit_ttml_styles(ctx, nss, ancestors) {
        if let Some(set_s) = set_styles {
            s.merge_from(set_s);
        }

        let mut font_style = s.font_style.take();
        preserve_space = s.preserve_space;
        if s.direction_set {
            bidi_convert(&mut segment.text, s.direction);
        }

        if s.display == TtmlDisplay::None {
            if let Some(fs) = font_style.as_mut() {
                fs.features &= !(STYLE_BACKGROUND | STYLE_OUTLINE | STYLE_STRIKEOUT | STYLE_SHADOW);
                fs.font_alpha = STYLE_ALPHA_TRANSPARENT;
                fs.features |= STYLE_HAS_FONT_ALPHA;
            }
        }
        segment.style = font_style;

        let cell_resolution_h = ctx.cell_resolution_h;
        let cell_resolution_v = ctx.cell_resolution_v;
        if let Some(region) = ctx.regions.get_mut(region_key) {
            if s.text_align_set {
                region.updt.inner_align &= !(SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT);
                region.updt.inner_align |= s.text_align;
            }
            if s.extent_h.unit != TtmlUnit::Unknown {
                fill_updater_coords(
                    cell_resolution_h,
                    cell_resolution_v,
                    s.extent_h,
                    s.extent_v,
                    false,
                    &mut region.updt,
                );
            }
            if s.origin_h.unit != TtmlUnit::Unknown {
                fill_updater_coords(
                    cell_resolution_h,
                    cell_resolution_v,
                    s.origin_h,
                    s.origin_v,
                    true,
                    &mut region.updt,
                );
            }
        }
    }

    if !preserve_space {
        strip_spacing(&mut segment.text);
    }

    if let Some(region) = ctx.regions.get_mut(region_key) {
        region.updt.segments.push(segment);
    }
}

fn get_smpte_image<'a>(
    ctx: &TtmlContext<'a>,
    nss: &TtmlNamespaces,
    id: &str,
) -> Option<&'a str> {
    let head = find_node(nss, ctx.root_node, "head", Some(TT_NS), 1, None)?;
    for child in &head.children {
        let TtmlChild::Element(node) = child else {
            continue;
        };
        if !node.matches("metadata", Some(TT_NS)) {
            continue;
        }
        let Some(image_node) = find_node(nss, node, "image", Some(TT_NS_SMPTE_TT_EXT), 1, Some(id))
        else {
            continue;
        };
        let Some(TtmlChild::Text(txt)) = image_node.children.first() else {
            return None;
        };
        return Some(txt.trim_start());
    }
    None
}

/// Decodes base64-encoded binary data (ignoring ASCII whitespace) (`vlc_b64_decode_binary`).
pub fn decode_base64_binary(input: &str) -> Vec<u8> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf = [0u8; 4];
    let mut count = 0usize;
    let mut pad = 0usize;

    for &b in input.as_bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            buf[count] = 0;
            count += 1;
            pad += 1;
        } else if let Some(v) = val(b) {
            buf[count] = v;
            count += 1;
        } else {
            break;
        }
        if count == 4 {
            let n = ((buf[0] as u32) << 18)
                | ((buf[1] as u32) << 12)
                | ((buf[2] as u32) << 6)
                | (buf[3] as u32);
            out.push(((n >> 16) & 0xFF) as u8);
            if pad < 2 {
                out.push(((n >> 8) & 0xFF) as u8);
            }
            if pad < 1 {
                out.push((n & 0xFF) as u8);
            }
            count = 0;
            pad = 0;
        }
    }
    out
}

fn convert_nodes_to_region_content<'a>(
    ctx: &mut TtmlContext<'a>,
    nss: &TtmlNamespaces,
    node: &'a TtmlNode,
    ancestors: &mut Vec<&'a TtmlNode>,
    current_region_id: Option<&'a str>,
    upper_set_styles: Option<&TtmlStyle>,
    playback_time: TtmlTime,
) {
    if playback_time.is_valid() && !node.timings.contains(&playback_time) {
        return;
    }

    let active_region_id = node.get_attribute(nss, "region", None).or(current_region_id);

    if node.matches("div", Some(TT_NS)) {
        if let Some(id_attr) = node.get_attribute(nss, "backgroundImage", Some(TT_NS_SMPTE_TT_EXT)) {
            if let Some(img_id) = id_attr.strip_prefix('#') {
                let key = active_region_id.unwrap_or("");
                let needs_bitmap = ctx
                    .regions
                    .get(key)
                    .map(|r| r.bgbitmap.is_empty())
                    .unwrap_or(true);
                if needs_bitmap {
                    if let Some(b64) = get_smpte_image(ctx, nss, img_id) {
                        let decoded = decode_base64_binary(b64);
                        if !decoded.is_empty() {
                            let rkey = get_or_create_region_key(ctx, nss, active_region_id);
                            if let Some(region) = ctx.regions.get_mut(&rkey) {
                                region.bgbitmap = decoded;
                            }
                        }
                    }
                }
            }
        }
    }

    if node.matches("p", Some(TT_NS)) {
        let key = active_region_id.unwrap_or("");
        if let Some(region) = ctx.regions.get_mut(key) {
            if !region.updt.segments.is_empty() {
                append_line_break_to_region(region);
            }
        }
    }

    let mut set_styles: Option<TtmlStyle> = upper_set_styles.cloned();
    ancestors.push(node);

    for child in &node.children {
        match child {
            TtmlChild::Text(txt) => {
                let rkey = get_or_create_region_key(ctx, nss, active_region_id);
                append_text_to_region(
                    ctx,
                    nss,
                    txt,
                    ancestors,
                    set_styles.as_ref(),
                    &rkey,
                );
            }
            TtmlChild::Element(el) => {
                if el.matches("set", Some(TT_NS)) {
                    if !playback_time.is_valid() || el.timings.contains(&playback_time) {
                        let style_ref = set_styles.get_or_insert_with(TtmlStyle::new);
                        dict_to_ttml_style(ctx, nss, &el.attrs, style_ref);
                    }
                } else if el.matches("br", Some(TT_NS)) {
                    let rkey = get_or_create_region_key(ctx, nss, active_region_id);
                    if let Some(region) = ctx.regions.get_mut(&rkey) {
                        append_line_break_to_region(region);
                    }
                } else {
                    convert_nodes_to_region_content(
                        ctx,
                        nss,
                        el,
                        ancestors,
                        active_region_id,
                        set_styles.as_ref(),
                        playback_time,
                    );
                }
            }
        }
    }

    ancestors.pop();
}

/// Initializes a `TtmlContext` from the root `<tt>` node (`InitTTMLContext`).
pub fn init_ttml_context<'a>(nss: &TtmlNamespaces, root_node: &'a TtmlNode) -> TtmlContext<'a> {
    let mut ctx = TtmlContext {
        root_node,
        regions: HashMap::new(),
        region_order: Vec::new(),
        root_extent_h: TtmlLength {
            value: 100.0,
            unit: TtmlUnit::Percent,
        },
        root_extent_v: TtmlLength {
            value: 100.0,
            unit: TtmlUnit::Percent,
        },
        cell_resolution_h: TTML_DEFAULT_CELL_RESOLUTION_H,
        cell_resolution_v: TTML_DEFAULT_CELL_RESOLUTION_V,
    };

    if let Some(val) = root_node.get_attribute(nss, "extent", Some(TT_NS_STYLING)) {
        if let Some((h, v)) = ttml_read_coords(val) {
            ctx.root_extent_h = h;
            ctx.root_extent_v = v;
        }
    }

    if let Some(val) = root_node.get_attribute(nss, "cellResolution", Some(TT_NS_PARAMETER)) {
        let mut parts = val.split_whitespace();
        if let (Some(ws), Some(hs)) = (parts.next(), parts.next()) {
            if let (Ok(w), Ok(h)) = (ws.parse::<u32>(), hs.parse::<u32>()) {
                if w > 0 && h > 0 {
                    ctx.cell_resolution_h = w;
                    ctx.cell_resolution_v = h;
                }
            }
        }
    }

    ctx
}

/// Generates styled TTML regions active at `playback_time` (`GenerateRegions`).
pub fn generate_regions(
    nss: &TtmlNamespaces,
    root_node: &TtmlNode,
    playback_time: TtmlTime,
) -> Vec<TtmlRegion> {
    if root_node.matches("tt", Some(TT_NS)) {
        if let Some(body_node) = find_node(nss, root_node, "body", Some(TT_NS), 1, None) {
            let mut ctx = init_ttml_context(nss, root_node);
            let mut ancestors = Vec::new();
            convert_nodes_to_region_content(
                &mut ctx,
                nss,
                body_node,
                &mut ancestors,
                None,
                None,
                playback_time,
            );
            return ctx
                .region_order
                .into_iter()
                .filter_map(|k| ctx.regions.remove(&k))
                .collect();
        }
    }
    Vec::new()
}

fn ttml_regions_to_spu_text_regions(
    dec_align: u32,
    regions: Vec<TtmlRegion>,
) -> (Vec<SubstextUpdaterRegion>, u32) {
    let mut default_inner_align = 0;
    if (dec_align & SUBPICTURE_ALIGN_MASK) != 0 {
        default_inner_align = dec_align;
    }
    let out = regions
        .into_iter()
        .map(|mut r| {
            r.updt.absolute = true;
            r.updt.in_window = false;
            r.updt
        })
        .collect();
    (out, default_inner_align)
}

fn is_valid_pixels_extent(flags: u32, extent_x: f32, extent_y: f32) -> bool {
    (flags & UPDT_REGION_EXTENT_X_IS_RATIO) == 0
        && (flags & UPDT_REGION_EXTENT_Y_IS_RATIO) == 0
        && extent_x > 0.0
        && extent_y > 0.0
}

fn is_valid_percents_extent(flags: u32, extent_x: f32, extent_y: f32) -> bool {
    (flags & UPDT_REGION_EXTENT_X_IS_RATIO) != 0
        && (flags & UPDT_REGION_EXTENT_Y_IS_RATIO) != 0
        && extent_x > 0.0
        && extent_y > 0.0
}

fn set_pixels_width_and_height(fmt: &mut VideoFormat, extent_x: f32, extent_y: f32) {
    fmt.width = extent_x as u32;
    fmt.visible_width = fmt.width;
    fmt.height = extent_y as u32;
    fmt.visible_height = fmt.height;
}

fn set_percents_width_and_height(fmt: &mut VideoFormat, extent_x: f32, extent_y: f32) {
    fmt.width = (extent_x * (fmt.width as f32)) as u32;
    fmt.visible_width = fmt.width;
    fmt.height = (extent_y * (fmt.height as f32)) as u32;
    fmt.visible_height = fmt.height;
}

fn picture_create_from_png(
    data: &[u8],
    flags: u32,
    extent_x: f32,
    extent_y: f32,
) -> Option<DecodedPicture> {
    if data.len() < 16 {
        return None;
    }
    let mut fmt_out = VideoFormat {
        chroma: VLC_CODEC_RGBA,
        ..VideoFormat::default()
    };

    // Inspect PNG IHDR chunk when present for native intrinsic dimensions.
    if data.len() >= 24 && &data[0..8] == b"\x89PNG\r\n\x1a\n" && &data[12..16] == b"IHDR" {
        fmt_out.width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        fmt_out.height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        fmt_out.visible_width = fmt_out.width;
        fmt_out.visible_height = fmt_out.height;
    }

    if is_valid_pixels_extent(flags, extent_x, extent_y) {
        set_pixels_width_and_height(&mut fmt_out, extent_x, extent_y);
    } else if is_valid_percents_extent(flags, extent_x, extent_y) {
        set_percents_width_and_height(&mut fmt_out, extent_x, extent_y);
    }

    Some(DecodedPicture {
        format: fmt_out,
        encoded_png: data.to_vec(),
    })
}

fn ttml_regions_to_spu_bitmap_regions(regions: &[TtmlRegion]) -> Vec<TtmlImageUpdaterRegion> {
    let mut out = Vec::new();
    for region in regions {
        if let Some(picture) = picture_create_from_png(
            &region.bgbitmap,
            region.updt.flags,
            region.updt.extent.x,
            region.updt.extent.y,
        ) {
            out.push(TtmlImageUpdaterRegion {
                flags: region.updt.flags,
                origin: region.updt.origin,
                extent: region.updt.extent,
                picture,
            });
        }
    }
    out
}

/// Parses a TTML XML payload into a `TtmlNode` tree and populates namespaces (`ParseTTML`).
pub fn parse_ttml(nss: &mut TtmlNamespaces, data: &[u8]) -> Option<TtmlNode> {
    let text = std::str::from_utf8(data).ok()?;
    let mut stack: Vec<TtmlNode> = Vec::new();
    let mut root: Option<TtmlNode> = None;
    let bytes = text.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if text[i..].starts_with("<!--") {
                let end = text[i + 4..].find("-->").map(|p| i + 4 + p + 3)?;
                i = end;
                continue;
            }
            if text[i..].starts_with("<?") {
                let end = text[i + 2..].find("?>").map(|p| i + 2 + p + 2)?;
                i = end;
                continue;
            }
            if text[i..].starts_with("<![CDATA[") {
                let end_rel = text[i + 9..].find("]]>")?;
                let cdata = &text[i + 9..i + 9 + end_rel];
                if let Some(top) = stack.last_mut() {
                    if !cdata.is_empty() {
                        top.children.push(TtmlChild::Text(cdata.to_string()));
                    }
                }
                i = i + 9 + end_rel + 3;
                continue;
            }
            if text[i..].starts_with("</") {
                let end_rel = text[i + 2..].find('>')?;
                let close_name = text[i + 2..i + 2 + end_rel].trim();
                let popped = stack.pop()?;
                if popped.name != close_name {
                    return None;
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(TtmlChild::Element(popped));
                } else {
                    root = Some(popped);
                }
                i = i + 2 + end_rel + 1;
                continue;
            }

            let tag_end = find_tag_end(text, i + 1)?;
            let raw_tag = &text[i + 1..tag_end];
            let self_closing = raw_tag.ends_with('/');
            let tag_body = raw_tag.strip_suffix('/').unwrap_or(raw_tag).trim();
            let (tag_name, attrs) = parse_tag_header(tag_body)?;

            for (k, v) in &attrs {
                if k == "xmlns" {
                    nss.register("", v);
                } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                    nss.register(prefix, v);
                }
            }

            let node_ns = nss.get_uri(&tag_name).map(str::to_string);
            if stack.is_empty() && root.is_none() {
                if tt_local_name(&tag_name) != "tt" {
                    return None;
                }
                if let Some(ns) = &node_ns {
                    if ns != TT_NS {
                        return None;
                    }
                }
            } else if stack.is_empty() && root.is_some() {
                return None;
            }

            let timings = parse_node_timings(&attrs);
            let node = TtmlNode {
                name: tag_name,
                namespace: node_ns,
                attrs,
                timings,
                children: Vec::new(),
            };

            if self_closing {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(TtmlChild::Element(node));
                } else {
                    root = Some(node);
                }
            } else {
                stack.push(node);
            }
            i = tag_end + 1;
        } else {
            let next_lt = text[i..].find('<').map(|p| i + p).unwrap_or(bytes.len());
            let raw_text = &text[i..next_lt];
            if let Some(top) = stack.last_mut() {
                let decoded = decode_xml_entities(raw_text);
                if !decoded.trim().is_empty() || top.attrs.iter().any(|(k, v)| tt_local_name(k) == "space" && v == "preserve") {
                    top.children.push(TtmlChild::Text(decoded));
                }
            }
            i = next_lt;
        }
    }

    if !stack.is_empty() {
        return None;
    }
    root
}

fn find_tag_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
        i += 1;
    }
    None
}

fn parse_tag_header(body: &str) -> Option<(String, Vec<(String, String)>)> {
    let mut chars = body.char_indices().peekable();
    while let Some(&(_, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
    let name_start = chars.peek()?.0;
    while let Some(&(_, c)) = chars.peek() {
        if c.is_whitespace() {
            break;
        }
        chars.next();
    }
    let name_end = chars.peek().map(|&(idx, _)| idx).unwrap_or(body.len());
    let tag_name = body[name_start..name_end].to_string();
    let mut attrs = Vec::new();
    let mut rest = &body[name_end..];

    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let eq_pos = rest.find('=')?;
        let key = rest[..eq_pos].trim().to_string();
        rest = rest[eq_pos + 1..].trim_start();
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let after_open = &rest[1..];
        let close_pos = after_open.find(quote)?;
        let val = decode_xml_entities(&after_open[..close_pos]);
        attrs.push((key, val));
        rest = &after_open[close_pos + 1..];
    }

    Some((tag_name, attrs))
}

fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let replaced = match ent {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = replaced {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn parse_node_timings(attrs: &[(String, String)]) -> TtmlTimings {
    let mut timings = TtmlTimings::default();
    for (k, v) in attrs {
        match tt_local_name(k) {
            "begin" => timings.begin = parse_ttml_time(v),
            "end" => timings.end = parse_ttml_time(v),
            "dur" => timings.dur = parse_ttml_time(v),
            "timeContainer" => {
                timings.kind = match v.as_str() {
                    "seq" => TtmlTimingsType::Sequential,
                    "par" => TtmlTimingsType::Parallel,
                    _ => TtmlTimingsType::Unspec,
                };
            }
            _ => {}
        }
    }
    timings
}

/// Parses TTML clock or offset time expressions into `TtmlTime`.
pub fn parse_ttml_time(s: &str) -> TtmlTime {
    let t = s.trim();
    if t.is_empty() {
        return TtmlTime::invalid();
    }
    if let Some(ms_str) = t.strip_suffix("ms") {
        if let Ok(ms) = ms_str.parse::<f64>() {
            return TtmlTime::from_tick((ms * 1_000.0).round() as VlcTick);
        }
    } else if let Some(s_str) = t.strip_suffix('s') {
        if let Ok(sec) = s_str.parse::<f64>() {
            return TtmlTime::from_tick((sec * (CLOCK_FREQ as f64)).round() as VlcTick);
        }
    } else if let Some(m_str) = t.strip_suffix('m') {
        if let Ok(min) = m_str.parse::<f64>() {
            return TtmlTime::from_tick((min * 60.0 * (CLOCK_FREQ as f64)).round() as VlcTick);
        }
    } else if let Some(h_str) = t.strip_suffix('h') {
        if let Ok(hr) = h_str.parse::<f64>() {
            return TtmlTime::from_tick((hr * 3600.0 * (CLOCK_FREQ as f64)).round() as VlcTick);
        }
    } else if let Some(f_str) = t.strip_suffix('f') {
        if let Ok(frames) = f_str.parse::<u32>() {
            return TtmlTime { base: 0, frames };
        }
    }

    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() == 3 || parts.len() == 4 {
        let Ok(hours) = parts[0].parse::<i64>() else {
            return TtmlTime::invalid();
        };
        let Ok(mins) = parts[1].parse::<i64>() else {
            return TtmlTime::invalid();
        };
        let (sec_str, frac_opt) = match parts[2].split_once('.') {
            Some((a, b)) => (a, Some(b)),
            None => (parts[2], None),
        };
        let Ok(secs) = sec_str.parse::<i64>() else {
            return TtmlTime::invalid();
        };
        let mut us = ((hours * 3600 + mins * 60 + secs) * CLOCK_FREQ) as VlcTick;
        if let Some(frac) = frac_opt {
            let digits = frac.len().min(6) as u32;
            if let Ok(raw) = frac[..digits as usize].parse::<i64>() {
                us += raw * 10_i64.pow(6 - digits);
            }
        }
        let frames = if parts.len() == 4 {
            parts[3].parse::<u32>().unwrap_or(0)
        } else {
            0
        };
        return TtmlTime { base: us, frames };
    }
    TtmlTime::invalid()
}

/// Resolves hierarchical node timings and collects sorted unique boundary timestamps (`tt_timings_Resolve`).
pub fn resolve_timings(node: &mut TtmlNode, container: &TtmlTimings) -> Vec<TtmlTime> {
    let mut resolved = node.timings;
    if resolved.kind == TtmlTimingsType::Unspec {
        resolved.kind = TtmlTimingsType::Parallel;
    }

    let mut base_begin = container.begin;
    if !base_begin.is_valid() {
        base_begin = TtmlTime::from_tick(0);
    }

    if resolved.begin.is_valid() {
        resolved.begin = base_begin.add(resolved.begin);
    } else {
        resolved.begin = container.begin;
    }

    if resolved.end.is_valid() {
        resolved.end = base_begin.add(resolved.end);
    } else if resolved.dur.is_valid() && resolved.begin.is_valid() {
        resolved.end = resolved.begin.add(resolved.dur);
    } else {
        resolved.end = container.end;
    }

    if container.end.is_valid() && (!resolved.end.is_valid() || resolved.end > container.end) {
        resolved.end = container.end;
    }

    node.timings = resolved;

    let mut times = Vec::new();
    if resolved.begin.is_valid() {
        times.push(resolved.begin);
    }
    if resolved.end.is_valid() {
        times.push(resolved.end);
    }

    let mut child_container = resolved;
    let mut seq_cursor = resolved.begin;
    for child in &mut node.children {
        if let TtmlChild::Element(el) = child {
            if resolved.kind == TtmlTimingsType::Sequential {
                child_container.begin = seq_cursor;
            }
            let child_times = resolve_timings(el, &child_container);
            if resolved.kind == TtmlTimingsType::Sequential && el.timings.end.is_valid() {
                seq_cursor = el.timings.end;
            }
            times.extend(child_times);
        }
    }

    times.sort();
    times.dedup();
    times
}

fn parse_c_float_prefix(s: &str) -> (f32, &str) {
    let bytes = s.as_bytes();
    let mut idx = 0usize;
    if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
        idx += 1;
    }
    let mut has_digits = false;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        has_digits = true;
        idx += 1;
    }
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            has_digits = true;
            idx += 1;
        }
    }
    if !has_digits {
        return (0.0, s);
    }
    if idx < bytes.len() && (bytes[idx] == b'e' || bytes[idx] == b'E') {
        let exp_start = idx;
        idx += 1;
        if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
            idx += 1;
        }
        let digit_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == digit_start {
            idx = exp_start;
        }
    }
    let val = s[..idx].parse::<f32>().unwrap_or(0.0);
    (val, &s[idx..])
}

fn parse_c_atoi(s: &str) -> i32 {
    parse_c_strtol_prefix(s).unwrap_or(0)
}

fn parse_c_strtol_prefix(s: &str) -> Option<i32> {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    let mut idx = 0usize;
    if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
        idx += 1;
    }
    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }
    trimmed[..idx].parse::<i32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_length_coords_and_rebase() {
        let l_pct = ttml_read_length("50%");
        assert_eq!(l_pct.unit, TtmlUnit::Percent);
        assert!((l_pct.value - 50.0).abs() < 1e-5);

        let l_cell = ttml_read_length("1.5c");
        assert_eq!(l_cell.unit, TtmlUnit::Cell);
        assert!((l_cell.value - 1.5).abs() < 1e-5);

        let (x, y) = ttml_read_coords("10% 80%").expect("valid coords");
        assert_eq!(x.unit, TtmlUnit::Percent);
        assert!((x.value - 10.0).abs() < 1e-5);
        assert!((y.value - 80.0).abs() < 1e-5);

        let reference = TtmlLength {
            value: 100.0,
            unit: TtmlUnit::Percent,
        };
        let rebased = ttml_rebase_length(TTML_DEFAULT_CELL_RESOLUTION_V, l_cell, reference);
        assert_eq!(rebased.unit, TtmlUnit::Percent);
        assert!((rebased.value - 10.0).abs() < 1e-5);
    }

    #[test]
    fn test_color_and_style_filling() {
        assert_eq!(vlc_html_color("#FF8040"), Some(0xFFFF_8040));
        assert_eq!(vlc_html_color("#12345680"), Some(0x8012_3456));
        assert_eq!(vlc_html_color("yellow"), Some(0xFFFF_FF00));

        let mut style = TtmlStyle::new();
        fill_ttml_style("color", TT_NS_STYLING, "#00FF00", &mut style);
        fill_ttml_style("fontWeight", TT_NS_STYLING, "bold", &mut style);
        fill_ttml_style("fontStyle", TT_NS_STYLING, "italic", &mut style);
        fill_ttml_style("textAlign", TT_NS_STYLING, "right", &mut style);
        fill_ttml_style("direction", TT_NS_STYLING, "rtl", &mut style);

        let fs = style.font_style.as_ref().unwrap();
        assert_eq!(fs.font_color, 0x0000_FF00);
        assert_eq!(fs.font_alpha, 0xFF);
        assert_ne!(fs.style_flags & (STYLE_BOLD | STYLE_ITALIC), 0);
        assert_eq!(style.text_align, SUBPICTURE_ALIGN_RIGHT);
        assert!(style.direction_set);
        assert_eq!(style.direction, UNICODE_BIDI_RTL);

        let mut bidi_text = String::from("hello");
        bidi_convert(&mut bidi_text, UNICODE_BIDI_RTL);
        assert_eq!(bidi_text, "\u{2067}hello\u{2069}");
    }

    #[test]
    fn test_decode_ttml_document_regions_and_timings() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml"
    xmlns:tts="http://www.w3.org/ns/ttml#styling"
    xmlns:ttp="http://www.w3.org/ns/ttml#parameter"
    ttp:cellResolution="32 15">
  <head>
    <styling>
      <style xml:id="s1" tts:color="white" tts:fontSize="1c"/>
    </styling>
    <layout>
      <region xml:id="r1" tts:origin="10% 80%" tts:extent="80% 15%" tts:displayAlign="after"/>
    </layout>
  </head>
  <body>
    <div>
      <p region="r1" style="s1" begin="00:00:01.000" end="00:00:03.000">Hello
World</p>
    </div>
  </body>
</tt>"#;

        let mut dec = TtmlDecoder::open(VLC_CODEC_TTML, 0).expect("open TTML decoder");
        let frame = VlcFrame {
            data: xml.to_vec(),
            pts: VLC_TICK_0 + vlc_tick_from_sec(1),
            dts: VLC_TICK_0 + vlc_tick_from_sec(1),
            length: vlc_tick_from_sec(3),
            flags: 0,
            nb_samples: 0,
        };

        let spus = dec.decode(Some(&frame)).expect("decode succeeds");
        assert_eq!(spus.len(), 1);
        assert_eq!(spus[0].start, VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(spus[0].stop, VLC_TICK_0 + vlc_tick_from_sec(3) - 1);

        match &spus[0].kind {
            TtmlSubpictureKind::Text { regions, .. } => {
                assert_eq!(regions.len(), 1);
                assert!((regions[0].origin.x - 0.10).abs() < 1e-5);
                assert!((regions[0].origin.y - 0.80).abs() < 1e-5);
                assert_eq!(regions[0].inner_align & SUBPICTURE_ALIGN_BOTTOM, SUBPICTURE_ALIGN_BOTTOM);
                assert_eq!(regions[0].segments.len(), 1);
                assert_eq!(regions[0].segments[0].text, "Hello World");
            }
            _ => panic!("expected text subpicture"),
        }
    }

    #[test]
    fn test_pes_encap_and_base64() {
        let b64 = decode_base64_binary("SGVs bG8=");
        assert_eq!(b64, b"Hello");

        let ttml = b"<tt xmlns=\"http://www.w3.org/ns/ttml\"><body><div><p begin=\"0s\" end=\"1s\">PES</p></div></body></tt>";
        let mut payload = Vec::new();
        // 48-bit big-endian segment_base = 0
        payload.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        // num_segments = 1
        payload.push(1);
        // segment type = uncompressed, 16-bit big-endian length
        payload.push(TTML_UNCOMPRESSED_DOCUMENT);
        payload.extend_from_slice(&(ttml.len() as u16).to_be_bytes());
        payload.extend_from_slice(ttml);

        let mut dec = TtmlDecoder::open(VLC_CODEC_TTML_TS, 0).expect("open TTML PES decoder");
        let frame = VlcFrame {
            data: payload,
            pts: VLC_TICK_0,
            dts: VLC_TICK_0,
            length: vlc_tick_from_sec(1),
            flags: 0,
            nb_samples: 0,
        };

        let spus = dec.decode(Some(&frame)).expect("PES decode");
        assert_eq!(spus.len(), 1);
        dec.flush();
        assert_eq!(dec.pes.prev_block_time, -1);
    }

    #[test]
    fn test_inline_cell_origin_extent_and_time_gaps() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml"
    xmlns:tts="http://www.w3.org/ns/ttml#styling"
    xmlns:ttp="http://www.w3.org/ns/ttml#parameter"
    ttp:cellResolution="40 20">
  <body>
    <div>
      <p begin="00:00:01.000" end="00:00:02.000" tts:origin="4c 10c" tts:extent="20c 4c" tts:textAlign="center">First</p>
      <p begin="00:00:04.000" end="00:00:05.000">Second</p>
    </div>
  </body>
</tt>"#;

        let mut dec = TtmlDecoder::open(VLC_CODEC_TTML, 0).expect("open TTML decoder");
        let frame = VlcFrame {
            data: xml.to_vec(),
            pts: VLC_TICK_0,
            dts: VLC_TICK_0,
            length: vlc_tick_from_sec(6),
            flags: 0,
            nb_samples: 0,
        };

        let spus = dec.decode(Some(&frame)).expect("decode succeeds");
        // Empty gaps [0s,1s) and [2s,4s) must not produce empty subpictures.
        assert_eq!(spus.len(), 2);
        match &spus[0].kind {
            TtmlSubpictureKind::Text { regions, .. } => {
                assert_eq!(regions.len(), 1);
                assert!((regions[0].origin.x - 0.10).abs() < 1e-5);
                assert!((regions[0].origin.y - 0.50).abs() < 1e-5);
                assert!((regions[0].extent.x - 0.50).abs() < 1e-5);
                assert!((regions[0].extent.y - 0.20).abs() < 1e-5);
                assert_eq!(regions[0].segments[0].text, "First");
            }
            _ => panic!("expected text subpicture"),
        }
    }

    #[test]
    fn test_smpte_background_image_bitmap_region() {
        // Minimal 24-byte PNG signature + IHDR chunk (width=320, height=120).
        let xml = br##"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml"
    xmlns:tts="http://www.w3.org/ns/ttml#styling"
    xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt">
  <head>
    <metadata>
      <smpte:image xml:id="img1" imagetype="PNG" encoding="Base64">iVBORw0KGgoAAAANSUhEUgAAAUAAAAB4</smpte:image>
    </metadata>
    <layout>
      <region xml:id="r_img" tts:origin="25% 75%"/>
    </layout>
  </head>
  <body>
    <div region="r_img" smpte:backgroundImage="#img1" begin="0s" end="2s"/>
  </body>
</tt>"##;

        let mut dec = TtmlDecoder::open(VLC_CODEC_TTML, 0).expect("open TTML decoder");
        let frame = VlcFrame {
            data: xml.to_vec(),
            pts: VLC_TICK_0,
            dts: VLC_TICK_0,
            length: vlc_tick_from_sec(2),
            flags: 0,
            nb_samples: 0,
        };

        let spus = dec.decode(Some(&frame)).expect("decode bitmap succeeds");
        assert_eq!(spus.len(), 1);
        match &spus[0].kind {
            TtmlSubpictureKind::Bitmap { regions } => {
                assert_eq!(regions.len(), 1);
                assert!((regions[0].origin.x - 0.25).abs() < 1e-5);
                assert!((regions[0].origin.y - 0.75).abs() < 1e-5);
                assert_eq!(regions[0].picture.format.width, 320);
                assert_eq!(regions[0].picture.format.height, 120);
            }
            _ => panic!("expected bitmap subpicture"),
        }
    }
}
