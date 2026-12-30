//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/subsvtt.c`.
//!
//! Decoder for WebVTT (`WEBVTT` / ISO/IEC 14496-30 ISOBMFF `vttc` / `vttx` payload),
//! including cue settings, region layout, DOM tree construction, CSS selector matching,
//! timed tag slicing (`<hh:mm:ss.fff>`), ruby annotations, and subtitle region emission.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/codec/webvtt/subsvtt.c`
//! - Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Maximum recursion depth in `get_timed_tags`.
pub const MAX_TIMED_TAGS_RECURSION: usize = 50;
/// Maximum recursion depth in `convert_nodes_to_segments`.
pub const MAX_TIMED_NODE_SEGMENTS_RECURSION: usize = 50;

/// Default line count inside a WebVTT region/viewport.
pub const WEBVTT_REGION_LINES_COUNT: usize = 18;
/// Default WebVTT line height as a percentage of viewport height (`5.33vh`).
pub const WEBVTT_DEFAULT_LINE_HEIGHT_VH: f32 = 5.33;
/// Ratio between line box height and font size (`5.33 / 5.0 ≈ 1.06`).
pub const WEBVTT_LINE_TO_HEIGHT_RATIO: f32 = 1.06;
/// Maximum DOM traversal depth for CSS selector matching.
pub const WEBVTT_MAX_DEPTH: usize = 20;

/// WebVTT codec FourCC (`"wvtt"`).
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// ISOBMFF box FourCC constants from `modules/codec/webvtt/webvtt.h`.
pub const ATOM_IDEN: VlcFourcc = VlcFourcc::from_bytes(*b"iden");
pub const ATOM_PAYL: VlcFourcc = VlcFourcc::from_bytes(*b"payl");
pub const ATOM_STTG: VlcFourcc = VlcFourcc::from_bytes(*b"sttg");
pub const ATOM_VTTC: VlcFourcc = VlcFourcc::from_bytes(*b"vttc");
pub const ATOM_VTTE: VlcFourcc = VlcFourcc::from_bytes(*b"vtte");
pub const ATOM_VTTX: VlcFourcc = VlcFourcc::from_bytes(*b"vttx");

/// Discontinuity flag on input `VlcFrame` (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;

/// Subpicture region alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// `substext_updater_region_flags_e` flags (`UPDT_REGION_*`).
pub const UPDT_REGION_ORIGIN_X_IS_RATIO: u32 = 1 << 0;
pub const UPDT_REGION_ORIGIN_Y_IS_RATIO: u32 = 1 << 1;
pub const UPDT_REGION_EXTENT_X_IS_RATIO: u32 = 1 << 2;
pub const UPDT_REGION_EXTENT_Y_IS_RATIO: u32 = 1 << 3;
pub const UPDT_REGION_IGNORE_BACKGROUND: u32 = 1 << 4;
pub const UPDT_REGION_USES_GRID_COORDINATES: u32 = 1 << 5;
pub const UPDT_REGION_USES_16_9_GRID: u32 = 1 << 6;
pub const UPDT_REGION_FIXED_DONE: u32 = 1 << 31;

/// Text style opacity constants.
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Text style feature presence flags (`STYLE_HAS_*`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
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
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;
pub const STYLE_BLINK_BACKGROUND: u16 = 1 << 11;

/// Default WebVTT CEA-608/708 class color table.
const CEA_COLORS: &[(&str, u32)] = &[
    ("white", 0xFFFFFF),
    ("lime", 0x00FF00),
    ("cyan", 0x00FFFF),
    ("red", 0xFF0000),
    ("yellow", 0xFFFF00),
    ("magenta", 0xFF00FF),
    ("blue", 0x0000FF),
    ("black", 0x000000),
];

/// Alignment enumeration (`enum webvtt_align_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WebvttAlign {
    #[default]
    Auto,
    Left,
    Center,
    Right,
    Start,
    End,
}

/// Auto-or-numeric setting value (`webvtt_auto_value_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct WebvttAutoValue {
    pub value: f32,
    pub is_auto: bool,
}

impl Default for WebvttAutoValue {
    fn default() -> Self {
        Self {
            value: 1.0,
            is_auto: true,
        }
    }
}

/// Normalized rectangle (`webvtt_rect_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WebvttRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// WebVTT cue settings (`webvtt_cue_settings_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct WebvttCueSettings {
    pub region: Option<String>,
    pub vertical: WebvttAlign,
    pub snap_to_lines: bool,
    pub line: WebvttAutoValue,
    pub line_align: WebvttAlign,
    pub position: f32,
    pub position_align: WebvttAlign,
    pub size: WebvttAutoValue,
    pub align: WebvttAlign,
}

impl Default for WebvttCueSettings {
    fn default() -> Self {
        Self {
            region: None,
            vertical: WebvttAlign::Auto,
            snap_to_lines: true,
            line: WebvttAutoValue {
                value: 1.0,
                is_auto: true,
            },
            line_align: WebvttAlign::Start,
            position: -1.0,
            position_align: WebvttAlign::Auto,
            size: WebvttAutoValue {
                value: 1.0,
                is_auto: true,
            },
            align: WebvttAlign::Center,
        }
    }
}

/// DOM node discriminator (`enum webvtt_node_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WebvttNodeType {
    Tag,
    Text,
    Cue,
    Region,
}

/// Line wrapping behavior (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StyleWrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StyleBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

/// Subtitle text style (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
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
    pub wrap_info: StyleWrapInfo,
    pub blending_mode: StyleBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(STYLE_NO_DEFAULTS)
    }
}

impl TextStyle {
    /// Creates a new `TextStyle` with the given feature flags (`text_style_Create`).
    pub fn new(features: u16) -> Self {
        Self {
            fontname: None,
            monofontname: None,
            features,
            style_flags: 0,
            font_relsize: 0.0,
            font_size: 0,
            font_color: 0xFFFFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            spacing: 0,
            outline_color: 0,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            outline_width: 0,
            shadow_color: 0,
            shadow_alpha: STYLE_ALPHA_OPAQUE,
            shadow_width: 0,
            background_color: 0,
            background_alpha: STYLE_ALPHA_OPAQUE,
            wrap_info: StyleWrapInfo::Default,
            blending_mode: StyleBlendingMode::Default,
        }
    }

    /// Merges `src` into `self` (`text_style_Merge`).
    pub fn merge(&mut self, src: &Self, override_existing: bool) {
        if src.fontname.is_some() && (override_existing || self.fontname.is_none()) {
            self.fontname = src.fontname.clone();
        }
        if src.monofontname.is_some() && (override_existing || self.monofontname.is_none()) {
            self.monofontname = src.monofontname.clone();
        }
        if src.font_relsize > 0.0 && (override_existing || self.font_relsize <= 0.0) {
            self.font_relsize = src.font_relsize;
        }
        if src.font_size > 0 && (override_existing || self.font_size <= 0) {
            self.font_size = src.font_size;
        }
        if src.spacing != 0 && (override_existing || self.spacing == 0) {
            self.spacing = src.spacing;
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
        if (src.features & STYLE_HAS_FLAGS) != 0 {
            if override_existing || (self.features & STYLE_HAS_FLAGS) == 0 {
                self.style_flags = src.style_flags;
            } else {
                self.style_flags |= src.style_flags;
            }
            self.features |= STYLE_HAS_FLAGS;
        }
        if (src.features & STYLE_HAS_OUTLINE_COLOR) != 0
            && (override_existing || (self.features & STYLE_HAS_OUTLINE_COLOR) == 0)
        {
            self.outline_color = src.outline_color;
            self.outline_width = src.outline_width;
            self.features |= STYLE_HAS_OUTLINE_COLOR;
        }
        if (src.features & STYLE_HAS_OUTLINE_ALPHA) != 0
            && (override_existing || (self.features & STYLE_HAS_OUTLINE_ALPHA) == 0)
        {
            self.outline_alpha = src.outline_alpha;
            self.features |= STYLE_HAS_OUTLINE_ALPHA;
        }
        if (src.features & STYLE_HAS_SHADOW_COLOR) != 0
            && (override_existing || (self.features & STYLE_HAS_SHADOW_COLOR) == 0)
        {
            self.shadow_color = src.shadow_color;
            self.shadow_width = src.shadow_width;
            self.features |= STYLE_HAS_SHADOW_COLOR;
        }
        if (src.features & STYLE_HAS_SHADOW_ALPHA) != 0
            && (override_existing || (self.features & STYLE_HAS_SHADOW_ALPHA) == 0)
        {
            self.shadow_alpha = src.shadow_alpha;
            self.features |= STYLE_HAS_SHADOW_ALPHA;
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
        if (src.features & STYLE_HAS_WRAP_INFO) != 0
            && (override_existing || (self.features & STYLE_HAS_WRAP_INFO) == 0)
        {
            self.wrap_info = src.wrap_info;
            self.features |= STYLE_HAS_WRAP_INFO;
        }
        if (src.features & STYLE_HAS_BLENDING_MODE) != 0
            && (override_existing || (self.features & STYLE_HAS_BLENDING_MODE) == 0)
        {
            self.blending_mode = src.blending_mode;
            self.features |= STYLE_HAS_BLENDING_MODE;
        }
    }
}

/// Ruby text segment entry (`text_segment_ruby_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegmentRuby {
    pub base: String,
    pub rt: String,
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: Option<String>,
    pub style: Option<TextStyle>,
    pub ruby: Vec<TextSegmentRuby>,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            style: None,
            ruby: Vec::new(),
        }
    }

    pub fn from_ruby(ruby: Vec<TextSegmentRuby>) -> Option<Self> {
        if ruby.is_empty() {
            None
        } else {
            Some(Self {
                text: None,
                style: None,
                ruby,
            })
        }
    }
}

/// Subtitle updater region (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubstextUpdaterRegion {
    pub origin_x: f32,
    pub origin_y: f32,
    pub extent_x: f32,
    pub extent_y: f32,
    pub flags: u32,
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub region_style: Option<TextStyle>,
    pub segments: Vec<TextSegment>,
}

impl Default for SubstextUpdaterRegion {
    fn default() -> Self {
        Self {
            origin_x: 0.0,
            origin_y: 0.0,
            extent_x: 0.0,
            extent_y: 0.0,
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

/// Emitted subpicture text frame (`subpicture_t` + `subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureText {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub regions: Vec<SubstextUpdaterRegion>,
    pub default_style: TextStyle,
}

impl Default for SubpictureText {
    fn default() -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: true,
            regions: Vec::new(),
            default_style: TextStyle::default(),
        }
    }
}

/// CSS attribute match mode (`enum vlc_css_match_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcCssMatch {
    Equals,
    Includes,
    DashMatch,
    BeginsWith,
    EndsWith,
    Contains,
}

/// CSS selector combinator (`enum vlc_css_relation_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcCssRelation {
    SelfRel = 0,
    Descendent = b' ' as isize,
    DirectAdjacent = b'+' as isize,
    IndirectAdjacent = b'~' as isize,
    Child = b'>' as isize,
}

