//! Pure-Rust port of `videolan/vlc` `modules/codec/substx3g.c` (MP4 tx3g / QuickTime text subtitles decoder and encoder).
//!
//! Upstream source: `modules/codec/substx3g.c` (plus supporting definitions from
//! `modules/codec/substext.h`, `modules/demux/mp4/minibox.h`, and `include/vlc_text_style.h`).
//!
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (matching upstream VideoLAN VLC provenance).

use crate::prelude::*;

/// tx3g font face flag: bold.
pub const FONT_FACE_BOLD: u8 = 0x1;
/// tx3g font face flag: italic.
pub const FONT_FACE_ITALIC: u8 = 0x2;
/// tx3g font face flag: underline.
pub const FONT_FACE_UNDERLINE: u8 = 0x4;

/// FourCC for generic plain text subtitles (`TEXT`).
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");
/// FourCC for QuickTime text subtitles (`qtxt`).
pub const VLC_CODEC_QTXT: VlcFourcc = VlcFourcc::from_bytes(*b"qtxt");
/// FourCC for 3GPP timed text / tx3g subtitles (`tx3g`).
pub const VLC_CODEC_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
/// FourCC for the MP4 `styl` box.
pub const TX3G_BOX_STYL: VlcFourcc = VlcFourcc::from_bytes(*b"styl");

/// Frame / block corrupted flag (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Fully opaque alpha value.
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
/// Fully transparent alpha value.
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Feature flags for `TextStyle::features`.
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

/// Style flags for `TextStyle::style_flags`.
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

pub const STYLE_DEFAULT_FONT_SIZE: u8 = 20;
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// Subpicture region alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Line wrapping mode (`text_style_t::e_wrapinfo`).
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

/// Subtitle text style (`text_style_t` from `include/vlc_text_style.h`).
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
    /// Creates a `TextStyle` mirroring `text_style_Create(i_defaults)`.
    pub fn create(defaults: u16) -> Self {
        if defaults == STYLE_NO_DEFAULTS {
            return Self::default();
        }
        Self {
            fontname: None,
            monofontname: None,
            features: STYLE_FULLY_SET,
            style_flags: STYLE_OUTLINE,
            font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            font_size: STYLE_DEFAULT_FONT_SIZE as i32,
            font_color: 0x00FF_FFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            spacing: -1,
            outline_color: 0x0000_0000,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            outline_width: 1,
            shadow_color: 0x0080_8080,
            shadow_alpha: STYLE_ALPHA_OPAQUE,
            shadow_width: 0,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_OPAQUE,
            wrapinfo: StyleWrapInfo::Default,
            blending_mode: StyleBlendingMode::Default,
        }
    }

    /// Creates a fully defaulted `TextStyle` (`text_style_New`).
    pub fn new_default() -> Self {
        Self::create(STYLE_FULLY_SET)
    }

    /// Merges `src` into `self` using non-default feature flags (`text_style_Merge`).
    pub fn merge(&mut self, src: &TextStyle, override_existing: bool) {
        if let Some(ref fname) = src.fontname {
            if self.fontname.is_none() || override_existing {
                self.fontname = Some(fname.clone());
            }
        }
        if let Some(ref mname) = src.monofontname {
            if self.monofontname.is_none() || override_existing {
                self.monofontname = Some(mname.clone());
            }
        }

        if src.features != STYLE_NO_DEFAULTS {
            macro_rules! merge_field {
                ($field:ident, $flag:expr) => {
                    if (src.features & $flag) != 0
                        && (override_existing || (self.features & $flag) == 0)
                    {
                        self.$field = src.$field;
                    }
                };
            }

            merge_field!(font_color, STYLE_HAS_FONT_COLOR);
            merge_field!(font_alpha, STYLE_HAS_FONT_ALPHA);
            merge_field!(outline_color, STYLE_HAS_OUTLINE_COLOR);
            merge_field!(outline_alpha, STYLE_HAS_OUTLINE_ALPHA);
            merge_field!(shadow_color, STYLE_HAS_SHADOW_COLOR);
            merge_field!(shadow_alpha, STYLE_HAS_SHADOW_ALPHA);
            merge_field!(background_color, STYLE_HAS_BACKGROUND_COLOR);
            merge_field!(background_alpha, STYLE_HAS_BACKGROUND_ALPHA);
            merge_field!(wrapinfo, STYLE_HAS_WRAP_INFO);
            merge_field!(blending_mode, STYLE_HAS_BLENDING_MODE);

            self.features |= src.features;
            self.style_flags |= src.style_flags;
        }

        if src.font_relsize > 0.0 && (override_existing || self.font_relsize <= 0.0) {
            self.font_relsize = src.font_relsize;
        }
        if src.font_size > 0 && (override_existing || self.font_size <= 0) {
            self.font_size = src.font_size;
        }
        if src.outline_width > 0 && (override_existing || self.outline_width <= 0) {
            self.outline_width = src.outline_width;
        }
        if src.shadow_width > 0 && (override_existing || self.shadow_width <= 0) {
            self.shadow_width = src.shadow_width;
        }
        if src.spacing > 0 && (override_existing || self.spacing <= 0) {
            self.spacing = src.spacing;
        }
    }
}