/// CSS selector kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcCssSelectorType {
    Simple,
    PseudoClass,
    PseudoElement,
    SpecifierId,
    SpecifierClass,
    SpecifierAttrib,
}

/// Parsed CSS selector node (`vlc_css_selector_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssSelector {
    pub name: String,
    pub kind: VlcCssSelectorType,
    pub combinator: VlcCssRelation,
    pub match_kind: VlcCssMatch,
    pub match_sel: Option<Box<VlcCssSelector>>,
    pub specifiers: Vec<VlcCssSelector>,
}

/// CSS declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssDeclaration {
    pub property: String,
    pub value: String,
}

/// CSS rule (`vlc_css_rule_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssRule {
    pub selectors: Vec<VlcCssSelector>,
    pub declarations: Vec<VlcCssDeclaration>,
}

/// WebVTT header line category (`enum webvtt_header_line_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WebvttHeaderLine {
    Style = 1,
    Region = 2,
}

/// Render variables passed during region/cue conversion (`struct render_variables_s`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
struct RenderVariables {
    left_offset: f32,
    left: f32,
    top_offset: f32,
    top: f32,
}

/// WebVTT region data (`webvtt_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct WebvttRegion {
    pub id: Option<String>,
    pub width: f32,
    pub lines_max_scroll: usize,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub viewport_anchor_x: f32,
    pub viewport_anchor_y: f32,
    pub scroll_up: bool,
    pub css_style: Option<TextStyle>,
}

impl Default for WebvttRegion {
    fn default() -> Self {
        Self {
            id: None,
            width: 1.0,
            lines_max_scroll: 3,
            anchor_x: 0.0,
            anchor_y: 1.0,
            viewport_anchor_x: 0.0,
            viewport_anchor_y: 1.0,
            scroll_up: false,
            css_style: None,
        }
    }
}

/// WebVTT cue data (`webvtt_dom_cue_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct WebvttDomCue {
    pub id: Option<String>,
    pub raw_settings: Option<String>,
    pub raw_payload: Option<String>,
    pub nzstart: VlcTick,
    pub nzstop: VlcTick,
    pub settings: WebvttCueSettings,
    pub lines: usize,
    pub css_style: Option<TextStyle>,
}

impl WebvttDomCue {
    pub fn new(nzstart: VlcTick, nzstop: VlcTick) -> Self {
        Self {
            id: None,
            raw_settings: None,
            raw_payload: None,
            nzstart,
            nzstop,
            settings: WebvttCueSettings::default(),
            lines: 0,
            css_style: None,
        }
    }
}

/// WebVTT text leaf node (`webvtt_dom_text_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebvttDomText {
    pub text: Option<String>,
}

/// WebVTT tag node (`webvtt_dom_tag_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct WebvttDomTag {
    pub nzstart: VlcTick,
    pub tag: Option<String>,
    pub attrs: Option<String>,
    pub css_style: Option<TextStyle>,
}

impl Default for WebvttDomTag {
    fn default() -> Self {
        Self {
            nzstart: -1,
            tag: None,
            attrs: None,
            css_style: None,
        }
    }
}

/// DOM node payload variant.
#[derive(Debug, Clone, PartialEq)]
pub enum WebvttNodePayload {
    Tag(WebvttDomTag),
    Text(WebvttDomText),
    Cue(WebvttDomCue),
    Region(WebvttRegion),
}

impl WebvttNodePayload {
    pub fn node_type(&self) -> WebvttNodeType {
        match self {
            Self::Tag(_) => WebvttNodeType::Tag,
            Self::Text(_) => WebvttNodeType::Text,
            Self::Cue(_) => WebvttNodeType::Cue,
            Self::Region(_) => WebvttNodeType::Region,
        }
    }
}

/// Arena-allocated DOM node linking parent, next sibling, and first child.
#[derive(Debug, Clone, PartialEq)]
pub struct DomNodeEntry {
    pub parent: Option<usize>,
    pub next: Option<usize>,
    pub first_child: Option<usize>,
    pub payload: WebvttNodePayload,
}

/// Safe arena storage for the WebVTT DOM tree.
#[derive(Debug, Clone, Default)]
pub struct WebvttDom {
    nodes: Vec<Option<DomNodeEntry>>,
}

impl WebvttDom {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn alloc(&mut self, parent: Option<usize>, payload: WebvttNodePayload) -> usize {
        let entry = DomNodeEntry {
            parent,
            next: None,
            first_child: None,
            payload,
        };
        if let Some((idx, slot)) = self.nodes.iter_mut().enumerate().find(|(_, s)| s.is_none()) {
            *slot = Some(entry);
            idx
        } else {
            let idx = self.nodes.len();
            self.nodes.push(Some(entry));
            idx
        }
    }

    pub fn get(&self, id: usize) -> Option<&DomNodeEntry> {
        self.nodes.get(id).and_then(|s| s.as_ref())
    }

    pub fn get_mut(&mut self, id: usize) -> Option<&mut DomNodeEntry> {
        self.nodes.get_mut(id).and_then(|s| s.as_mut())
    }

    pub fn first_child(&self, id: usize) -> Option<usize> {
        self.get(id).and_then(|n| n.first_child)
    }

    pub fn next_sibling(&self, id: usize) -> Option<usize> {
        self.get(id).and_then(|n| n.next)
    }

    pub fn parent(&self, id: usize) -> Option<usize> {
        self.get(id).and_then(|n| n.parent)
    }

    /// Appends `child` to the end of `parent`'s child linked list.
    pub fn append_child(&mut self, parent: usize, child: usize) {
        if let Some(c) = self.get_mut(child) {
            c.parent = Some(parent);
            c.next = None;
        }
        let first = match self.get(parent) {
            Some(p) => p.first_child,
            None => return,
        };
        match first {
            None => {
                if let Some(p) = self.get_mut(parent) {
                    p.first_child = Some(child);
                }
            }
            Some(mut cur) => {
                while let Some(nxt) = self.next_sibling(cur) {
                    cur = nxt;
                }
                if let Some(last) = self.get_mut(cur) {
                    last.next = Some(child);
                }
            }
        }
    }

    /// Appends `node` to the end of the sibling chain starting at `*head`.
    pub fn append_last(&mut self, head: &mut Option<usize>, node: usize) {
        if head.is_none() {
            *head = Some(node);
            return;
        }
        let mut cur = head.unwrap();
        while let Some(nxt) = self.next_sibling(cur) {
            cur = nxt;
        }
        if let Some(last) = self.get_mut(cur) {
            last.next = Some(node);
        }
    }

    /// Iteratively deletes `start_node` and all of its descendants and following siblings
    /// (`webvtt_domnode_ChainDelete`).
    pub fn chain_delete(&mut self, start_node: Option<usize>) {
        let mut stack: Vec<usize> = Vec::new();
        let mut current = start_node;

        while let Some(id) = current {
            let (child, next) = match self.nodes.get_mut(id).and_then(|slot| slot.take()) {
                Some(entry) => (entry.first_child, entry.next),
                None => (None, None),
            };
            current = child;
            if let Some(nxt) = next {
                if current.is_some() {
                    stack.push(nxt);
                } else {
                    current = Some(nxt);
                }
            }
            if current.is_none() {
                current = stack.pop();
            }
        }
    }

    /// Deletes a single node and its children without traversing its `next` sibling.
    pub fn delete_subtree(&mut self, node_id: usize) {
        if let Some(entry) = self.get_mut(node_id) {
            entry.next = None;
        }
        self.chain_delete(Some(node_id));
    }

    /// Walks up `parent` links looking for a `Tag` node with tag name `tag`
    /// (`webvtt_domnode_getParentByTag`).
    pub fn get_parent_by_tag(&self, mut parent: Option<usize>, tag: &str) -> Option<usize> {
        while let Some(id) = parent {
            if let Some(entry) = self.get(id) {
                if let WebvttNodePayload::Tag(t) = &entry.payload
                    && t.tag.as_deref() == Some(tag)
                {
                    return Some(id);
                }
                parent = entry.parent;
            } else {
                break;
            }
        }
        None
    }

    /// Gets the CSS style attached to a node (`webvtt_domnode_getCSSStyle`).
    pub fn get_css_style(&self, id: usize) -> Option<&TextStyle> {
        match &self.get(id)?.payload {
            WebvttNodePayload::Cue(c) => c.css_style.as_ref(),
            WebvttNodePayload::Region(r) => r.css_style.as_ref(),
            WebvttNodePayload::Tag(t) => t.css_style.as_ref(),
            WebvttNodePayload::Text(_) => None,
        }
    }

    /// Returns whether a node supports attached CSS styles (`webvtt_domnode_supportsCSSStyle`).
    pub fn supports_css_style(&self, id: usize) -> bool {
        match self.get(id).map(|e| &e.payload) {
            Some(
                WebvttNodePayload::Cue(_) | WebvttNodePayload::Region(_) | WebvttNodePayload::Tag(_),
            ) => true,
            _ => false,
        }
    }

    /// Sets or clears CSS style on a node (`webvtt_domnode_setCSSStyle`).
    pub fn set_css_style(&mut self, id: usize, style: Option<TextStyle>) {
        if let Some(entry) = self.get_mut(id) {
            match &mut entry.payload {
                WebvttNodePayload::Cue(c) => c.css_style = style,
                WebvttNodePayload::Region(r) => r.css_style = style,
                WebvttNodePayload::Tag(t) => t.css_style = style,
                WebvttNodePayload::Text(_) => {}
            }
        }
    }

    /// Clears CSS styles on `root_id` and its entire subtree (`ClearCSSStyles`).
    pub fn clear_css_styles(&mut self, root_id: usize) {
        if self.supports_css_style(root_id) {
            self.set_css_style(root_id, None);
        }
        let mut cur = self.first_child(root_id);
        if cur.is_none() {
            return;
        }

        let mut stack: Vec<usize> = Vec::new();
        while let Some(id) = cur {
            if self.supports_css_style(id) {
                self.set_css_style(id, None);
            }
            if let Some(child) = self.first_child(id) {
                if let Some(nxt) = self.next_sibling(id) {
                    stack.push(nxt);
                }
                cur = Some(child);
            } else {
                cur = self.next_sibling(id);
                if cur.is_none() {
                    cur = stack.pop();
                }
            }
        }
    }

    /// Finds a duplicate cue in sibling chain (`webvtt_domnode_getCue`).
    pub fn find_duplicate_cue(&self, first_node: Option<usize>, candidate: &WebvttDomCue) -> Option<usize> {
        let mut cur = first_node;
        while let Some(id) = cur {
            if let Some(entry) = self.get(id) {
                if let WebvttNodePayload::Cue(cue) = &entry.payload
                    && cue.nzstart == candidate.nzstart
                    && cue.id == candidate.id
                    && cue.raw_settings == candidate.raw_settings
                    && cue.raw_payload == candidate.raw_payload
                {
                    return Some(id);
                }
                cur = entry.next;
            } else {
                break;
            }
        }
        None
    }