/// Styled subtitle text segment (`text_segment_t` from `include/vlc_text_style.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

impl TextSegment {
    /// Creates a new segment with no style (`text_segment_New`).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }

    /// Creates a new segment inheriting a style (`text_segment_NewInheritStyle`).
    pub fn with_style(text: impl Into<String>, style: Option<TextStyle>) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// Subtitle updater region (`substext_updater_region_t` from `modules/codec/substext.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubtextUpdaterRegion {
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub segments: Vec<TextSegment>,
}

impl Default for SubtextUpdaterRegion {
    fn default() -> Self {
        Self {
            align: SUBPICTURE_ALIGN_BOTTOM,
            absolute: false,
            in_window: false,
            inner_align: 0,
            segments: Vec::new(),
        }
    }
}

/// Decoded subtitle output corresponding to VLC's `subpicture_t` + `subtext_updater_sys_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureText {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub region: SubtextUpdaterRegion,
    pub default_style: TextStyle,
}

/// Input subpicture representation for encoding (`subpicture_t` regions).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureEncodeInput {
    pub start: VlcTick,
    pub stop: VlcTick,
    /// Each entry represents a text region containing a list of text segments.
    pub text_regions: Vec<Vec<TextSegment>>,
}

/// Internal segment wrapper tracking UTF-8 character count (`tx3g_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Tx3gSegment {
    pub segment: TextSegment,
    pub size: usize,
}

impl Tx3gSegment {
    pub fn new(text: impl Into<String>) -> Self {
        let s = text.into();
        let size = str8len(&s);
        Self {
            segment: TextSegment::new(s),
            size,
        }
    }
}

/// Minimal MP4 box iterator (`mp4_box_iterator_t` from `modules/demux/mp4/minibox.h`).
#[derive(Debug, Clone)]
pub struct Mp4BoxIterator<'a> {
    buffer: &'a [u8],
}

impl<'a> Mp4BoxIterator<'a> {
    /// Initializes an iterator over raw MP4 box bytes (`mp4_box_iterator_Init`).
    pub fn init(data: &'a [u8]) -> Self {
        Self { buffer: data }
    }

    /// Advances to the next box, returning `(box_type, payload)` (`mp4_box_iterator_Next`).
    pub fn next_box(&mut self) -> Option<(VlcFourcc, &'a [u8])> {
        if self.buffer.len() > 8 {
            let size = u32::from_be_bytes([
                self.buffer[0],
                self.buffer[1],
                self.buffer[2],
                self.buffer[3],
            ]) as usize;
            let box_type = VlcFourcc::from_bytes([
                self.buffer[4],
                self.buffer[5],
                self.buffer[6],
                self.buffer[7],
            ]);
            if size >= 8 && size <= self.buffer.len() {
                let payload = &self.buffer[8..size];
                self.buffer = &self.buffer[size..];
                return Some((box_type, payload));
            }
        }
        None
    }
}

/// Converts tx3g font face flags to VLC `STYLE_*` flags (`ConvertToVLCFlags`).
pub fn convert_to_vlc_flags(atom_flags: u16) -> u16 {
    let mut vlc_flags = 0u16;
    if (atom_flags & (FONT_FACE_BOLD as u16)) != 0 {
        vlc_flags |= STYLE_BOLD;
    }
    if (atom_flags & (FONT_FACE_ITALIC as u16)) != 0 {
        vlc_flags |= STYLE_ITALIC;
    }
    if (atom_flags & (FONT_FACE_UNDERLINE as u16)) != 0 {
        vlc_flags |= STYLE_UNDERLINE;
    }
    vlc_flags
}

/// Counts UTF-8 codepoints by skipping UTF-8 continuation bytes (`str8len`).
pub fn str8len(s: &str) -> usize {
    s.bytes().filter(|&b| (b & 0xC0) != 0x80).count()
}