    /// Merges `new_cue` into existing `dst_id` (`webvtt_domnode_mergeCues`).
    pub fn merge_cues(&mut self, dst_id: usize, new_stop: VlcTick) {
        if let Some(entry) = self.get_mut(dst_id)
            && let WebvttNodePayload::Cue(cue) = &mut entry.payload
        {
            cue.nzstop = new_stop;
        }
    }

    /// Counts lines across all cues inside a region (`webvtt_region_CountLines`).
    pub fn region_count_lines(&self, region_id: usize) -> usize {
        let mut lines = 0usize;
        let mut cur = self.first_child(region_id);
        while let Some(id) = cur {
            if let Some(entry) = self.get(id) {
                if let WebvttNodePayload::Cue(cue) = &entry.payload {
                    lines += cue.lines;
                }
                cur = entry.next;
            } else {
                break;
            }
        }
        lines
    }

    /// Reduces a cue by one line (`webvtt_dom_cue_Reduced`). Returns remaining lines.
    pub fn cue_reduce_one_line(&mut self, cue_id: usize) -> usize {
        let current_lines = match self.get(cue_id).map(|e| &e.payload) {
            Some(WebvttNodePayload::Cue(c)) => c.lines,
            _ => return 0,
        };
        if current_lines < 1 {
            return 0;
        }

        let mut cur = self.first_child(cue_id);
        while let Some(id) = cur {
            let next = self.next_sibling(id);
            let split_rest = match self.get(id).map(|e| &e.payload) {
                Some(WebvttNodePayload::Text(t)) => {
                    t.text.as_deref().and_then(|s| s.find('\n').map(|pos| s[pos + 1..].to_string()))
                }
                _ => {
                    cur = next;
                    continue;
                }
            };
            if let Some(rest) = split_rest {
                if let Some(entry) = self.get_mut(id)
                    && let WebvttNodePayload::Text(t) = &mut entry.payload
                {
                    t.text = Some(rest);
                }
                if let Some(entry) = self.get_mut(cue_id)
                    && let WebvttNodePayload::Cue(c) = &mut entry.payload
                {
                    c.lines = c.lines.saturating_sub(1);
                    return c.lines;
                }
                return 0;
            } else if let Some(entry) = self.get_mut(id)
                && let WebvttNodePayload::Text(t) = &mut entry.payload
            {
                t.text = None;
            }
            cur = next;
        }

        match self.get(cue_id).map(|e| &e.payload) {
            Some(WebvttNodePayload::Cue(c)) => c.lines,
            _ => 0,
        }
    }

    /// Removes top-most line or cue from a region (`webvtt_region_Reduce`).
    pub fn region_reduce(&mut self, region_id: usize) -> bool {
        let first_cue = match self.first_child(region_id) {
            Some(id) => id,
            None => return false,
        };
        let (is_cue, lines, next_cue) = match self.get(first_cue) {
            Some(entry) => match &entry.payload {
                WebvttNodePayload::Cue(c) => (true, c.lines, entry.next),
                _ => (false, 0, None),
            },
            None => return false,
        };
        if !is_cue {
            return false;
        }
        if lines == 1 || self.cue_reduce_one_line(first_cue) < 1 {
            if let Some(reg) = self.get_mut(region_id) {
                reg.first_child = next_cue;
            }
            self.delete_subtree(first_cue);
            return true;
        }
        false
    }

    /// Adds a cue node to a region and enforces scroll/line limits (`webvtt_region_AddCue`).
    pub fn region_add_cue(&mut self, region_id: usize, cue_id: usize) {
        self.append_child(region_id, cue_id);
        let (scroll_up, max_scroll) = match self.get(region_id).map(|e| &e.payload) {
            Some(WebvttNodePayload::Region(r)) => (r.scroll_up, r.lines_max_scroll),
            _ => return,
        };

        loop {
            let lines = self.region_count_lines(region_id);
            if lines > 0
                && (lines > WEBVTT_REGION_LINES_COUNT || (scroll_up && lines > max_scroll))
            {
                if !self.region_reduce(region_id) {
                    break;
                }
            } else {
                break;
            }
        }
    }

    /// Removes cues whose `nzstop <= nztime` from `parent_id`'s children and nested regions
    /// (`ClearCuesByTime`).
    pub fn clear_cues_by_time(&mut self, parent_id: usize, nztime: VlcTick) {
        let mut prev: Option<usize> = None;
        let mut cur = self.first_child(parent_id);

        while let Some(id) = cur {
            let next = self.next_sibling(id);
            let kind = self.get(id).map(|e| e.payload.node_type());
            match kind {
                Some(WebvttNodeType::Cue) => {
                    let expired = match self.get(id).map(|e| &e.payload) {
                        Some(WebvttNodePayload::Cue(c)) => c.nzstop <= nztime,
                        _ => false,
                    };
                    if expired {
                        match prev {
                            None => {
                                if let Some(p) = self.get_mut(parent_id) {
                                    p.first_child = next;
                                }
                            }
                            Some(prev_id) => {
                                if let Some(pe) = self.get_mut(prev_id) {
                                    pe.next = next;
                                }
                            }
                        }
                        self.delete_subtree(id);
                        cur = next;
                        continue;
                    }
                }
                Some(WebvttNodeType::Region) => {
                    self.clear_cues_by_time(id, nztime);
                }
                _ => {}
            }
            prev = Some(id);
            cur = next;
        }
    }

    /// Looks up a region node by its `id` under `root_id` (`webvtt_region_GetByID`).
    pub fn get_region_by_id(&self, root_id: usize, target_id: &str) -> Option<usize> {
        let mut cur = self.first_child(root_id);
        while let Some(id) = cur {
            if let Some(entry) = self.get(id) {
                if let WebvttNodePayload::Region(r) = &entry.payload
                    && r.id.as_deref() == Some(target_id)
                {
                    return Some(id);
                }
                cur = entry.next;
            } else {
                break;
            }
        }
        None
    }

    /// Computes playback timestamp for a node (`webvtt_domnode_GetPlaybackTime`).
    pub fn get_playback_time(&self, mut node_id: Option<usize>, end: bool) -> VlcTick {
        while let Some(id) = node_id {
            if let Some(entry) = self.get(id) {
                match &entry.payload {
                    WebvttNodePayload::Tag(t) => {
                        if t.nzstart > -1 && !end {
                            return t.nzstart;
                        }
                    }
                    WebvttNodePayload::Cue(c) => {
                        return if end { c.nzstop } else { c.nzstart };
                    }
                    _ => {}
                }
                node_id = entry.parent;
            } else {
                break;
            }
        }
        VLC_TICK_INVALID
    }
}

// ---------------------------------------------------------------------------
// Parsing helpers: floats, percentages, timestamps, XML entities, tags
// ---------------------------------------------------------------------------

/// Parses a C-locale floating-point prefix, returning `(value, remaining_slice)`.
fn parse_float_prefix(s: &str) -> Option<(f32, &str)> {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }
    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }
    if !has_digits {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_digits = true;
            i += 1;
        }
        if !exp_digits {
            i = exp_start;
        }
    }

    let val = trimmed[..i].parse::<f32>().ok()?;
    Some((val, &trimmed[i..]))
}

/// Parses a `0%..=100%` value into normalized `0.0..=1.0` (`parse_percent`).
pub fn parse_percent(s: &str) -> Option<f32> {
    let (d, rest) = parse_float_prefix(s)?;
    if (0.0..=100.0).contains(&d) && rest.starts_with('%') {
        Some(d / 100.0)
    } else {
        None
    }
}

/// Parses a `"X%,Y%"` percentage pair into normalized `0.0..=1.0` coordinates
/// (`parse_percent_tuple`).
pub fn parse_percent_tuple(s: &str) -> Option<(f32, f32)> {
    let (a, rest_a) = parse_float_prefix(s)?;
    if !(0.0..=100.0).contains(&a) || !rest_a.starts_with('%') {
        return None;
    }
    let comma_idx = rest_a.find(',')?;
    let after_comma = &rest_a[comma_idx + 1..];
    let (b, rest_b) = parse_float_prefix(after_comma)?;
    if (0.0..=100.0).contains(&b) && rest_b.starts_with('%') {
        Some((a / 100.0, b / 100.0))
    } else {
        None
    }
}

/// Scans a WebVTT cue/tag timestamp (`mm:ss.fff` or `hh:mm:ss.fff`) (`webvtt_scan_time`).
pub fn webvtt_scan_time(s: &str) -> Option<VlcTick> {
    let s = s.trim_start();
    let dot_idx = s.find('.')?;
    let time_part = &s[..dot_idx];
    let ms_part = &s[dot_idx + 1..];
    if ms_part.len() < 3 || !ms_part.as_bytes()[..3].iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ms: i64 = ms_part[..3].parse().ok()?;
    let parts: Vec<&str> = time_part.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [m, sec] => {
            if m.len() > 2 || sec.len() > 2 {
                return None;
            }
            (0i64, m.parse::<i64>().ok()?, sec.parse::<i64>().ok()?)
        }
        [h, m, sec] => {
            if m.len() > 2 || sec.len() > 2 {
                return None;
            }
            (
                h.parse::<i64>().ok()?,
                m.parse::<i64>().ok()?,
                sec.parse::<i64>().ok()?,
            )
        }
        _ => return None,
    };

    if hours < 0 || minutes < 0 || seconds < 0 || ms < 0 {
        return None;
    }

    Some(vlc_tick_from_sec(hours * 3600 + minutes * 60 + seconds) + vlc_tick_from_ms(ms))
}

/// Decodes basic XML/HTML character entities (`vlc_xml_decode`).
pub fn xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';')
            && semi <= 12
        {
            let entity = &after[1..semi];
            let decoded = match entity {
                "amp" => Some('\u{0026}'),
                "lt" => Some('\u{003C}'),
                "gt" => Some('\u{003E}'),
                "quot" => Some('\u{0022}'),
                "apos" => Some('\u{0027}'),
                "nbsp" => Some('\u{00A0}'),
                "lrm" => Some('\u{200E}'),
                "rlm" => Some('\u{200F}'),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

/// Computes normalized cue bounding box from cue settings (`webvtt_get_cueboxrect`).
pub fn webvtt_get_cueboxrect(settings: &WebvttCueSettings) -> WebvttRect {
    let mut rect = WebvttRect::default();

    let line_offset = if !settings.line.is_auto {
        if settings.snap_to_lines {
            settings.line.value
                / (WEBVTT_REGION_LINES_COUNT as f32 * WEBVTT_LINE_TO_HEIGHT_RATIO)
        } else {
            settings.line.value
        }
    } else {
        1.0
    };

    let indent_anchor_position = if settings.position < 0.0 {
        match settings.align {
            WebvttAlign::Left => 0.0,
            WebvttAlign::Right => 1.0,
            _ => 0.5,
        }
    } else {
        settings.position
    };

    let alignment_on_indent_anchor = if settings.position_align == WebvttAlign::Auto {
        if settings.align == WebvttAlign::Left || settings.align == WebvttAlign::Right {
            settings.align
        } else {
            WebvttAlign::Center
        }
    } else {
        settings.position_align
    };

    let extent = if !settings.size.is_auto {
        settings.size.value
    } else {
        0.0
    };

    if settings.vertical == WebvttAlign::Auto {
        rect.y = if line_offset >= 0.0 {
            line_offset
        } else {
            1.0 + line_offset
        };
        rect.w = if extent != 0.0 { extent } else { 1.0 };

        if indent_anchor_position > 0.0 {
            if alignment_on_indent_anchor == WebvttAlign::Left
                || alignment_on_indent_anchor == WebvttAlign::Start
            {
                rect.x = indent_anchor_position;
                rect.w -= rect.x;
            } else if alignment_on_indent_anchor == WebvttAlign::Center {
                rect.x = indent_anchor_position - 0.5;
                rect.w = if rect.x >= 0.0 {
                    1.0 - rect.x
                } else {
                    1.0 + rect.x
                };
            }
        }
    } else {
        rect.x = if settings.vertical == WebvttAlign::Right {
            if line_offset >= 0.0 {
                1.0 - line_offset
            } else {
                -line_offset
            }
        } else if line_offset >= 0.0 {
            line_offset
        } else {
            1.0 + line_offset
        };
        rect.w = if extent >= 0.0 { extent } else { 1.0 };

        if settings.vertical == WebvttAlign::Left {
            rect.y = indent_anchor_position;
            rect.h = 1.0 - rect.y;
        } else {
            rect.y = 1.0 - indent_anchor_position;
            rect.h = 1.0 - rect.y;
        }
    }

    rect
}

/// Parses a single `key:value` cue setting tuple (`webvtt_cue_settings_ParseTuple`).
pub fn webvtt_cue_settings_parse_tuple(
    settings: &mut WebvttCueSettings,
    key: &str,
    value: &str,
) {
    match key {
        "vertical" => {
            settings.vertical = match value {
                "rl" => WebvttAlign::Right,
                "lr" => WebvttAlign::Left,
                _ => WebvttAlign::Auto,
            };
        }
        "line" => {
            settings.line.is_auto = false;
            if value.contains('%') {
                if let Some(pct) = parse_percent(value) {
                    settings.line.value = pct;
                }
                settings.snap_to_lines = false;
            } else if let Some((num, _)) = parse_float_prefix(value) {
                settings.line.value = num;
            } else {
                settings.line.value = 0.0;
            }

            if let Some((_, align)) = value.split_once(',') {
                settings.line_align = match align {
                    "center" => WebvttAlign::Center,
                    "end" => WebvttAlign::End,
                    _ => WebvttAlign::Start,
                };
            }
        }
        "position" => {
            if let Some(pct) = parse_percent(value) {
                settings.position = pct;
            }
            if let Some((_, align)) = value.split_once(',') {
                settings.position_align = match align {
                    "line-left" => WebvttAlign::Left,
                    "line-right" => WebvttAlign::Right,
                    "center" => WebvttAlign::Center,
                    _ => WebvttAlign::Auto,
                };
            }
        }
        "size" => {
            if let Some(pct) = parse_percent(value) {
                settings.size.value = pct;
            }
            settings.size.is_auto = false;
        }
        "region" => {
            settings.region = Some(value.to_string());
        }
        "align" => {
            settings.align = match value {
                "start" => WebvttAlign::Start,
                "end" => WebvttAlign::End,
                "left" => WebvttAlign::Left,
                "right" => WebvttAlign::Right,
                _ => WebvttAlign::Center,
            };
        }
        _ => {}
    }
}

/// Parses space-delimited cue settings string (`webvtt_cue_settings_Parse`).
pub fn webvtt_cue_settings_parse(settings: &mut WebvttCueSettings, raw: &str) {
    for tuple in raw.split(' ').filter(|s| !s.is_empty()) {
        if let Some((key, val)) = tuple.split_once(':')
            && !key.is_empty()
            && !val.is_empty()
        {
            webvtt_cue_settings_parse_tuple(settings, key, val);
        }
    }
}

/// Parses a single `key:value` region setting tuple (`webvtt_region_ParseTuple`).
pub fn webvtt_region_parse_tuple(region: &mut WebvttRegion, key: &str, value: &str) {
    match key {
        "id" => region.id = Some(value.to_string()),
        "width" => {
            if let Some(pct) = parse_percent(value) {
                region.width = pct;
            }
        }
        "regionanchor" => {
            if let Some((x, y)) = parse_percent_tuple(value) {
                region.anchor_x = x;
                region.anchor_y = y;
            }
        }
        "viewportanchor" => {
            if let Some((x, y)) = parse_percent_tuple(value) {
                region.viewport_anchor_x = x;
                region.viewport_anchor_y = y;
            }
        }
        "lines" => {
            if let Ok(i) = value.trim().parse::<i32>()
                && i > 0
            {
                region.lines_max_scroll = (i as usize).min(WEBVTT_REGION_LINES_COUNT);
            }
        }
        "scroll" => {
            region.scroll_up = value == "up";
        }
        _ => {}
    }
}

/// Parses a region header line (`webvtt_region_Parse`).
pub fn webvtt_region_parse(region: &mut WebvttRegion, line: &str) {
    for tuple in line.split(' ').filter(|s| !s.is_empty()) {
        if let Some((key, val)) = tuple.split_once(':')
            && !key.is_empty()
            && !val.is_empty()
        {
            webvtt_region_parse_tuple(region, key, val);
        }
    }
}

fn is_end_tag(tag_slice: &str) -> bool {
    tag_slice.as_bytes().get(1) == Some(&b'/')
}

/// Finds the byte range `(start, end_inclusive)` of the next valid `<...>` tag
/// (`FindNextTag`).
fn find_next_tag(s: &str) -> Option<(usize, usize)> {
    let start = s.find('<')?;
    let rel_end = s[start + 1..].find('>')?;
    let end = start + 1 + rel_end;
    let tag_size = end - start + 1;
    if tag_size <= 3 && (tag_size < 2 || is_end_tag(&s[start..=end])) {
        return None;
    }
    Some((start, end))
}

/// Splits `<tag attrs>` or `</tag>` into `(tag_name, attrs)` (`SplitTag`).
fn split_tag(tag_inner: &str) -> (&str, &str) {
    let mut s = tag_inner;
    if let Some(stripped) = s.strip_prefix("</") {
        s = stripped;
    } else if let Some(stripped) = s.strip_prefix('<') {
        s = stripped;
    }
    if let Some(stripped) = s.strip_suffix('>') {
        s = stripped;
    }

    let bytes = s.as_bytes();
    let mut name_end = 0;
    if bytes.first().is_some_and(|b| b.is_ascii_alphabetic()) {
        while name_end < bytes.len() && bytes[name_end].is_ascii_alphanumeric() {
            name_end += 1;
        }
    }
    let name = &s[..name_end];
    let mut attr_start = name_end;
    while attr_start < bytes.len() && bytes[attr_start].is_ascii_whitespace() {
        attr_start += 1;
    }
    (name, &s[attr_start..])
}

fn count_newlines(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'\n').count()
}

/// Parses cue payload text into DOM `Text` and `Tag` child nodes under `cue_id`
/// (`CreateDomNodes` + `ProcessCue`).
pub fn create_dom_nodes(dom: &mut WebvttDom, cue_id: usize, text: &str) -> usize {
    let mut lines: usize = 0;
    let mut rest = text;
    let mut current_parent: usize = cue_id;

    while !rest.is_empty() {
        if let Some((tag_start, tag_end)) = find_next_tag(rest) {
            if tag_start > 0 {
                let decoded = xml_decode(&rest[..tag_start]);
                lines += if lines == 0 { 1 } else { 0 } + count_newlines(&decoded);
                let txt_id = dom.alloc(
                    Some(current_parent),
                    WebvttNodePayload::Text(WebvttDomText {
                        text: Some(decoded),
                    }),
                );
                dom.append_child(current_parent, txt_id);
            }

            let tag_slice = &rest[tag_start..=tag_end];
            if !is_end_tag(tag_slice) {
                let (name, attrs) = split_tag(tag_slice);
                let tag_name = xml_decode(name);
                let attrs_opt = if !attrs.is_empty() {
                    Some(xml_decode(attrs))
                } else {
                    None
                };
                let nzstart = attrs_opt
                    .as_deref()
                    .filter(|a| a.as_bytes().first().is_some_and(|b| b.is_ascii_digit()))
                    .and_then(webvtt_scan_time)
                    .unwrap_or(-1);

                let tag_id = dom.alloc(
                    Some(current_parent),
                    WebvttNodePayload::Tag(WebvttDomTag {
                        nzstart,
                        tag: Some(tag_name),
                        attrs: attrs_opt,
                        css_style: None,
                    }),
                );
                dom.append_child(current_parent, tag_id);
                current_parent = tag_id;
            } else if current_parent != cue_id {
                let (name, _) = split_tag(tag_slice);
                let tag_name = xml_decode(name);
                if let Some(matched) = dom.get_parent_by_tag(Some(current_parent), &tag_name) {
                    current_parent = dom.parent(matched).unwrap_or(cue_id);
                } else {
                    current_parent = cue_id;
                }
            } else {
                break;
            }

            rest = &rest[tag_end + 1..];
        } else {
            let decoded = xml_decode(rest);
            lines += if lines == 0 { 1 } else { 0 } + count_newlines(&decoded);
            let txt_id = dom.alloc(
                Some(current_parent),
                WebvttNodePayload::Text(WebvttDomText {
                    text: Some(decoded),
                }),
            );
            dom.append_child(current_parent, txt_id);
            break;
        }
    }

    lines
}

// ---------------------------------------------------------------------------
// CSS Selector Matching & Rule Application
// ---------------------------------------------------------------------------

fn match_attribute(attr: &str, lookup: &str, match_kind: VlcCssMatch) -> bool {
    match match_kind {
        VlcCssMatch::Equals => attr == lookup,
        VlcCssMatch::Includes => {
            if let Some(pos) = attr.find(lookup) {
                let before_ok = pos == 0 || attr.as_bytes()[pos - 1].is_ascii_whitespace();
                let after = &attr[pos + lookup.len()..];
                let after_ok = after.is_empty()
                    || after.as_bytes().first().is_some_and(|b| b.is_ascii_whitespace());
                before_ok && after_ok
            } else {
                false
            }
        }
        VlcCssMatch::DashMatch => {
            if let Some(after) = attr.strip_prefix(lookup) {
                after.is_empty()
                    || after.as_bytes().first().is_some_and(|b| !b.is_ascii_alphanumeric())
            } else {
                false
            }
        }
        VlcCssMatch::BeginsWith => attr.starts_with(lookup),
        VlcCssMatch::EndsWith => attr.ends_with(lookup),
        VlcCssMatch::Contains => attr.contains(lookup),
    }
}

fn match_class(dom: &WebvttDom, node_id: usize, class_name: &str) -> bool {
    if class_name.is_empty() {
        return false;
    }
    let Some(entry) = dom.get(node_id) else {
        return false;
    };
    let WebvttNodePayload::Tag(tag) = &entry.payload else {
        return false;
    };
    let Some(attrs) = tag.attrs.as_deref() else {
        return false;
    };
    let bytes = attrs.as_bytes();
    let mut offset = 0;
    while let Some(pos) = attrs[offset..].find(class_name) {
        let abs = offset + pos;
        let preceded_by_dot = abs > 0 && bytes[abs - 1] == b'.';
        let next_idx = abs + class_name.len();
        let boundary_ok = next_idx >= bytes.len() || !bytes[next_idx].is_ascii_alphanumeric();
        if preceded_by_dot && boundary_ok {
            return true;
        }
        offset = abs
            + attrs[abs..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
    }
    false
}

fn match_id(dom: &WebvttDom, node_id: usize, id_name: &str) -> bool {
    let target = id_name.strip_prefix('#').unwrap_or(id_name);
    let Some(entry) = dom.get(node_id) else {
        return false;
    };
    match &entry.payload {
        WebvttNodePayload::Region(r) => r.id.as_deref() == Some(target),
        WebvttNodePayload::Cue(c) => c.id.as_deref() == Some(target),
        _ => false,
    }
}

fn match_tag(dom: &WebvttDom, node_id: usize, tag_name: &str) -> bool {
    let Some(entry) = dom.get(node_id) else {
        return false;
    };
    let WebvttNodePayload::Tag(t) = &entry.payload else {
        return false;
    };
    if tag_name == "video" && entry.parent.is_some() {
        return false;
    }
    t.tag.as_deref() == Some(tag_name)
}

fn match_pseudo_class(
    dom: &WebvttDom,
    node_id: usize,
    pseudo: &str,
    nzplaybacktime: VlcTick,
) -> bool {
    if pseudo == "past" || pseudo == "future" {
        let nzstart = dom.get_playback_time(Some(node_id), false);
        if pseudo == "past" {
            nzstart < nzplaybacktime
        } else {
            nzstart > nzplaybacktime
        }
    } else {
        false
    }
}

fn match_pseudo_element(dom: &WebvttDom, node_id: usize, pseudo: &str) -> bool {
    match (dom.get(node_id).map(|e| e.payload.node_type()), pseudo) {
        (Some(WebvttNodeType::Cue), "cue") => true,
        (Some(WebvttNodeType::Region), "cue-region") => true,
        _ => false,
    }
}

fn match_attribute_selector(
    dom: &WebvttDom,
    node_id: usize,
    attr_name: &str,
    match_sel: Option<&VlcCssSelector>,
) -> bool {
    let Some(sel) = match_sel else {
        return false;
    };
    let Some(entry) = dom.get(node_id) else {
        return false;
    };
    let WebvttNodePayload::Tag(tag) = &entry.payload else {
        return false;
    };
    let (Some(tag_str), Some(attrs)) = (tag.tag.as_deref(), tag.attrs.as_deref()) else {
        return false;
    };

    if (tag_str == "v" && attr_name == "voice") || (tag_str == "lang" && attr_name == "lang") {
        let mut attr_start: Option<&str> = None;
        for (idx, ch) in attrs.char_indices() {
            if ch.is_ascii_whitespace() {
                attr_start = Some(&attrs[idx + ch.len_utf8()..]);
            } else if attr_start.is_some() {
                break;
            }
        }
        let target = match attr_start {
            Some(s) if !s.is_empty() => s,
            _ => attrs,
        };
        return match_attribute(target, &sel.name, sel.match_kind);
    }
    false
}

fn match_type(
    dom: &WebvttDom,
    node_id: usize,
    sel: &VlcCssSelector,
    nzplaybacktime: VlcTick,
) -> bool {
    match sel.kind {
        VlcCssSelectorType::Simple => match_tag(dom, node_id, &sel.name),
        VlcCssSelectorType::PseudoClass => {
            match_pseudo_class(dom, node_id, &sel.name, nzplaybacktime)
        }
        VlcCssSelectorType::PseudoElement => match_pseudo_element(dom, node_id, &sel.name),
        VlcCssSelectorType::SpecifierId => match_id(dom, node_id, &sel.name),
        VlcCssSelectorType::SpecifierClass => match_class(dom, node_id, &sel.name),
        VlcCssSelectorType::SpecifierAttrib => {
            match_attribute_selector(dom, node_id, &sel.name, sel.match_sel.as_deref())
        }
    }
}

fn select_child_nodes_in_tree(
    dom: &WebvttDom,
    parent_id: usize,
    sel: &VlcCssSelector,
    max_depth: usize,
    nzplaybacktime: VlcTick,
    results: &mut Vec<usize>,
) {
    if max_depth == 0 {
        return;
    }
    let mut cur = dom.first_child(parent_id);
    while let Some(child_id) = cur {
        select_nodes_in_tree(dom, child_id, sel, max_depth - 1, nzplaybacktime, results);
        cur = dom.next_sibling(child_id);
    }
}

fn select_nodes_by_specifier(
    dom: &WebvttDom,
    node_id: usize,
    spec: &VlcCssSelector,
    nzplaybacktime: VlcTick,
    results: &mut Vec<usize>,
) {
    match spec.combinator {
        VlcCssRelation::Descendent => {
            select_child_nodes_in_tree(dom, node_id, spec, WEBVTT_MAX_DEPTH, nzplaybacktime, results);
        }
        VlcCssRelation::DirectAdjacent => {
            let mut adj = dom.next_sibling(node_id);
            while let Some(adj_id) = adj {
                select_child_nodes_in_tree(dom, adj_id, spec, 1, nzplaybacktime, results);
                adj = dom.next_sibling(adj_id);
            }
        }
        VlcCssRelation::IndirectAdjacent => {
            if let Some(parent_id) = dom.parent(node_id) {
                let mut adj = dom.first_child(parent_id);
                while let Some(adj_id) = adj {
                    if adj_id == node_id {
                        break;
                    }
                    select_child_nodes_in_tree(dom, adj_id, spec, 1, nzplaybacktime, results);
                    adj = dom.next_sibling(adj_id);
                }
            }
        }
        VlcCssRelation::Child => {
            select_child_nodes_in_tree(dom, node_id, spec, 1, nzplaybacktime, results);
        }
        VlcCssRelation::SelfRel => {
            select_nodes_in_tree(dom, node_id, spec, WEBVTT_MAX_DEPTH, nzplaybacktime, results);
        }
    }
}

fn select_nodes_in_tree(
    dom: &WebvttDom,
    node_id: usize,
    sel: &VlcCssSelector,
    max_depth: usize,
    nzplaybacktime: VlcTick,
    results: &mut Vec<usize>,
) {
    if match_type(dom, node_id, sel, nzplaybacktime) {
        if let Some(first_spec) = sel.specifiers.first() {
            select_nodes_by_specifier(dom, node_id, first_spec, nzplaybacktime, results);
        } else {
            results.push(node_id);
        }
    }
    if max_depth > 0 {
        select_child_nodes_in_tree(dom, node_id, sel, max_depth - 1, nzplaybacktime, results);
    }
}

fn select_rule_nodes(
    dom: &WebvttDom,
    root_id: usize,
    rule: &VlcCssRule,
    nzplaybacktime: VlcTick,
) -> Vec<usize> {
    let mut results = Vec::new();
    let Some(root_entry) = dom.get(root_id) else {
        return results;
    };
    if root_entry.payload.node_type() != WebvttNodeType::Tag {
        return results;
    }

    for sel in &rule.selectors {
        let mut cur = dom.first_child(root_id);
        while let Some(node_id) = cur {
            select_nodes_in_tree(dom, node_id, sel, WEBVTT_MAX_DEPTH, nzplaybacktime, &mut results);
            cur = dom.next_sibling(node_id);
        }
    }
    results
}

fn parse_css_color(val: &str) -> Option<u32> {
    let v = val.trim();
    if let Some(hex) = v.strip_prefix('#') {
        if hex.len() == 6 {
            return u32::from_str_radix(hex, 16).ok();
        }
        if hex.len() == 3 {
            let r = u32::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u32::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u32::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some((r << 16) | (g << 8) | b);
        }
    }
    let lower = v.to_ascii_lowercase();
    CEA_COLORS
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, c)| *c)
}