/// Extracts a UTF-8 character-indexed substring `[skip .. skip + n)` (`str8indup`).
///
/// Returns `None` if `skip` reaches or passes the end of `s`.
pub fn str8indup(s: &str, skip: usize, n: usize) -> Option<String> {
    let bytes = s.as_bytes();
    let mut pos = 0usize;

    for _ in 0..skip {
        if pos >= bytes.len() {
            break;
        }
        pos += 1;
        while pos < bytes.len() && (bytes[pos] & 0xC0) == 0x80 {
            pos += 1;
        }
    }

    if pos >= bytes.len() {
        return None;
    }

    let start_byte = pos;
    for _ in 0..n {
        if pos >= bytes.len() {
            break;
        }
        pos += 1;
        while pos < bytes.len() && (bytes[pos] & 0xC0) == 0x80 {
            pos += 1;
        }
    }

    Some(String::from_utf8_lossy(&bytes[start_byte..pos]).into_owned())
}

/// Splits a single `Tx3gSegment` into `(left, middle, right)` at UTF-8 character offsets
/// `[start..=end]` (`SegmentDoSplit`).
fn segment_do_split(
    segment: &Tx3gSegment,
    start: u16,
    end: u16,
) -> Option<(Option<Tx3gSegment>, Tx3gSegment, Option<Tx3gSegment>)> {
    let start_usize = start as usize;
    let end_usize = end as usize;

    if segment.size <= start_usize || segment.size <= end_usize {
        return None;
    }

    let left = if start_usize > 0 {
        let text = str8indup(&segment.segment.text, 0, start_usize)?;
        let size = str8len(&text);
        Some(Tx3gSegment {
            segment: TextSegment::with_style(text, segment.segment.style.clone()),
            size,
        })
    } else {
        None
    };

    let mid_text = str8indup(&segment.segment.text, start_usize, end_usize - start_usize + 1)?;
    let mid_size = str8len(&mid_text);
    let middle = Tx3gSegment {
        segment: TextSegment::with_style(mid_text, segment.segment.style.clone()),
        size: mid_size,
    };

    let right = if end_usize < segment.size - 1 {
        let text = str8indup(
            &segment.segment.text,
            end_usize + 1,
            segment.size - end_usize - 1,
        )?;
        let size = str8len(&text);
        Some(Tx3gSegment {
            segment: TextSegment::with_style(text, segment.segment.style.clone()),
            size,
        })
    } else {
        None
    };

    Some((left, middle, right))
}

/// Splits `segment` at `[start..=end]` and merges `styles` into the middle sub-segment
/// (`SegmentSplit`).
fn segment_split(
    segment: &Tx3gSegment,
    start: u16,
    end: u16,
    styles: &TextStyle,
) -> Option<Vec<Tx3gSegment>> {
    if segment.size == 0 {
        return None;
    }
    if start > end {
        return None;
    }
    if (end - start) as usize > segment.size - 1 {
        return None;
    }
    if end as usize > segment.size - 1 {
        return None;
    }

    let (left, mut middle, right) = segment_do_split(segment, start, end)?;

    match middle.segment.style {
        Some(ref mut existing) => existing.merge(styles, true),
        None => middle.segment.style = Some(styles.clone()),
    }

    let mut out = Vec::with_capacity(3);
    if let Some(l) = left {
        out.push(l);
    }
    out.push(middle);
    if let Some(r) = right {
        out.push(r);
    }
    Some(out)
}

/// Finds the segment containing `[abs_start..=abs_end]` and splits/styles it (`ApplySegmentStyle`).
pub fn apply_segment_style(
    segments: &mut Vec<Tx3gSegment>,
    abs_start: u16,
    abs_end: u16,
    styles: &TextStyle,
) {
    let mut cur_start: usize = 0;
    for idx in 0..segments.len() {
        let seg_size = segments[idx].size;
        if seg_size == 0 {
            continue;
        }
        let cur_end = cur_start + seg_size - 1;
        if (abs_start as usize) >= cur_start && (abs_end as usize) <= cur_end {
            let rel_start = (abs_start as usize - cur_start) as u16;
            let rel_end = (abs_end as usize - cur_start) as u16;
            if let Some(replacement) = segment_split(&segments[idx], rel_start, rel_end, styles) {
                segments.splice(idx..=idx, replacement);
            }
            break;
        }
        cur_start += seg_size;
    }
}

/// Converts absolute font pixel size into relative height percentage (`FontSizeConvert`).
pub fn font_size_convert(reference: Option<&TextStyle>, style: &mut TextStyle) {
    match reference {
        Some(ref_style) if ref_style.font_size != 0 => {
            style.font_relsize = 5.0 * (style.font_size as f32) / (ref_style.font_size as f32);
            style.font_size = 0;
        }
        _ => {
            style.font_size = 0;
            style.font_relsize = 5.0;
        }
    }
}

/// Decodes raw tx3g string bytes (either UTF-16 with BOM or UTF-8) into a `String`.
fn decode_tx3g_text(raw: &[u8]) -> Option<String> {
    let mut s = if raw.len() > 2 && (raw.starts_with(b"\xFE\xFF") || raw.starts_with(b"\xFF\xFE")) {
        let big_endian = raw[0] == 0xFE;
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| {
                if big_endian {
                    u16::from_be_bytes([c[0], c[1]])
                } else {
                    u16::from_le_bytes([c[0], c[1]])
                }
            })
            .collect();
        char::decode_utf16(units)
            .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
    } else {
        let nul_trimmed = raw.split(|&b| b == 0).next().unwrap_or(&[]);
        String::from_utf8_lossy(nul_trimmed).into_owned()
    };

    if s.contains('\r') {
        s = s.replace('\r', "\n");
    }
    Some(s)
}

/// Parses tx3g `stsd` extradata into `style` (`ParseExtradataTx3g`).
pub fn parse_extradata_tx3g(extra: &[u8], style: &mut TextStyle) {
    if extra.len() < 32 {
        return;
    }

    /* DF @0 */
    /* Just @4 */

    /* BGColor @6 */
    style.background_color =
        u32::from_be_bytes([extra[6], extra[7], extra[8], extra[9]]) >> 8;
    style.background_alpha = extra[9];
    style.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;

    /* BoxRecord @10 */

    /* StyleRecord @18 */
    style.style_flags = convert_to_vlc_flags(extra[24] as u16);
    if style.style_flags != 0 {
        style.features |= STYLE_HAS_FLAGS;
    }
    style.font_size = extra[25] as i32;
    style.font_color =
        u32::from_be_bytes([extra[26], extra[27], extra[28], extra[29]]) >> 8; // RGBA -> RGB
    style.font_alpha = extra[29];
    style.features |= STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA;

    /* FontTableBox @30 */
}

/// Parses QuickTime text media (`qtxt`) extradata into `style` (`ParseExtradataTextMedia`).
pub fn parse_extradata_text_media(extra: &[u8], style: &mut TextStyle) {
    if extra.len() < 44 {
        return;
    }

    /* DF @0 */
    let flags = u32::from_be_bytes([extra[0], extra[1], extra[2], extra[3]]);
    if (flags & 0x1000) != 0 {
        /* drop shadow */
        style.style_flags |= STYLE_SHADOW;
        style.features |= STYLE_HAS_SHADOW_COLOR | STYLE_HAS_FLAGS | STYLE_HAS_SHADOW_ALPHA;
        style.shadow_color = 0x00C0_C0C0;
        style.shadow_alpha = STYLE_ALPHA_OPAQUE;
    }
    if (flags & 0x4000) != 0 {
        /* key text: controls background color visibility */
        style.style_flags &= !STYLE_BACKGROUND;
    }

    /* Just @4 */

    /* BGColor @8, read top byte of 16-bit channels */
    style.background_color =
        ((extra[8] as u32) << 16) | ((extra[10] as u32) << 8) | (extra[12] as u32);
    style.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;
    style.background_alpha = STYLE_ALPHA_OPAQUE;

    /* BoxRecord @14 */
    /* Reserved 64 @22 */
    /* Font # @30 */

    /* Font Face @32 */
    style.style_flags |= convert_to_vlc_flags(u16::from_be_bytes([extra[32], extra[33]]));
    if style.style_flags != 0 {
        style.features |= STYLE_HAS_FLAGS;
    }

    /* Reserved 8 @34 */
    /* Reserved 16 @35 */
    /* FGColor @37 */
    style.font_color =
        ((extra[37] as u32) << 16) | ((extra[39] as u32) << 8) | (extra[41] as u32);
    style.features |= STYLE_HAS_FONT_COLOR;

    /* FontName Pascal (8 + string) @43 */
}

/// MP4 tx3g / QuickTime text subtitle decoder (`substx3g.c`).
#[derive(Debug, Clone)]
pub struct Tx3gDecoder {
    pub codec_in: VlcFourcc,
    pub codec_out: VlcFourcc,
    pub root_style: TextStyle,
}

impl Tx3gDecoder {
    /// Opens the decoder (`OpenDecoder`), returning `VlcError::Generic` if `codec` is neither
    /// `VLC_CODEC_TX3G` nor `VLC_CODEC_QTXT`.
    pub fn open(codec: VlcFourcc, extra: &[u8]) -> VlcResult<Self> {
        if codec != VLC_CODEC_TX3G && codec != VLC_CODEC_QTXT {
            return Err(VlcError::Generic(format!(
                "unsupported codec {codec} for tx3g decoder"
            )));
        }

        let mut root_style = TextStyle::create(STYLE_NO_DEFAULTS);
        root_style.style_flags |= STYLE_BACKGROUND;
        root_style.features |= STYLE_HAS_FLAGS;

        if codec == VLC_CODEC_TX3G {
            parse_extradata_tx3g(extra, &mut root_style);
        } else {
            parse_extradata_text_media(extra, &mut root_style);
        }

        Ok(Self {
            codec_in: codec,
            codec_out: VLC_CODEC_TEXT,
            root_style,
        })
    }