fn fill_style_from_css_declaration(decl: &VlcCssDeclaration, style: &mut TextStyle) {
    let prop = decl.property.trim().to_ascii_lowercase();
    let val = decl.value.trim();
    match prop.as_str() {
        "color" => {
            if let Some(color) = parse_css_color(val) {
                style.font_color = color;
                style.features |= STYLE_HAS_FONT_COLOR;
            }
        }
        "background-color" | "background" => {
            if let Some(color) = parse_css_color(val) {
                style.background_color = color;
                style.background_alpha = STYLE_ALPHA_OPAQUE;
                style.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;
                style.style_flags |= STYLE_BACKGROUND;
                style.features |= STYLE_HAS_FLAGS;
            }
        }
        "font-weight" => {
            if val.eq_ignore_ascii_case("bold") || val == "700" {
                style.style_flags |= STYLE_BOLD;
                style.features |= STYLE_HAS_FLAGS;
            }
        }
        "font-style" => {
            if val.eq_ignore_ascii_case("italic") || val.eq_ignore_ascii_case("oblique") {
                style.style_flags |= STYLE_ITALIC;
                style.features |= STYLE_HAS_FLAGS;
            }
        }
        "text-decoration" => {
            if val.to_ascii_lowercase().contains("underline") {
                style.style_flags |= STYLE_UNDERLINE;
                style.features |= STYLE_HAS_FLAGS;
            }
            if val.to_ascii_lowercase().contains("line-through") {
                style.style_flags |= STYLE_STRIKEOUT;
                style.features |= STYLE_HAS_FLAGS;
            }
        }
        "font-family" => {
            let clean = val.trim_matches(|c| c == '"' || c == '\'');
            if !clean.is_empty() {
                style.fontname = Some(clean.to_string());
            }
        }
        _ => {}
    }
}

fn apply_css_rules(
    dom: &mut WebvttDom,
    root_id: usize,
    rules: &[VlcCssRule],
    nzplaybacktime: VlcTick,
) {
    for rule in rules {
        let matched = select_rule_nodes(dom, root_id, rule, nzplaybacktime);
        for decl in &rule.declarations {
            for &node_id in &matched {
                if !dom.supports_css_style(node_id) {
                    continue;
                }
                let mut style = dom
                    .get_css_style(node_id)
                    .cloned()
                    .unwrap_or_else(|| TextStyle::new(STYLE_NO_DEFAULTS));
                fill_style_from_css_declaration(decl, &mut style);
                dom.set_css_style(node_id, Some(style));
            }
        }
    }
}