    /// Decodes a single tx3g / qtxt frame (`Decode`).
    ///
    /// Returns `Ok(None)` for drain (`frame == None`), corrupted blocks, or truncated payloads,
    /// matching upstream `VLCDEC_SUCCESS` with no queued subpicture.
    pub fn decode(&self, frame: Option<&VlcFrame>) -> VlcResult<Option<SubpictureText>> {
        let Some(block) = frame else {
            return Ok(None);
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 || block.data.len() < 2 {
            return Ok(None);
        }

        let psz_bytelength = u16::from_be_bytes([block.data[0], block.data[1]]) as usize;
        if block.data.len() < psz_bytelength + 2 {
            return Ok(None);
        }

        let raw_text = &block.data[2..2 + psz_bytelength];
        let Some(subtitle) = decode_tx3g_text(raw_text) else {
            return Ok(None);
        };

        let mut segments = vec![Tx3gSegment::new(subtitle)];

        /* Parse our styles */
        if self.codec_in != VLC_CODEC_QTXT {
            let mut it = Mp4BoxIterator::init(&block.data[2 + psz_bytelength..]);
            while let Some((box_type, mut payload)) = it.next_box() {
                if box_type == TX3G_BOX_STYL {
                    if payload.len() < 14 {
                        continue;
                    }

                    let nb_records = u16::from_be_bytes([payload[0], payload[1]]);
                    payload = &payload[2..];

                    let mut cur_record = 0u16;
                    while cur_record < nb_records && payload.len() >= 12 {
                        cur_record += 1;
                        if psz_bytelength > 0 {
                            let max_idx = (psz_bytelength - 1).min(u16::MAX as usize) as u16;
                            let start = u16::from_be_bytes([payload[0], payload[1]]).min(max_idx);
                            let raw_end = u16::from_be_bytes([payload[2], payload[3]]);
                            if start < raw_end {
                                let end = (raw_end - 1).clamp(start, max_idx);
                                let mut style = TextStyle::create(STYLE_NO_DEFAULTS);
                                style.style_flags = convert_to_vlc_flags(payload[6] as u16);
                                if style.style_flags != 0 {
                                    style.features |= STYLE_HAS_FLAGS;
                                }
                                style.font_size = payload[7] as i32;
                                let rgba = u32::from_be_bytes([
                                    payload[8],
                                    payload[9],
                                    payload[10],
                                    payload[11],
                                ]);
                                style.font_color = rgba >> 8; // RGBA -> RGB
                                style.font_alpha = (rgba & 0xFF) as u8;
                                style.features |= STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA;

                                apply_segment_style(&mut segments, start, end, &style);
                            }
                        }

                        payload = &payload[12..];
                    }
                }
            }
        }

        let mut default_style = TextStyle::create(STYLE_NO_DEFAULTS);
        default_style.merge(&self.root_style, true);
        font_size_convert(Some(&self.root_style), &mut default_style);

        let unwrapped: Vec<TextSegment> = segments
            .into_iter()
            .map(|mut seg3g| {
                if let Some(ref mut st) = seg3g.segment.style {
                    font_size_convert(Some(&self.root_style), st);
                }
                seg3g.segment
            })
            .collect();

        Ok(Some(SubpictureText {
            start: block.pts,
            stop: block.pts.saturating_add(block.length),
            ephemer: block.length == 0,
            region: SubtextUpdaterRegion {
                align: SUBPICTURE_ALIGN_BOTTOM,
                absolute: false,
                in_window: false,
                inner_align: 0,
                segments: unwrapped,
            },
            default_style,
        }))
    }
}

/// Builds default `tx3g` extradata (`FillExtradataTx3g`, 69 bytes).
pub fn fill_extradata_tx3g() -> Vec<u8> {
    let i_extra = 32 + 37;
    let mut extra = vec![0u8; i_extra];

    extra[4] = 0x01; // 1 center, horizontal
    extra[5] = 0xFF; // -1 bottom, vertical
    extra[6..10].copy_from_slice(&0x0000_00FFu32.to_be_bytes()); // bgcolor
    extra[25] = STYLE_DEFAULT_FONT_SIZE;
    extra[26..30].copy_from_slice(&0xFFFF_FFFFu32.to_be_bytes()); // fgcolor

    /* FontTableBox */
    let ftab_size = (8 + 2 + 6 + 11 + 10) as u32;
    extra[32..36].copy_from_slice(&ftab_size.to_be_bytes());
    extra[36..40].copy_from_slice(b"ftab");

    extra[40..42].copy_from_slice(&3u16.to_be_bytes()); // entry count
    /* Font Record 0 (note: upstream sets extra[41] = 5 directly after SetWBE) */
    extra[41] = 5;
    extra[42..47].copy_from_slice(b"Serif");
    /* Font Record 1 */
    extra[47] = 10;
    extra[48..58].copy_from_slice(b"Sans-serif");
    /* Font Record 2 */
    extra[58] = 9;
    extra[59..68].copy_from_slice(b"Monospace");

    extra
}

/// Converts VLC `STYLE_*` flags back to tx3g font face flags (`ConvertFromVLCFlags`).
pub fn convert_from_vlc_flags(style: &TextStyle) -> u8 {
    let mut atom_flags = 0u8;
    if (style.features & STYLE_HAS_FLAGS) != 0 {
        if (style.style_flags & STYLE_BOLD) != 0 {
            atom_flags |= FONT_FACE_BOLD;
        }
        if (style.style_flags & STYLE_ITALIC) != 0 {
            atom_flags |= FONT_FACE_ITALIC;
        }
        if (style.style_flags & STYLE_UNDERLINE) != 0 {
            atom_flags |= FONT_FACE_UNDERLINE;
        }
    }
    atom_flags
}

/// Converts VLC font color + alpha into packed RGBA `u32` (`ConvertFromVLCColor`).
pub fn convert_from_vlc_color(style: &TextStyle) -> u32 {
    let mut rgba = if (style.features & STYLE_HAS_FONT_COLOR) != 0 {
        style.font_color << 8
    } else {
        0xFFFF_FF00u32
    };
    if (style.features & STYLE_HAS_FONT_ALPHA) != 0 {
        rgba |= style.font_alpha as u32;
    } else {
        rgba |= 0xFF;
    }
    rgba
}

/// Returns whether `segment` carries tx3g-encodable styling (`NeedStyling`).
pub fn need_styling(segment: &TextSegment) -> bool {
    let Some(ref style) = segment.style else {
        return false;
    };

    if (style.features & STYLE_HAS_FLAGS) != 0
        && (style.style_flags & (STYLE_BOLD | STYLE_ITALIC | STYLE_UNDERLINE)) != 0
    {
        return true;
    }

    if (style.features & (STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA)) != 0 {
        return true;
    }

    false
}

/// Encodes an MP4 `styl` box for styled segments (`GetStylBlock`).
pub fn get_styl_block(segments: &[TextSegment], _num_styles: usize) -> Vec<u8> {
    let actual_styles = segments.iter().filter(|s| need_styling(s)).count();
    let mut out = Vec::with_capacity(10 + 12 * actual_styles);
    let total_box_size = (10 + 12 * actual_styles) as u32;
    out.extend_from_slice(&total_box_size.to_be_bytes());
    out.extend_from_slice(b"styl");
    out.extend_from_slice(&(actual_styles as u16).to_be_bytes());

    let mut start = 0usize;
    for seg in segments {
        let len = str8len(&seg.text);
        if need_styling(seg) {
            if let Some(ref style) = seg.style {
                out.extend_from_slice(&(start as u16).to_be_bytes());
                out.extend_from_slice(&((start + len) as u16).to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
                out.push(convert_from_vlc_flags(style));
                out.push(STYLE_DEFAULT_FONT_SIZE);
                out.extend_from_slice(&convert_from_vlc_color(style).to_be_bytes());
            }
        }
        start += len;
    }

    out
}

/// Joins multiple subtitle text regions separated by `\n` segments (`JoinRegions`).
pub fn join_regions(text_regions: &[Vec<TextSegment>]) -> Vec<TextSegment> {
    let mut out = Vec::new();
    for region in text_regions {
        if region.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(TextSegment::new("\n"));
        }
        out.extend(region.iter().cloned());
    }
    out
}

/// MP4 tx3g subtitle encoder (`substx3g.c`).
#[derive(Debug, Clone)]
pub struct Tx3gEncoder {
    pub codec_in: VlcFourcc,
    pub codec_out: VlcFourcc,
    pub extra: Vec<u8>,
}

impl Tx3gEncoder {
    /// Opens the encoder (`OpenEncoder`), returning `VlcError::Generic` if `codec_out != VLC_CODEC_TX3G`.
    pub fn open(codec_out: VlcFourcc, extra: Option<Vec<u8>>) -> VlcResult<Self> {
        if codec_out != VLC_CODEC_TX3G {
            return Err(VlcError::Generic(format!(
                "unsupported output codec {codec_out} for tx3g encoder"
            )));
        }

        let final_extra = match extra {
            Some(e) if !e.is_empty() => e,
            _ => fill_extradata_tx3g(),
        };

        Ok(Self {
            codec_in: VLC_CODEC_TEXT,
            codec_out,
            extra: final_extra,
        })
    }

    /// Encodes a subpicture's text regions into a tx3g packet (`Encode`).
    pub fn encode(&self, spu: &SubpictureEncodeInput) -> VlcResult<VlcFrame> {
        let segments = join_regions(&spu.text_regions);
        let mut total_bytes = 0usize;
        let mut num_styles = 0usize;

        for seg in &segments {
            if seg.style.is_some() {
                num_styles += 1;
            }
            total_bytes += seg.text.len();
        }

        if total_bytes > u16::MAX as usize {
            return Err(VlcError::InvalidArg(
                "tx3g text payload exceeds u16::MAX bytes".to_string(),
            ));
        }

        let mut data = Vec::with_capacity(2 + total_bytes);
        data.extend_from_slice(&(total_bytes as u16).to_be_bytes());
        for seg in &segments {
            data.extend_from_slice(seg.text.as_bytes());
        }

        if num_styles > 0 {
            let styl = get_styl_block(&segments, num_styles);
            data.extend_from_slice(&styl);
        }

        let mut frame = VlcFrame::new(data);
        frame.pts = spu.start;
        frame.dts = spu.start;
        frame.length = spu.stop - spu.start;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_str8len_and_str8indup_utf8() {
        let s = "Aé🚀Z";
        assert_eq!(str8len(s), 4);
        assert_eq!(str8indup(s, 0, 2).as_deref(), Some("Aé"));
        assert_eq!(str8indup(s, 1, 2).as_deref(), Some("é🚀"));
        assert_eq!(str8indup(s, 3, 5).as_deref(), Some("Z"));
        assert_eq!(str8indup(s, 4, 1), None);
    }

    #[test]
    fn test_extradata_tx3g_and_text_media() {
        let mut extra = vec![0u8; 32];
        extra[6..10].copy_from_slice(&0x1122_3344u32.to_be_bytes());
        extra[24] = FONT_FACE_BOLD | FONT_FACE_UNDERLINE;
        extra[25] = 24;
        extra[26..30].copy_from_slice(&0xAABB_CCDDu32.to_be_bytes());

        let dec = Tx3gDecoder::open(VLC_CODEC_TX3G, &extra).expect("open tx3g");
        assert_eq!(dec.codec_out, VLC_CODEC_TEXT);
        assert_eq!(dec.root_style.background_color, 0x0011_2233);
        assert_eq!(dec.root_style.background_alpha, 0x44);
        assert_eq!(dec.root_style.font_size, 24);
        assert_eq!(dec.root_style.font_color, 0x00AA_BBCC);
        assert_eq!(dec.root_style.font_alpha, 0xDD);
        assert_ne!(
            dec.root_style.style_flags & (STYLE_BACKGROUND | STYLE_BOLD | STYLE_UNDERLINE),
            0
        );

        let mut qtxt = vec![0u8; 44];
        qtxt[0..4].copy_from_slice(&0x5000u32.to_be_bytes()); // drop shadow + key text
        qtxt[8] = 0x12;
        qtxt[10] = 0x34;
        qtxt[12] = 0x56;
        qtxt[32..34].copy_from_slice(&(FONT_FACE_ITALIC as u16).to_be_bytes());
        qtxt[37] = 0xAB;
        qtxt[39] = 0xCD;
        qtxt[41] = 0xEF;
        let qdec = Tx3gDecoder::open(VLC_CODEC_QTXT, &qtxt).expect("open qtxt");
        assert_eq!(qdec.root_style.style_flags & STYLE_BACKGROUND, 0);
        assert_ne!(qdec.root_style.style_flags & STYLE_SHADOW, 0);
        assert_ne!(qdec.root_style.style_flags & STYLE_ITALIC, 0);
        assert_eq!(qdec.root_style.background_color, 0x0012_3456);
        assert_eq!(qdec.root_style.font_color, 0x00AB_CDEF);
    }

    #[test]
    fn test_decode_tx3g_with_styl_box_and_utf8() {
        let mut extra = vec![0u8; 32];
        extra[25] = 20; // reference font size
        let dec = Tx3gDecoder::open(VLC_CODEC_TX3G, &extra).expect("open tx3g");

        let text = "Hi\r世界!".as_bytes();
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&(text.len() as u16).to_be_bytes());
        pkt.extend_from_slice(text);

        // Build styl box: 8-byte header + 2-byte count + 12-byte record = 22 bytes
        pkt.extend_from_slice(&22u32.to_be_bytes());
        pkt.extend_from_slice(b"styl");
        pkt.extend_from_slice(&1u16.to_be_bytes());
        pkt.extend_from_slice(&3u16.to_be_bytes()); // start char index 3 ('世')
        pkt.extend_from_slice(&5u16.to_be_bytes()); // end char index 5 (exclusive -> chars 3..=4)
        pkt.extend_from_slice(&1u16.to_be_bytes()); // font ID
        pkt.push(FONT_FACE_BOLD | FONT_FACE_ITALIC);
        pkt.push(40); // font size 40 -> relsize 10.0
        pkt.extend_from_slice(&0xFF00_80C0u32.to_be_bytes());

        let mut frame = VlcFrame::new(pkt);
        frame.pts = vlc_tick_from_sec(2);
        frame.length = vlc_tick_from_ms(1500);

        let spu = dec.decode(Some(&frame)).unwrap().expect("decoded subpicture");
        assert_eq!(spu.start, vlc_tick_from_sec(2));
        assert_eq!(spu.stop, vlc_tick_from_sec(2) + vlc_tick_from_ms(1500));
        assert!(!spu.ephemer);
        assert_eq!(spu.region.segments.len(), 3);
        assert_eq!(spu.region.segments[0].text, "Hi\n");
        assert_eq!(spu.region.segments[1].text, "世界");
        assert_eq!(spu.region.segments[2].text, "!");

        let mid_style = spu.region.segments[1].style.as_ref().unwrap();
        assert_eq!(mid_style.font_color, 0x00FF_0080);
        assert_eq!(mid_style.font_alpha, 0xC0);
        assert!((mid_style.font_relsize - 10.0).abs() < 1e-4);
        assert_ne!(mid_style.style_flags & (STYLE_BOLD | STYLE_ITALIC), 0);
    }