/// Computes merged `TextStyle` walking up from a DOM leaf (`ComputeStyle`).
pub fn compute_style(dom: &WebvttDom, leaf_id: usize, has_css_rules: bool) -> Option<TextStyle> {
    let mut style: Option<TextStyle> = None;
    let mut default_style: Option<TextStyle> = None;
    let mut tag_time: VlcTick = -1;
    let mut current = Some(leaf_id);

    while let Some(node_id) = current {
        let Some(entry) = dom.get(node_id) else {
            break;
        };
        let mut no_override = false;

        match &entry.payload {
            WebvttNodePayload::Cue(_) => {
                if tag_time > -1 {
                    no_override = true;
                }
            }
            WebvttNodePayload::Tag(tagnode) => {
                if tagnode.nzstart > -1 {
                    if tag_time == -1 {
                        tag_time = tagnode.nzstart;
                    } else {
                        current = entry.parent;
                        continue;
                    }
                }
                if let Some(tag) = tagnode.tag.as_deref() {
                    match tag {
                        "b" => {
                            let s = style.get_or_insert_with(|| TextStyle::new(STYLE_NO_DEFAULTS));
                            s.style_flags |= STYLE_BOLD;
                            s.features |= STYLE_HAS_FLAGS;
                        }
                        "i" => {
                            let s = style.get_or_insert_with(|| TextStyle::new(STYLE_NO_DEFAULTS));
                            s.style_flags |= STYLE_ITALIC;
                            s.features |= STYLE_HAS_FLAGS;
                        }
                        "u" => {
                            let s = style.get_or_insert_with(|| TextStyle::new(STYLE_NO_DEFAULTS));
                            s.style_flags |= STYLE_UNDERLINE;
                            s.features |= STYLE_HAS_FLAGS;
                        }
                        "v" => {
                            if !has_css_rules
                                && let Some(attrs) = tagnode.attrs.as_deref()
                            {
                                let s = style
                                    .get_or_insert_with(|| TextStyle::new(STYLE_NO_DEFAULTS));
                                let mut a: u32 = 0;
                                for b in attrs.bytes() {
                                    a = (a << 3) ^ u32::from(b);
                                }
                                s.font_color = (0x7F7F7F | a) & 0xFFFFFF;
                                s.features |= STYLE_HAS_FONT_COLOR;
                            }
                        }
                        "c" => {
                            if let Some(attrs) = tagnode.attrs.as_deref() {
                                for tok in attrs.split('.').filter(|t| !t.is_empty()) {
                                    let (is_bg, class_name) = if let Some(rest) = tok.strip_prefix("bg_")
                                    {
                                        (true, rest)
                                    } else {
                                        (false, tok)
                                    };
                                    if let Some((_, color)) =
                                        CEA_COLORS.iter().find(|(name, _)| *name == class_name)
                                    {
                                        let d = default_style.get_or_insert_with(|| {
                                            TextStyle::new(STYLE_NO_DEFAULTS)
                                        });
                                        if is_bg {
                                            d.background_color = *color;
                                            d.background_alpha = STYLE_ALPHA_OPAQUE;
                                            d.features |= STYLE_HAS_BACKGROUND_COLOR
                                                | STYLE_HAS_BACKGROUND_ALPHA
                                                | STYLE_HAS_FLAGS;
                                            d.style_flags |= STYLE_BACKGROUND;
                                        } else {
                                            d.font_color = *color;
                                            d.features |= STYLE_HAS_FONT_COLOR;
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }

        if let Some(node_style) = dom.get_css_style(node_id) {
            if let Some(s) = style.as_mut() {
                s.merge(node_style, false);
            } else if !no_override {
                style = Some(node_style.clone());
            }
        }

        if let Some(dflt) = default_style.take() {
            if let Some(s) = style.as_mut() {
                s.merge(&dflt, false);
            } else {
                style = Some(dflt);
            }
        }

        current = entry.parent;
    }

    style
}

/// Computes `SUBPICTURE_ALIGN_*` horizontal cue alignment (`GetCueTextAlignment`).
pub fn get_cue_text_alignment(cue: &WebvttDomCue) -> i32 {
    match cue.settings.align {
        WebvttAlign::Left => SUBPICTURE_ALIGN_LEFT,
        WebvttAlign::Right => SUBPICTURE_ALIGN_RIGHT,
        WebvttAlign::Start => {
            if cue.settings.vertical == WebvttAlign::Right {
                SUBPICTURE_ALIGN_RIGHT
            } else {
                SUBPICTURE_ALIGN_LEFT
            }
        }
        WebvttAlign::End => {
            if cue.settings.vertical == WebvttAlign::Right {
                SUBPICTURE_ALIGN_LEFT
            } else {
                SUBPICTURE_ALIGN_RIGHT
            }
        }
        _ => 0,
    }
}

fn convert_ruby_node_to_segment(dom: &WebvttDom, first_child: Option<usize>) -> Option<TextSegment> {
    let mut ruby_entries: Vec<TextSegmentRuby> = Vec::new();
    let mut base_text: Option<&str> = None;
    let mut cur = first_child;

    while let Some(node_id) = cur {
        let Some(entry) = dom.get(node_id) else {
            break;
        };
        match &entry.payload {
            WebvttNodePayload::Text(t) => {
                base_text = t.text.as_deref();
            }
            WebvttNodePayload::Tag(tag) => {
                if tag.tag.as_deref() == Some("rt")
                    && let Some(rt_child) = entry.first_child
                    && let Some(rt_entry) = dom.get(rt_child)
                    && let WebvttNodePayload::Text(rt_txt) = &rt_entry.payload
                    && let (Some(base), Some(rt)) = (base_text, rt_txt.text.as_deref())
                {
                    ruby_entries.push(TextSegmentRuby {
                        base: base.to_string(),
                        rt: rt.to_string(),
                    });
                }
                base_text = None;
            }
            _ => {}
        }
        cur = entry.next;
    }

    TextSegment::from_ruby(ruby_entries)
}

fn convert_nodes_to_segments(
    dom: &WebvttDom,
    has_css_rules: bool,
    first_node: Option<usize>,
    depth: usize,
    out: &mut Vec<TextSegment>,
) {
    if depth > MAX_TIMED_NODE_SEGMENTS_RECURSION {
        return;
    }
    let mut cur = first_node;
    while let Some(node_id) = cur {
        let Some(entry) = dom.get(node_id) else {
            break;
        };
        match &entry.payload {
            WebvttNodePayload::Text(t) => {
                if let Some(txt) = t.text.as_deref() {
                    let mut seg = TextSegment::new(txt);
                    seg.style = compute_style(dom, node_id, has_css_rules);
                    out.push(seg);
                }
            }
            WebvttNodePayload::Tag(tag) => {
                if tag.tag.as_deref() == Some("ruby") {
                    if let Some(ruby_seg) = convert_ruby_node_to_segment(dom, entry.first_child) {
                        out.push(ruby_seg);
                    }
                } else {
                    convert_nodes_to_segments(
                        dom,
                        has_css_rules,
                        entry.first_child,
                        depth + 1,
                        out,
                    );
                }
            }
            _ => {}
        }
        cur = entry.next;
    }
}

fn chain_cue_segments(cue: &WebvttDomCue, mut new_segments: Vec<TextSegment>, out: &mut Vec<TextSegment>) {
    if new_segments.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push(TextSegment::new("\n"));
    }
    if cue.settings.vertical == WebvttAlign::Left {
        out.push(TextSegment::new("\u{2067}"));
    }
    out.append(&mut new_segments);
    if cue.settings.vertical == WebvttAlign::Left {
        out.push(TextSegment::new("\u{2069}"));
    }
}

fn convert_cues_to_segments(
    dom: &WebvttDom,
    has_css_rules: bool,
    nzstart: VlcTick,
    first_cue: Option<usize>,
) -> Vec<TextSegment> {
    let mut segments = Vec::new();
    let mut cur = first_cue;
    while let Some(cue_id) = cur {
        let Some(entry) = dom.get(cue_id) else {
            break;
        };
        if let WebvttNodePayload::Cue(cue) = &entry.payload
            && cue.nzstart <= nzstart
            && cue.nzstop > nzstart
        {
            let mut cue_segs = Vec::new();
            convert_nodes_to_segments(dom, has_css_rules, entry.first_child, 0, &mut cue_segs);
            chain_cue_segments(cue, cue_segs, &mut segments);
        }
        cur = entry.next;
    }
    segments
}

fn get_timed_tags(
    dom: &WebvttDom,
    first_node: Option<usize>,
    nzstart: VlcTick,
    nzstop: VlcTick,
    times: &mut Vec<VlcTick>,
    depth: usize,
) {
    if depth > MAX_TIMED_TAGS_RECURSION {
        return;
    }
    let mut cur = first_node;
    while let Some(node_id) = cur {
        let Some(entry) = dom.get(node_id) else {
            break;
        };
        match &entry.payload {
            WebvttNodePayload::Tag(tag) => {
                if tag.nzstart > -1 && tag.nzstart >= nzstart && tag.nzstart < nzstop {
                    times.push(tag.nzstart);
                }
                get_timed_tags(dom, entry.first_child, nzstart, nzstop, times, depth + 1);
            }
            WebvttNodePayload::Region(_) | WebvttNodePayload::Cue(_) => {
                get_timed_tags(dom, entry.first_child, nzstart, nzstop, times, depth + 1);
            }
            WebvttNodePayload::Text(_) => {}
        }
        cur = entry.next;
    }
}

// ---------------------------------------------------------------------------
// Minimal MP4 box iterator (`mp4_box_iterator_t` from `demux/mp4/minibox.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone)]
struct Mp4Box<'a> {
    box_type: VlcFourcc,
    payload: &'a [u8],
}

struct Mp4BoxIterator<'a> {
    buf: &'a [u8],
}

impl<'a> Mp4BoxIterator<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf }
    }
}

impl<'a> Iterator for Mp4BoxIterator<'a> {
    type Item = Mp4Box<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.buf.len() <= 8 {
            return None;
        }
        let size = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        let box_type = VlcFourcc::from_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]);
        if size >= 8 && size <= self.buf.len() {
            let payload = &self.buf[8..size];
            self.buf = &self.buf[size..];
            Some(Mp4Box { box_type, payload })
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// WebVTT CSS & Header Extradata Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ExtradataSection {
    Undefined,
    Style,
    Region,
    Note,
    Cues,
}

fn parse_simple_css_block(css_text: &str) -> Vec<VlcCssRule> {
    let mut rules = Vec::new();
    let mut rest = css_text;
    while let Some(open_brace) = rest.find('{') {
        let Some(close_brace) = rest[open_brace + 1..].find('}') else {
            break;
        };
        let selector_raw = rest[..open_brace].trim();
        let body_raw = rest[open_brace + 1..open_brace + 1 + close_brace].trim();
        rest = &rest[open_brace + 1 + close_brace + 1..];

        let mut selectors = Vec::new();
        for part in selector_raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(sel) = parse_css_selector_text(part) {
                selectors.push(sel);
            }
        }
        if selectors.is_empty() {
            continue;
        }

        let mut declarations = Vec::new();
        for decl in body_raw.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((prop, val)) = decl.split_once(':') {
                declarations.push(VlcCssDeclaration {
                    property: prop.trim().to_string(),
                    value: val.trim().to_string(),
                });
            }
        }

        if !declarations.is_empty() {
            rules.push(VlcCssRule {
                selectors,
                declarations,
            });
        }
    }
    rules
}

fn parse_css_selector_text(sel: &str) -> Option<VlcCssSelector> {
    let s = sel.trim();
    if let Some(rest) = s.strip_prefix("::cue(").and_then(|x| x.strip_suffix(')')) {
        let inner = rest.trim();
        let child = if let Some(cls) = inner.strip_prefix('.') {
            VlcCssSelector {
                name: cls.to_string(),
                kind: VlcCssSelectorType::SpecifierClass,
                combinator: VlcCssRelation::Descendent,
                match_kind: VlcCssMatch::Equals,
                match_sel: None,
                specifiers: Vec::new(),
            }
        } else if let Some(id) = inner.strip_prefix('#') {
            VlcCssSelector {
                name: id.to_string(),
                kind: VlcCssSelectorType::SpecifierId,
                combinator: VlcCssRelation::Descendent,
                match_kind: VlcCssMatch::Equals,
                match_sel: None,
                specifiers: Vec::new(),
            }
        } else {
            VlcCssSelector {
                name: inner.to_string(),
                kind: VlcCssSelectorType::Simple,
                combinator: VlcCssRelation::Descendent,
                match_kind: VlcCssMatch::Equals,
                match_sel: None,
                specifiers: Vec::new(),
            }
        };
        return Some(VlcCssSelector {
            name: "cue".to_string(),
            kind: VlcCssSelectorType::PseudoElement,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: vec![child],
        });
    }
    if s == "::cue" {
        return Some(VlcCssSelector {
            name: "cue".to_string(),
            kind: VlcCssSelectorType::PseudoElement,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: Vec::new(),
        });
    }
    if s == "::cue-region" {
        return Some(VlcCssSelector {
            name: "cue-region".to_string(),
            kind: VlcCssSelectorType::PseudoElement,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: Vec::new(),
        });
    }
    if let Some(cls) = s.strip_prefix('.') {
        return Some(VlcCssSelector {
            name: cls.to_string(),
            kind: VlcCssSelectorType::SpecifierClass,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: Vec::new(),
        });
    }
    if let Some(id) = s.strip_prefix('#') {
        return Some(VlcCssSelector {
            name: id.to_string(),
            kind: VlcCssSelectorType::SpecifierId,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: Vec::new(),
        });
    }
    if !s.is_empty() {
        return Some(VlcCssSelector {
            name: s.to_string(),
            kind: VlcCssSelectorType::Simple,
            combinator: VlcCssRelation::SelfRel,
            match_kind: VlcCssMatch::Equals,
            match_sel: None,
            specifiers: Vec::new(),
        });
    }
    None
}

// ---------------------------------------------------------------------------
// WebvttDecoder (`decoder_sys_t` + `webvtt_OpenDecoder` / `DecodeBlock` / `Flush`)
// ---------------------------------------------------------------------------

/// Stateful WebVTT ISOBMFF subtitle decoder (`subsvtt.c`).
#[derive(Debug)]
pub struct WebvttDecoder {
    dom: WebvttDom,
    root_id: usize,
    css_rules: Vec<VlcCssRule>,
}