    #[test]
    fn test_decode_utf16_be_and_corrupted_handling() {
        let dec = Tx3gDecoder::open(VLC_CODEC_TX3G, &[]).unwrap();

        let mut corrupt = VlcFrame::new(vec![0, 2, b'a', b'b']);
        corrupt.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode(Some(&corrupt)).unwrap().is_none());
        assert!(dec.decode(None).unwrap().is_none());

        // UTF-16BE BOM + "OK"
        let utf16_payload = vec![0x00, 0x06, 0xFE, 0xFF, 0x00, 0x4F, 0x00, 0x4B];
        let frame = VlcFrame::new(utf16_payload);
        let spu = dec.decode(Some(&frame)).unwrap().expect("utf16 decoded");
        assert!(spu.ephemer);
        assert_eq!(spu.region.segments.len(), 1);
        assert_eq!(spu.region.segments[0].text, "OK");
    }

    #[test]
    fn test_encode_roundtrip_with_styl() {
        let enc = Tx3gEncoder::open(VLC_CODEC_TX3G, None).expect("open encoder");
        assert_eq!(enc.extra.len(), 69);
        assert_eq!(&enc.extra[36..40], b"ftab");

        let mut bold_style = TextStyle::create(STYLE_NO_DEFAULTS);
        bold_style.features = STYLE_HAS_FLAGS | STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA;
        bold_style.style_flags = STYLE_BOLD;
        bold_style.font_color = 0x0012_3456;
        bold_style.font_alpha = 0xEE;

        let input = SubpictureEncodeInput {
            start: vlc_tick_from_ms(500),
            stop: vlc_tick_from_ms(2500),
            text_regions: vec![
                vec![TextSegment::new("Line1")],
                vec![TextSegment::with_style("Bold", Some(bold_style))],
            ],
        };

        let encoded = enc.encode(&input).expect("encode tx3g");
        assert_eq!(encoded.pts, vlc_tick_from_ms(500));
        assert_eq!(encoded.length, vlc_tick_from_ms(2000));

        let dec = Tx3gDecoder::open(VLC_CODEC_TX3G, &enc.extra).unwrap();
        let decoded = dec.decode(Some(&encoded)).unwrap().expect("roundtrip decode");
        assert_eq!(decoded.region.segments.len(), 2);
        assert_eq!(decoded.region.segments[0].text, "Line1\n");
        assert_eq!(decoded.region.segments[1].text, "Bold");
        let st = decoded.region.segments[1].style.as_ref().unwrap();
        assert_ne!(st.style_flags & STYLE_BOLD, 0);
        assert_eq!(st.font_color, 0x0012_3456);
        assert_eq!(st.font_alpha, 0xEE);
    }
}