impl WebvttDecoder {
    /// Opens and initializes a WebVTT decoder (`webvtt_OpenDecoder`).
    pub fn open(codec: VlcFourcc, extradata: &[u8]) -> VlcResult<Self> {
        if codec != VLC_CODEC_WEBVTT {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {codec} for WebVTT decoder"
            )));
        }
        let mut dom = WebvttDom::new();
        let root_id = dom.alloc(
            None,
            WebvttNodePayload::Tag(WebvttDomTag {
                nzstart: -1,
                tag: Some("video".to_string()),
                attrs: None,
                css_style: None,
            }),
        );

        let mut decoder = Self {
            dom,
            root_id,
            css_rules: Vec::new(),
        };

        if !extradata.is_empty() {
            decoder.load_extradata(extradata);
        }

        Ok(decoder)
    }

    /// Returns a reference to the underlying DOM tree.
    pub fn dom(&self) -> &WebvttDom {
        &self.dom
    }

    /// Returns the root `"video"` DOM node ID.
    pub fn root_id(&self) -> usize {
        self.root_id
    }

    /// Returns parsed CSS rules from extradata `STYLE` blocks.
    pub fn css_rules(&self) -> &[VlcCssRule] {
        &self.css_rules
    }

    /// Flushes all active cues (`Flush`).
    pub fn flush(&mut self) {
        self.dom.clear_cues_by_time(self.root_id, VlcTick::MAX);
    }

    /// Parses WebVTT header extradata (`REGION` and `STYLE` blocks) (`LoadExtradata` + `ParserHeaderHandler`).
    pub fn load_extradata(&mut self, extradata: &[u8]) {
        let text = String::from_utf8_lossy(extradata);
        let mut section = ExtradataSection::Undefined;
        let mut current_region: Option<WebvttRegion> = None;
        let mut css_buf = String::new();

        let commit_pending =
            |dom: &mut WebvttDom,
             root_id: usize,
             css_rules: &mut Vec<VlcCssRule>,
             region: &mut Option<WebvttRegion>,
             css: &mut String| {
                if let Some(reg) = region.take()
                    && reg.id.is_some()
                {
                    let reg_id = dom.alloc(Some(root_id), WebvttNodePayload::Region(reg));
                    dom.append_child(root_id, reg_id);
                }
                if !css.is_empty() {
                    css_rules.extend(parse_simple_css_block(css));
                    css.clear();
                }
            };

        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches('\r');
            let clean = line.strip_prefix('\u{FEFF}').unwrap_or(line);

            if clean.is_empty() {
                commit_pending(
                    &mut self.dom,
                    self.root_id,
                    &mut self.css_rules,
                    &mut current_region,
                    &mut css_buf,
                );
                section = ExtradataSection::Cues;
                continue;
            }

            if section == ExtradataSection::Undefined {
                if clean.starts_with("WEBVTT") {
                    continue;
                }
                section = ExtradataSection::Cues;
            }

            if clean == "REGION" || clean.starts_with("REGION ") {
                commit_pending(
                    &mut self.dom,
                    self.root_id,
                    &mut self.css_rules,
                    &mut current_region,
                    &mut css_buf,
                );
                section = ExtradataSection::Region;
                current_region = Some(WebvttRegion::default());
                if let Some(inline_settings) = clean.strip_prefix("REGION ")
                    && let Some(reg) = current_region.as_mut()
                {
                    webvtt_region_parse(reg, inline_settings);
                }
                continue;
            }

            if clean == "STYLE" || clean.starts_with("STYLE ") {
                commit_pending(
                    &mut self.dom,
                    self.root_id,
                    &mut self.css_rules,
                    &mut current_region,
                    &mut css_buf,
                );
                section = ExtradataSection::Style;
                continue;
            }

            if clean == "NOTE" || clean.starts_with("NOTE ") {
                commit_pending(
                    &mut self.dom,
                    self.root_id,
                    &mut self.css_rules,
                    &mut current_region,
                    &mut css_buf,
                );
                section = ExtradataSection::Note;
                continue;
            }

            match section {
                ExtradataSection::Region => {
                    if let Some(reg) = current_region.as_mut() {
                        webvtt_region_parse(reg, clean);
                    }
                }
                ExtradataSection::Style => {
                    css_buf.push_str(clean);
                    css_buf.push('\n');
                }
                _ => {}
            }
        }

        commit_pending(
            &mut self.dom,
            self.root_id,
            &mut self.css_rules,
            &mut current_region,
            &mut css_buf,
        );
    }

    /// Parses ISOBMFF `vttc`/`vttx` boxes into DOM cues (`ProcessISOBMFF`).
    pub fn process_isobmff(&mut self, buffer: &[u8], nzstart: VlcTick, nzstop: VlcTick) {
        for top_box in Mp4BoxIterator::new(buffer) {
            if top_box.box_type != ATOM_VTTC && top_box.box_type != ATOM_VTTX {
                continue;
            }

            let mut cue = WebvttDomCue::new(nzstart, nzstop);
            let mut payload_text: Option<String> = None;

            for sub_box in Mp4BoxIterator::new(top_box.payload) {
                let txt = String::from_utf8_lossy(sub_box.payload).into_owned();
                if sub_box.box_type == ATOM_IDEN {
                    cue.id = Some(txt);
                } else if sub_box.box_type == ATOM_STTG {
                    cue.raw_settings = Some(txt.clone());
                    webvtt_cue_settings_parse(&mut cue.settings, &txt);
                } else if sub_box.box_type == ATOM_PAYL {
                    cue.raw_payload = Some(txt.clone());
                    payload_text = Some(txt);
                }
            }

            let region_id = cue
                .settings
                .region
                .as_deref()
                .and_then(|rid| self.dom.get_region_by_id(self.root_id, rid));

            let search_head = match region_id {
                Some(rid) => self.dom.first_child(rid),
                None => self.dom.first_child(self.root_id),
            };

            if let Some(existing_id) = self.dom.find_duplicate_cue(search_head, &cue) {
                self.dom.merge_cues(existing_id, cue.nzstop);
            } else {
                let cue_id = self.dom.alloc(None, WebvttNodePayload::Cue(cue));
                if let Some(payl) = payload_text.as_deref() {
                    let lines = create_dom_nodes(&mut self.dom, cue_id, payl);
                    if let Some(entry) = self.dom.get_mut(cue_id)
                        && let WebvttNodePayload::Cue(c) = &mut entry.payload
                    {
                        c.lines = lines;
                    }
                }
                if let Some(rid) = region_id {
                    self.dom.region_add_cue(rid, cue_id);
                } else {
                    self.dom.append_child(self.root_id, cue_id);
                }
            }
        }
    }

    /// Renders active regions and cues for `[nzstart, nzstop)` (`RenderRegions`).
    pub fn render_regions(&mut self, nzstart: VlcTick, nzstop: VlcTick) -> Option<SubpictureText> {
        if !self.css_rules.is_empty() {
            apply_css_rules(&mut self.dom, self.root_id, &self.css_rules, nzstart);
        }

        let has_css = !self.css_rules.is_empty();
        let mut regions_out: Vec<SubstextUpdaterRegion> = Vec::new();
        let mut first_rl_cue: Option<usize> = None;

        let mut cur = self.dom.first_child(self.root_id);
        while let Some(node_id) = cur {
            let Some(entry) = self.dom.get(node_id) else {
                break;
            };
            match &entry.payload {
                WebvttNodePayload::Region(vtt_region) => {
                    let mut vars = RenderVariables {
                        left_offset: vtt_region.anchor_x * vtt_region.width,
                        left: 0.0,
                        top_offset: vtt_region.anchor_y
                            * vtt_region.lines_max_scroll as f32
                            * WEBVTT_DEFAULT_LINE_HEIGHT_VH
                            / 100.0,
                        top: 0.0,
                    };
                    vars.left = vtt_region.viewport_anchor_x - vars.left_offset;
                    vars.top = vtt_region.viewport_anchor_y - vars.top_offset;

                    let segments =
                        convert_cues_to_segments(&self.dom, has_css, nzstart, entry.first_child);
                    if !segments.is_empty() {
                        let inner_align = entry
                            .first_child
                            .and_then(|cid| self.dom.get(cid))
                            .and_then(|ce| match &ce.payload {
                                WebvttNodePayload::Cue(c) => Some(get_cue_text_alignment(c)),
                                _ => None,
                            })
                            .unwrap_or(0);

                        regions_out.push(SubstextUpdaterRegion {
                            origin_x: vars.left,
                            origin_y: vars.top,
                            extent_x: vtt_region.width,
                            extent_y: 0.0,
                            flags: UPDT_REGION_ORIGIN_X_IS_RATIO
                                | UPDT_REGION_ORIGIN_Y_IS_RATIO
                                | UPDT_REGION_EXTENT_X_IS_RATIO,
                            align: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
                            absolute: false,
                            in_window: false,
                            inner_align,
                            region_style: None,
                            segments,
                        });
                    }
                }
                WebvttNodePayload::Cue(_) => {
                    if first_rl_cue.is_none() {
                        first_rl_cue = Some(node_id);
                    }
                }
                _ => {}
            }
            cur = entry.next;
        }

        let mut cue_cursor = first_rl_cue;
        while let Some(cue_id) = cue_cursor {
            let Some(entry) = self.dom.get(cue_id) else {
                break;
            };
            if let WebvttNodePayload::Cue(cue) = &entry.payload
                && cue.nzstart <= nzstart
                && cue.nzstop > nzstart
            {
                let mut segments = Vec::new();
                convert_nodes_to_segments(&self.dom, has_css, entry.first_child, 0, &mut segments);
                if !segments.is_empty() {
                    let mut updt = SubstextUpdaterRegion {
                        absolute: false,
                        in_window: false,
                        inner_align: get_cue_text_alignment(cue),
                        segments,
                        ..SubstextUpdaterRegion::default()
                    };

                    if cue.settings.line.is_auto {
                        updt.align = SUBPICTURE_ALIGN_BOTTOM;
                    } else {
                        let rect = webvtt_get_cueboxrect(&cue.settings);
                        updt.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;
                        updt.origin_x = rect.x;
                        updt.origin_y = rect.y;
                        updt.extent_x = rect.w;
                        updt.extent_y = rect.h;
                        updt.flags |= UPDT_REGION_ORIGIN_X_IS_RATIO
                            | UPDT_REGION_ORIGIN_Y_IS_RATIO
                            | UPDT_REGION_EXTENT_X_IS_RATIO
                            | UPDT_REGION_EXTENT_Y_IS_RATIO;
                    }

                    regions_out.push(updt);
                }
            }
            cue_cursor = entry.next;
        }

        if regions_out.is_empty() {
            return None;
        }

        let mut spu = SubpictureText {
            start: VLC_TICK_0 + nzstart,
            stop: VLC_TICK_0 + nzstop,
            ephemer: true,
            regions: regions_out,
            default_style: TextStyle::default(),
        };
        spu.default_style.font_relsize =
            WEBVTT_DEFAULT_LINE_HEIGHT_VH / WEBVTT_LINE_TO_HEIGHT_RATIO;

        Some(spu)
    }

    /// Slices `[nzstart, nzstop)` at embedded `<hh:mm:ss.fff>` timed tags and renders each slice
    /// (`Render`).
    pub fn render(&mut self, nzstart: VlcTick, nzstop: VlcTick) -> Vec<SubpictureText> {
        let mut timed_tags = Vec::new();
        get_timed_tags(
            &self.dom,
            self.dom.first_child(self.root_id),
            nzstart,
            nzstop,
            &mut timed_tags,
            0,
        );
        timed_tags.sort_unstable();

        let mut out = Vec::new();
        let mut sub_nzstart = nzstart;

        for (i, &tag_time) in timed_tags.iter().enumerate() {
            if tag_time != sub_nzstart {
                if i > 0 {
                    self.dom.clear_css_styles(self.root_id);
                }
                if let Some(spu) = self.render_regions(sub_nzstart, tag_time) {
                    out.push(spu);
                }
                sub_nzstart = tag_time;
            }
        }

        if sub_nzstart != nzstop {
            if sub_nzstart != nzstart {
                self.dom.clear_css_styles(self.root_id);
            }
            if let Some(spu) = self.render_regions(sub_nzstart, nzstop) {
                out.push(spu);
            }
        }

        out
    }

    /// Decodes a single ISOBMFF WebVTT packet (`DecodeBlock`).
    pub fn decode_block(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Vec<SubpictureText>> {
        let Some(block) = frame else {
            return Ok(Vec::new());
        };

        let nzstart = block.pts - VLC_TICK_0;
        let nzstop = nzstart + block.length;

        if (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            self.flush();
        } else {
            self.dom.clear_cues_by_time(self.root_id, nzstart);
        }

        self.process_isobmff(&block.data, nzstart, nzstop);
        Ok(self.render(nzstart, nzstop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mp4_box(fourcc: VlcFourcc, payload: &[u8]) -> Vec<u8> {
        let total = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(&fourcc.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn test_time_and_percent_parsing() {
        assert_eq!(webvtt_scan_time("01:02.345"), Some(vlc_tick_from_sec(62) + vlc_tick_from_ms(345)));
        assert_eq!(
            webvtt_scan_time("02:03:04.005"),
            Some(vlc_tick_from_sec(2 * 3600 + 3 * 60 + 4) + vlc_tick_from_ms(5))
        );
        assert_eq!(webvtt_scan_time("invalid"), None);

        assert!((parse_percent("50%").unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(parse_percent("120%"), None);
        let (x, y) = parse_percent_tuple("25%,75%").unwrap();
        assert!((x - 0.25).abs() < 1e-6);
        assert!((y - 0.75).abs() < 1e-6);
    }

    #[test]
    fn test_cue_settings_and_box_rect() {
        let mut settings = WebvttCueSettings::default();
        webvtt_cue_settings_parse(
            &mut settings,
            "line:50%,center position:20%,line-left size:60% align:left",
        );
        assert!(!settings.line.is_auto);
        assert!(!settings.snap_to_lines);
        assert!((settings.line.value - 0.5).abs() < 1e-6);
        assert_eq!(settings.line_align, WebvttAlign::Center);
        assert!((settings.position - 0.2).abs() < 1e-6);
        assert_eq!(settings.position_align, WebvttAlign::Left);
        assert_eq!(settings.align, WebvttAlign::Left);

        let rect = webvtt_get_cueboxrect(&settings);
        assert!((rect.x - 0.2).abs() < 1e-6);
        assert!((rect.y - 0.5).abs() < 1e-6);
        assert!((rect.w - 0.4).abs() < 1e-6);
    }

    #[test]
    fn test_isobmff_decode_styled_and_timed_tags() {
        let extradata = b"WEBVTT\n\nREGION\nid:r1 width:80% lines:2 scroll:up\n\nSTYLE\n::cue(.highlight) {\n  color: #00FF00;\n}\n";
        let mut dec = WebvttDecoder::open(VLC_CODEC_WEBVTT, extradata).expect("open decoder");
        assert_eq!(dec.css_rules().len(), 1);

        let mut vttc_inner = Vec::new();
        vttc_inner.extend_from_slice(&make_mp4_box(ATOM_IDEN, b"cue1"));
        vttc_inner.extend_from_slice(&make_mp4_box(ATOM_STTG, b"region:r1 align:start"));
        vttc_inner.extend_from_slice(&make_mp4_box(
            ATOM_PAYL,
            b"<b>Hello</b> &amp; <00:00:01.500><c.highlight>World</c>",
        ));
        let packet = make_mp4_box(ATOM_VTTC, &vttc_inner);

        let mut frame = VlcFrame::new(packet);
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(1);
        frame.length = vlc_tick_from_sec(2);

        let spus = dec.decode_block(Some(&frame)).expect("decode block");
        assert_eq!(spus.len(), 2);
        assert_eq!(spus[0].start, VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(spus[0].stop, VLC_TICK_0 + vlc_tick_from_ms(1500));
        assert_eq!(spus[1].start, VLC_TICK_0 + vlc_tick_from_ms(1500));
        assert_eq!(spus[1].stop, VLC_TICK_0 + vlc_tick_from_sec(3));

        let segs = &spus[0].regions[0].segments;
        assert_eq!(segs[0].text.as_deref(), Some("Hello"));
        assert_ne!(segs[0].style.as_ref().unwrap().style_flags & STYLE_BOLD, 0);
        assert_eq!(segs[1].text.as_deref(), Some(" & "));
        assert_eq!(segs[2].text.as_deref(), Some("World"));
        assert_eq!(segs[2].style.as_ref().unwrap().font_color, 0x00FF00);
    }

    #[test]
    fn test_ruby_and_region_scroll_reduction() {
        let extradata = b"WEBVTT\n\nREGION\nid:top lines:2 scroll:up\n";
        let mut dec = WebvttDecoder::open(VLC_CODEC_WEBVTT, extradata).unwrap();

        for (idx, text) in ["line1", "line2", "line3"].iter().enumerate() {
            let mut inner = Vec::new();
            inner.extend_from_slice(&make_mp4_box(ATOM_IDEN, format!("c{idx}").as_bytes()));
            inner.extend_from_slice(&make_mp4_box(ATOM_STTG, b"region:top"));
            inner.extend_from_slice(&make_mp4_box(ATOM_PAYL, text.as_bytes()));
            let pkt = make_mp4_box(ATOM_VTTC, &inner);
            let mut frame = VlcFrame::new(pkt);
            frame.pts = VLC_TICK_0 + vlc_tick_from_sec(idx as i64);
            frame.length = vlc_tick_from_sec(10);
            let _ = dec.decode_block(Some(&frame)).unwrap();
        }

        let reg_id = dec.dom().get_region_by_id(dec.root_id(), "top").unwrap();
        assert_eq!(dec.dom().region_count_lines(reg_id), 2);

        let mut ruby_inner = Vec::new();
        ruby_inner.extend_from_slice(&make_mp4_box(ATOM_PAYL, b"<ruby>\xE6\xBC\xA2<rt>kan</rt></ruby>"));
        let ruby_pkt = make_mp4_box(ATOM_VTTC, &ruby_inner);
        let mut frame = VlcFrame::new(ruby_pkt);
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(20);
        frame.length = vlc_tick_from_sec(2);
        let spus = dec.decode_block(Some(&frame)).unwrap();
        assert_eq!(spus.len(), 1);
        assert_eq!(
            spus[0].regions[0].segments[0].ruby,
            vec![TextSegmentRuby {
                base: "\u{6F22}".to_string(),
                rt: "kan".to_string()
            }]
        );
    }
}
