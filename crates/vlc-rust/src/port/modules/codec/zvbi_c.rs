//! Pure-Rust port of `videolan/vlc` `modules/codec/zvbi.c`
//! (VBI and Teletext PES demux and decoder).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/zvbi.c`
//! - Copyright (C) 2007, M2X (Derk-Jan Hartman, Jean-Paul Saman)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Standards referenced by upstream module:
//! - ETSI EN 301 775: VBI data in PES
//! - ETSI EN 300 472: EBU Teletext data in PES
//! - ETSI EN 300 706: Enhanced Teletext
//! - ETSI EN 300 231: Video Programme System (VPS)
//! - ETSI EN 300 294: 625-line Wide Screen Signaling (WSS)
//! - EIA-608 Revision A: Closed Captioning (CC)

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

// ============================================================================
// Codec & Subpicture Constants
// ============================================================================

/// VLC FourCC for Teletext elementary streams (`VLC_CODEC_TELETEXT`).
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
/// VLC FourCC for plain text subtitles (`VLC_CODEC_TEXT`).
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"text");
/// VLC FourCC for 32-bit RGBA pictures (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Subpicture alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style flags (`STYLE_*`) and updater flags (`UPDT_REGION_*`).
pub const STYLE_NO_DEFAULTS: u32 = 0;
pub const STYLE_BACKGROUND: u32 = 1 << 7;
pub const STYLE_HAS_FLAGS: u32 = 1 << 0;
pub const UPDT_REGION_IGNORE_BACKGROUND: u32 = 1 << 1;

/// Module descriptor strings (`PAGE_TEXT`, `OPAQUE_TEXT`, etc.).
pub const PAGE_TEXT: &str = "Teletext page";
pub const PAGE_LONGTEXT: &str =
    "Open the indicated Teletext page. Default page is index 100.";
pub const OPAQUE_TEXT: &str = "Opacity";
pub const OPAQUE_LONGTEXT: &str =
    "Setting to true makes the text to be boxed and maybe easier to read.";
pub const POS_TEXT: &str = "Teletext alignment";
pub const POS_LONGTEXT: &str = "You can enforce the teletext position on the video \
    (0=center, 1=left, 2=right, 4=top, 8=bottom, you can also use combinations of these values, eg. 6 = top-right).";
pub const TELX_TEXT: &str = "Teletext text subtitles";
pub const TELX_LONGTEXT: &str =
    "Output teletext subtitles as text instead of as RGBA.";
pub const LEVEL_TEXT: &str = "Presentation Level";

/// Allowed alignment values (`pi_pos_values`).
pub const PI_POS_VALUES: [i32; 9] = [
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Alignment descriptions (`ppsz_pos_descriptions`).
pub const PPSZ_POS_DESCRIPTIONS: [&str; 9] = [
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Teletext presentation level option values (`level_values`).
pub const LEVEL_VALUES: [u32; 4] = [0, 1, 2, 3];

/// Teletext presentation level descriptions (`level_descriptions`).
pub const LEVEL_DESCRIPTIONS: [&str; 4] = ["1", "1.5", "2.5", "3.5"];

/// Maximum number of VBI sliced lines decoded per PES packet (`MAX_SLICES`).
pub const MAX_SLICES: usize = 32;

/// Wildcard subpage number (`VBI_ANY_SUBNO`).
pub const VBI_ANY_SUBNO: i32 = 0x3f7f;

/// Sliced data identifier for EBU Teletext System B (`VBI_SLICED_TELETEXT_B`).
pub const VBI_SLICED_TELETEXT_B: u32 = 0x0000_0001;

/// Teletext cell pixel dimensions used by ZVBI renderer (`12x10`).
pub const TELETEXT_CELL_WIDTH: i32 = 12;
pub const TELETEXT_CELL_HEIGHT: i32 = 10;

/// Standard Teletext page dimensions.
pub const TELETEXT_ROWS: i32 = 25;
pub const TELETEXT_COLUMNS: i32 = 40;

// ============================================================================
// ETSI EN 300 706 Table 32 Default Region Triplet Mapping
// ============================================================================

/// Triplet 1 values from Table 32 (`pi_default_triplet`).
/// The final entry `16` is the fallback default when no language matches.
pub const PI_DEFAULT_TRIPLET: [i32; 22] = [
    0, 0, 0, 0, // slo slk cze ces
    8,          // pol
    24, 24, 24, 24, 24, // scc scr srp hrv slv
    24, 24,             // rum ron
    32, 32, 32, 32, 32, // est lit rus bul ukr
    48, 48,             // gre ell
    64,                 // ara
    80,                 // heb
    16,                 // default
];

/// ISO 639-2 language codes corresponding to `PI_DEFAULT_TRIPLET` (`ppsz_default_triplet`).
pub const PPSZ_DEFAULT_TRIPLET: [&str; 21] = [
    "slo", "slk", "cze", "ces",
    "pol",
    "scc", "scr", "srp", "hrv", "slv",
    "rum", "ron",
    "est", "lit", "rus", "bul", "ukr",
    "gre", "ell",
    "ara",
    "heb",
];

/// Looks up the default ETSI 300 706 Table 32 region triplet for a language code.
pub fn default_region_for_language(language: Option<&str>) -> Option<i32> {
    let lang = language?;
    for (idx, code) in PPSZ_DEFAULT_TRIPLET.iter().enumerate() {
        if lang.eq_ignore_ascii_case(code) {
            return Some(PI_DEFAULT_TRIPLET[idx]);
        }
    }
    None
}

// ============================================================================
// Enums & Core ZVBI Data Structures
// ============================================================================

/// Teletext WST presentation levels (`vbi_wst_level`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VbiWstLevel {
    Level1 = 0,
    Level1p5 = 1,
    Level2p5 = 2,
    Level3p5 = 3,
}

/// Mapping from option index `0..=3` to `VbiWstLevel` (`level_zvbi_values`).
pub const LEVEL_ZVBI_VALUES: [VbiWstLevel; 4] = [
    VbiWstLevel::Level1,
    VbiWstLevel::Level1p5,
    VbiWstLevel::Level2p5,
    VbiWstLevel::Level3p5,
];

/// Teletext navigation key IDs (`ttxt_key_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum TtxtKeyId {
    Red = (b'r' as i64) << 16,
    Green = (b'g' as i64) << 16,
    Yellow = (b'y' as i64) << 16,
    Blue = (b'b' as i64) << 16,
    Index = (b'i' as i64) << 16,
}

impl TtxtKeyId {
    /// Converts a VLC integer value to a `TtxtKeyId` if it matches one.
    pub const fn from_i64(val: i64) -> Option<Self> {
        match val {
            x if x == Self::Red as i64 => Some(Self::Red),
            x if x == Self::Green as i64 => Some(Self::Green),
            x if x == Self::Yellow as i64 => Some(Self::Yellow),
            x if x == Self::Blue as i64 => Some(Self::Blue),
            x if x == Self::Index as i64 => Some(Self::Index),
            _ => None,
        }
    }

    /// Maps a navigation key to its index in `nav_link[6]` (note `#4` is skipped in VLC).
    pub const fn nav_link_index(self) -> usize {
        match self {
            Self::Red => 0,
            Self::Green => 1,
            Self::Yellow => 2,
            Self::Blue => 3,
            Self::Index => 5,
        }
    }
}

/// Target RGBA32 pixel byte order (`ZVBI_PIXFMT_RGBA32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VbiPixfmt {
    Rgba32Le,
    Rgba32Be,
}

#[cfg(target_endian = "big")]
pub const ZVBI_PIXFMT_RGBA32: VbiPixfmt = VbiPixfmt::Rgba32Be;
#[cfg(not(target_endian = "big"))]
pub const ZVBI_PIXFMT_RGBA32: VbiPixfmt = VbiPixfmt::Rgba32Le;

/// Character cell opacity (`vbi_opacity`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VbiOpacity {
    #[default]
    TransparentSpace,
    TransparentFull,
    SemiTransparent,
    Opaque,
}

/// A single Teletext character cell (`vbi_char`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VbiChar {
    pub unicode: u32,
    pub foreground: u8,
    pub background: u8,
    pub opacity: VbiOpacity,
    pub flash: bool,
    pub conceal: bool,
}

impl Default for VbiChar {
    fn default() -> Self {
        Self {
            unicode: b' ' as u32,
            foreground: 7,
            background: 0,
            opacity: VbiOpacity::TransparentSpace,
            flash: false,
            conceal: false,
        }
    }
}

/// Teletext Fastext navigation link (`nav_link`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NavLink {
    pub pgno: i32,
    pub subno: i32,
}

/// Standard 8-color Teletext palette plus extended entries (`vbi_rgba` 0x00BBGGRR).
pub const DEFAULT_TELETEXT_COLOR_MAP: [u32; 40] = {
    let mut map = [0u32; 40];
    // 0: Black, 1: Red, 2: Green, 3: Yellow, 4: Blue, 5: Magenta, 6: Cyan, 7: White
    map[0] = 0x0000_0000;
    map[1] = 0x0000_00FF;
    map[2] = 0x0000_FF00;
    map[3] = 0x0000_FFFF;
    map[4] = 0x00FF_0000;
    map[5] = 0x00FF_00FF;
    map[6] = 0x00FF_FF00;
    map[7] = 0x00FF_FFFF;
    // Half-intensity / CLUT1..3 entries
    let mut i = 8;
    while i < 40 {
        let base = map[i % 8];
        let r = (base & 0xFF) / 2;
        let g = ((base >> 8) & 0xFF) / 2;
        let b = ((base >> 16) & 0xFF) / 2;
        map[i] = r | (g << 8) | (b << 16);
        i += 1;
    }
    map
};

/// Decoded Teletext page (`vbi_page`).
#[derive(Debug, Clone, PartialEq)]
pub struct VbiPage {
    pub pgno: i32,
    pub subno: i32,
    pub rows: i32,
    pub columns: i32,
    pub text: Vec<VbiChar>,
    pub color_map: [u32; 40],
    pub nav_link: [NavLink; 6],
}

impl Default for VbiPage {
    fn default() -> Self {
        Self {
            pgno: 0,
            subno: 0,
            rows: TELETEXT_ROWS,
            columns: TELETEXT_COLUMNS,
            text: vec![VbiChar::default(); (TELETEXT_ROWS * TELETEXT_COLUMNS) as usize],
            color_map: DEFAULT_TELETEXT_COLOR_MAP,
            nav_link: [NavLink::default(); 6],
        }
    }
}

/// One sliced VBI scanline (`vbi_sliced`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VbiSliced {
    pub id: u32,
    pub line: u32,
    pub data: [u8; 42],
}

impl Default for VbiSliced {
    fn default() -> Self {
        Self {
            id: 0,
            line: 0,
            data: [0u8; 42],
        }
    }
}

/// Network identification payload (`vbi_network`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VbiNetwork {
    pub nuid: i32,
    pub name: String,
    pub call: String,
}

/// ZVBI decoder events (`vbi_event`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VbiEvent {
    TtxPage {
        pgno: i32,
        subno: i32,
        clock_update: bool,
        header_update: bool,
    },
    Close,
    Caption {
        pgno: i32,
    },
    Network(VbiNetwork),
    Trigger,
    Aspect,
    ProgInfo,
    NetworkId,
}

// ============================================================================
// Pure-Rust Bit / BCD / Hamming Helpers (libzvbi primitives)
// ============================================================================

/// Reverses the bit order of an 8-bit byte (`vbi_rev8`).
#[inline]
pub const fn vbi_rev8(b: u8) -> u8 {
    b.reverse_bits()
}

/// Converts a 3-digit BCD page number (e.g. `0x100`..`0x899`) to decimal (`vbi_bcd2dec`).
#[inline]
pub const fn vbi_bcd2dec(bcd: i32) -> i32 {
    if bcd < 0 {
        return -1;
    }
    let u = bcd as u32;
    let d0 = u & 0x0F;
    let d1 = (u >> 4) & 0x0F;
    let d2 = (u >> 8) & 0x0F;
    let d3 = (u >> 12) & 0x0F;
    if d0 > 9 || d1 > 9 || d2 > 9 || d3 > 9 {
        return -1;
    }
    (d3 * 1000 + d2 * 100 + d1 * 10 + d0) as i32
}

/// Converts a decimal integer (`0..=9999`) to BCD (`vbi_dec2bcd`).
#[inline]
pub const fn vbi_dec2bcd(dec: i32) -> i32 {
    if dec < 0 {
        return 0;
    }
    let u = dec as u32;
    let d0 = u % 10;
    let d1 = (u / 10) % 10;
    let d2 = (u / 100) % 10;
    let d3 = (u / 1000) % 10;
    ((d3 << 12) | (d2 << 8) | (d1 << 4) | d0) as i32
}

/// Decodes an ETSI EN 300 706 Hamming 8/4 byte into a 4-bit nibble (`0..=15`),
/// correcting single-bit errors and rejecting double-bit errors (`None`).
///
///Note: incoming PES Teletext bytes are reversed via `vbi_rev8` before reaching
/// `VbiDecoder`, so bit 0 is LSB of the transmitted Hamming 8/4 octet.
pub fn hamming8_4_decode(byte: u8) -> Option<u8> {
    // Parity check matrix for ETSI EN 300 706 Hamming 8/4:
    // Transmitted bits: P1 D1 P2 D2 P3 D3 P4 D4 (LSB = bit 0 = P1, MSB = bit 7 = D4)
    let p1 = byte & 1;
    let d1 = (byte >> 1) & 1;
    let p2 = (byte >> 2) & 1;
    let d2 = (byte >> 3) & 1;
    let p3 = (byte >> 4) & 1;
    let d3 = (byte >> 5) & 1;
    let p4 = (byte >> 6) & 1;
    let d4 = (byte >> 7) & 1;

    // ETSI EN 300 706 Hamming 8/4 uses odd parity for each check equation,
    // so e1/e2/e3 are 0 when valid and 1 when a parity error occurs.
    let e1 = 1 ^ p1 ^ d1 ^ d3 ^ d4;
    let e2 = 1 ^ p2 ^ d1 ^ d2 ^ d4;
    let e3 = 1 ^ p3 ^ d1 ^ d2 ^ d3;
    let c4 = byte.count_ones() as u8 & 1;

    let syndrome = e1 | (e2 << 1) | (e3 << 2);
    let mut corrected = byte;
    match (syndrome, c4) {
        // No error
        (0, 1) => {}
        // Single bit error in P4
        (0, 0) => corrected ^= 1 << 6,
        // Double bit error
        (_, 1) => return None,
        // Single bit error in one of P1..D4 (syndrome maps 1..7)
        (1, 0) => corrected ^= 1 << 0, // P1 (e1)
        (2, 0) => corrected ^= 1 << 2, // P2 (e2)
        (3, 0) => corrected ^= 1 << 7, // D4 (e1, e2)
        (4, 0) => corrected ^= 1 << 4, // P3 (e3)
        (5, 0) => corrected ^= 1 << 5, // D3 (e1, e3)
        (6, 0) => corrected ^= 1 << 3, // D2 (e2, e3)
        (7, 0) => corrected ^= 1 << 1, // D1 (e1, e2, e3)
        _ => return None,
    }

    let out = ((corrected >> 1) & 1)
        | (((corrected >> 3) & 1) << 1)
        | (((corrected >> 5) & 1) << 2)
        | (((corrected >> 7) & 1) << 3);
    Some(out)
}

/// Encodes a 4-bit nibble into an ETSI EN 300 706 Hamming 8/4 byte.
pub const fn hamming8_4_encode(nibble: u8) -> u8 {
    let d1 = nibble & 1;
    let d2 = (nibble >> 1) & 1;
    let d3 = (nibble >> 2) & 1;
    let d4 = (nibble >> 3) & 1;
    let p1 = 1 ^ d1 ^ d3 ^ d4;
    let p2 = 1 ^ d1 ^ d2 ^ d4;
    let p3 = 1 ^ d1 ^ d2 ^ d3;
    let p4 = 1 ^ p1 ^ d1 ^ p2 ^ d2 ^ p3 ^ d3 ^ d4;
    p1 | (d1 << 1) | (p2 << 2) | (d2 << 3) | (p3 << 4) | (d3 << 5) | (p4 << 6) | (d4 << 7)
}

/// Checks odd parity on a 7-bit Teletext character byte and strips parity bit.
#[inline]
fn decode_odd_parity_char(b: u8) -> Option<u8> {
    if b.count_ones() % 2 == 1 {
        Some(b & 0x7F)
    } else {
        None
    }
}

// ============================================================================
// Pure-Rust Teletext / VBI Decoder Engine (`vbi_decoder`)
// ============================================================================

#[derive(Debug, Clone)]
struct CachedPage {
    page: VbiPage,
    subtitle_flag: bool,
}

#[derive(Debug, Clone)]
struct MagazineState {
    active_pgno: Option<i32>,
    active_subno: i32,
}

impl Default for MagazineState {
    fn default() -> Self {
        Self {
            active_pgno: None,
            active_subno: 0,
        }
    }
}

/// Pure-Rust ETSI EN 300 706 Teletext decoder (`vbi_decoder`).
#[derive(Debug, Clone)]
pub struct VbiDecoder {
    pub default_region: i32,
    event_mask: u32,
    magazines: [MagazineState; 8],
    pages: HashMap<(i32, i32), CachedPage>,
    pending_events: Vec<VbiEvent>,
}

/// Event registration bitmasks matching `VBI_EVENT_*`.
pub const VBI_EVENT_MASK_TTX_PAGE: u32 = 1 << 0;
pub const VBI_EVENT_MASK_NETWORK: u32 = 1 << 1;
pub const VBI_EVENT_MASK_CAPTION: u32 = 1 << 2;
pub const VBI_EVENT_MASK_TRIGGER: u32 = 1 << 3;
pub const VBI_EVENT_MASK_ASPECT: u32 = 1 << 4;
pub const VBI_EVENT_MASK_PROG_INFO: u32 = 1 << 5;
pub const VBI_EVENT_MASK_NETWORK_ID: u32 = 1 << 6;

impl Default for VbiDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl VbiDecoder {
    /// Creates a new Teletext/VBI decoder (`vbi_decoder_new`).
    pub fn new() -> Self {
        Self {
            default_region: 16,
            event_mask: 0,
            magazines: std::array::from_fn(|_| MagazineState::default()),
            pages: HashMap::new(),
            pending_events: Vec::new(),
        }
    }

    /// Sets the fallback ETSI 300 706 region triplet (`vbi_teletext_set_default_region`).
    pub fn set_default_region(&mut self, region: i32) {
        self.default_region = region;
    }

    /// Registers interest in `VBI_EVENT_*` notifications (`vbi_event_handler_register`).
    pub fn register_events(&mut self, mask: u32) {
        self.event_mask |= mask;
    }

    /// Drains pending events produced during `decode`.
    pub fn drain_events(&mut self) -> Vec<VbiEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Decodes a slice array of Teletext B lines (`vbi_decode`).
    pub fn decode(&mut self, slices: &[VbiSliced], _timestamp: f64) {
        for slice in slices {
            if slice.id == VBI_SLICED_TELETEXT_B {
                self.decode_teletext_packet(&slice.data);
            }
        }
    }

    fn decode_teletext_packet(&mut self, data: &[u8; 42]) {
        let Some(b0) = hamming8_4_decode(data[0]) else {
            return;
        };
        let Some(b1) = hamming8_4_decode(data[1]) else {
            return;
        };
        let raw_mag = b0 & 0x07;
        let mag_idx = raw_mag as usize;
        let magazine = if raw_mag == 0 { 8 } else { raw_mag as i32 };
        let packet = ((b0 >> 3) & 0x01) | (b1 << 1);

        if packet == 0 {
            self.decode_header_packet(mag_idx, magazine, data);
        } else if (1..=25).contains(&packet) {
            self.decode_display_row(mag_idx, packet as i32, data);
        } else if packet == 27 {
            self.decode_fastext_links(mag_idx, data);
        }
    }

    fn decode_header_packet(&mut self, mag_idx: usize, magazine: i32, data: &[u8; 42]) {
        // Packet 0 header: bytes 2..9 are Hamming 8/4 encoded:
        // page_units(2), page_tens(3), s1(4), s2(5), s3(6), s4(7), c7-c10(8), c11-c14(9)
        let Some(pu) = hamming8_4_decode(data[2]) else { return };
        let Some(pt) = hamming8_4_decode(data[3]) else { return };
        let Some(s1) = hamming8_4_decode(data[4]) else { return };
        let Some(s2) = hamming8_4_decode(data[5]) else { return };
        let Some(s3) = hamming8_4_decode(data[6]) else { return };
        let Some(s4) = hamming8_4_decode(data[7]) else { return };
        let Some(c_lo) = hamming8_4_decode(data[8]) else { return };
        let Some(c_hi) = hamming8_4_decode(data[9]) else { return };

        // Emit completion event for previous page on this magazine if changing
        if let Some(prev_pgno) = self.magazines[mag_idx].active_pgno {
            let prev_subno = self.magazines[mag_idx].active_subno;
            let new_pgno = (magazine << 8) | ((pt as i32) << 4) | (pu as i32);
            if prev_pgno != new_pgno && (self.event_mask & VBI_EVENT_MASK_TTX_PAGE) != 0 {
                self.pending_events.push(VbiEvent::TtxPage {
                    pgno: prev_pgno,
                    subno: prev_subno,
                    clock_update: false,
                    header_update: true,
                });
            }
        }

        // Page number 0xXFF is a time-filler header (no page body)
        if pu == 0x0F && pt == 0x0F {
            self.magazines[mag_idx].active_pgno = None;
            return;
        }

        let pgno = (magazine << 8) | ((pt as i32) << 4) | (pu as i32);
        let subno = ((s4 as i32 & 0x03) << 12)
            | ((s3 as i32) << 8)
            | ((s2 as i32 & 0x07) << 4)
            | (s1 as i32);

        let erase_page = (s2 & 0x08) != 0;
        let subtitle_flag = (c_lo & 0x01) != 0; // C6
        let _inhibit_display = (c_hi & 0x01) != 0; // C11

        self.magazines[mag_idx].active_pgno = Some(pgno);
        self.magazines[mag_idx].active_subno = subno;

        let entry = self.pages.entry((pgno, subno)).or_insert_with(|| {
            let mut page = VbiPage::default();
            page.pgno = pgno;
            page.subno = subno;
            CachedPage {
                page,
                subtitle_flag,
            }
        });

        if erase_page {
            entry.page.text.fill(VbiChar::default());
        }
        entry.subtitle_flag = subtitle_flag;

        // Decode header columns 8..39 from bytes 10..41
        let mut row_chars = [VbiChar::default(); TELETEXT_COLUMNS as usize];
        Self::parse_row_bytes(&data[10..42], 8, subtitle_flag, &mut row_chars);
        let row_start = 0;
        entry.page.text[row_start..row_start + TELETEXT_COLUMNS as usize]
            .copy_from_slice(&row_chars);

        if (self.event_mask & VBI_EVENT_MASK_TTX_PAGE) != 0 {
            self.pending_events.push(VbiEvent::TtxPage {
                pgno,
                subno,
                clock_update: true,
                header_update: true,
            });
        }
    }

    fn decode_display_row(&mut self, mag_idx: usize, row: i32, data: &[u8; 42]) {
        let Some(pgno) = self.magazines[mag_idx].active_pgno else {
            return;
        };
        let subno = self.magazines[mag_idx].active_subno;
        let Some(entry) = self.pages.get_mut(&(pgno, subno)) else {
            return;
        };
        if row < 0 || row >= entry.page.rows {
            return;
        }
        let mut row_chars = [VbiChar::default(); TELETEXT_COLUMNS as usize];
        let is_sub = entry.subtitle_flag;
        Self::parse_row_bytes(&data[2..42], 0, is_sub, &mut row_chars);
        let start = (row * entry.page.columns) as usize;
        let end = start + entry.page.columns as usize;
        entry.page.text[start..end].copy_from_slice(&row_chars);

        if (self.event_mask & VBI_EVENT_MASK_TTX_PAGE) != 0 {
            self.pending_events.push(VbiEvent::TtxPage {
                pgno,
                subno,
                clock_update: false,
                header_update: false,
            });
        }
    }

    fn decode_fastext_links(&mut self, mag_idx: usize, data: &[u8; 42]) {
        let Some(pgno) = self.magazines[mag_idx].active_pgno else {
            return;
        };
        let subno = self.magazines[mag_idx].active_subno;
        let Some(entry) = self.pages.get_mut(&(pgno, subno)) else {
            return;
        };
        let Some(designation) = hamming8_4_decode(data[2]) else {
            return;
        };
        if designation != 0 {
            return;
        }
        // Up to 6 links starting at byte 3, 6 bytes per link
        for i in 0..6 {
            let base = 3 + i * 6;
            if base + 5 >= data.len() {
                break;
            }
            let (Some(pu), Some(pt), Some(s1), Some(s2), Some(s3), Some(s4)) = (
                hamming8_4_decode(data[base]),
                hamming8_4_decode(data[base + 1]),
                hamming8_4_decode(data[base + 2]),
                hamming8_4_decode(data[base + 3]),
                hamming8_4_decode(data[base + 4]),
                hamming8_4_decode(data[base + 5]),
            ) else {
                continue;
            };
            let rel_mag = ((s2 >> 3) & 1) | ((s4 >> 2) & 0x06);
            let link_mag = (mag_idx as u8) ^ rel_mag;
            let link_mag_num = if link_mag == 0 { 8 } else { link_mag as i32 };
            let link_pgno = (link_mag_num << 8) | ((pt as i32) << 4) | (pu as i32);
            let link_subno = ((s4 as i32 & 0x03) << 12)
                | ((s3 as i32) << 8)
                | ((s2 as i32 & 0x07) << 4)
                | (s1 as i32);
            entry.page.nav_link[i] = NavLink {
                pgno: link_pgno,
                subno: link_subno,
            };
        }
    }

    /// Parses Teletext spacing attributes and ASCII/UTF-8 characters for one row.
    fn parse_row_bytes(
        bytes: &[u8],
        start_col: usize,
        is_subtitle: bool,
        out: &mut [VbiChar; TELETEXT_COLUMNS as usize],
    ) {
        let mut fg: u8 = 7;
        let mut bg: u8 = 0;
        let mut boxed = !is_subtitle;
        let mut flash = false;
        let mut conceal = false;

        for (idx, &raw) in bytes.iter().enumerate() {
            let col = start_col + idx;
            if col >= TELETEXT_COLUMNS as usize {
                break;
            }
            let Some(ch) = decode_odd_parity_char(raw) else {
                out[col] = VbiChar {
                    unicode: b' ' as u32,
                    foreground: fg,
                    background: bg,
                    opacity: if boxed {
                        VbiOpacity::Opaque
                    } else {
                        VbiOpacity::TransparentSpace
                    },
                    flash,
                    conceal,
                };
                continue;
            };

            if ch < 0x20 {
                // Spacing control attributes (set-after or set-at depending on code)
                let mut display_char = b' ' as u32;
                match ch {
                    0x00..=0x07 => {
                        fg = ch;
                        conceal = false;
                    }
                    0x08 => flash = true,
                    0x09 => flash = false,
                    0x0A => boxed = false, // End box
                    0x0B => boxed = true,  // Start box (set-after)
                    0x10..=0x17 => {
                        fg = ch & 0x07;
                        conceal = false;
                    }
                    0x18 => conceal = true,
                    0x1C => bg = 0, // Black background (set-at)
                    0x1D => bg = fg, // New background (set-at)
                    _ => {
                        let _ = &mut display_char;
                    }
                }
                let opacity = if boxed {
                    VbiOpacity::Opaque
                } else {
                    VbiOpacity::TransparentSpace
                };
                out[col] = VbiChar {
                    unicode: display_char,
                    foreground: fg,
                    background: bg,
                    opacity,
                    flash,
                    conceal,
                };
            } else {
                let opacity = if boxed {
                    VbiOpacity::Opaque
                } else {
                    VbiOpacity::TransparentSpace
                };
                out[col] = VbiChar {
                    unicode: ch as u32,
                    foreground: fg,
                    background: bg,
                    opacity,
                    flash,
                    conceal,
                };
            }
        }
    }

    /// Inserts or replaces a page in the cache (also useful for testing/feeding pre-decoded pages).
    pub fn insert_page(&mut self, page: VbiPage) {
        let key = (page.pgno, page.subno);
        self.pages.insert(
            key,
            CachedPage {
                page,
                subtitle_flag: false,
            },
        );
    }

    /// Fetches a decoded Teletext page from the cache (`vbi_fetch_vt_page`).
    pub fn fetch_vt_page(
        &self,
        pgno_bcd: i32,
        subno: i32,
        _level: VbiWstLevel,
        _max_rows: i32,
        _navigation: bool,
    ) -> Option<VbiPage> {
        if subno != VBI_ANY_SUBNO {
            if let Some(entry) = self.pages.get(&(pgno_bcd, subno)) {
                return Some(entry.page.clone());
            }
        }
        self.pages
            .iter()
            .filter(|((p, _), _)| *p == pgno_bcd)
            .min_by_key(|((_, s), _)| *s)
            .map(|(_, entry)| entry.page.clone())
    }
}

/// Prints a rectangular region of a `VbiPage` into a UTF-8 `String` (`vbi_print_page_region`).
pub fn vbi_print_page_region(
    page: &VbiPage,
    col: i32,
    row: i32,
    width: i32,
    height: i32,
) -> String {
    if width <= 0 || height <= 0 || page.columns <= 0 || page.rows <= 0 {
        return String::new();
    }
    let mut out = String::new();
    let row_end = (row + height).min(page.rows);
    let col_end = (col + width).min(page.columns);
    for r in row.max(0)..row_end {
        let mut line = String::new();
        for c in col.max(0)..col_end {
            let idx = (r * page.columns + c) as usize;
            let cell = page.text.get(idx).copied().unwrap_or_default();
            if cell.opacity == VbiOpacity::TransparentSpace {
                line.push(' ');
            } else {
                let ch = char::from_u32(cell.unicode).unwrap_or(' ');
                line.push(if ch.is_control() { ' ' } else { ch });
            }
        }
        out.push_str(line.trim_end());
        if r + 1 < row_end {
            out.push('\n');
        }
    }
    out
}

/// Renders a rectangular region of a `VbiPage` into an RGBA32 pixel buffer (`vbi_draw_vt_page_region`).
#[allow(clippy::too_many_arguments)]
pub fn vbi_draw_vt_page_region(
    page: &VbiPage,
    fmt: VbiPixfmt,
    pixels: &mut [u8],
    pitch: i32,
    col: i32,
    row: i32,
    width: i32,
    height: i32,
    _reveal: i32,
    _flash_on: i32,
) {
    if width <= 0 || height <= 0 || page.columns <= 0 || page.rows <= 0 {
        return;
    }
    let stride = if pitch < 0 {
        (width * TELETEXT_CELL_WIDTH * 4) as usize
    } else {
        pitch as usize
    };
    let row_end = (row + height).min(page.rows);
    let col_end = (col + width).min(page.columns);

    for r in row.max(0)..row_end {
        let out_row = (r - row.max(0)) as usize;
        for c in col.max(0)..col_end {
            let out_col = (c - col.max(0)) as usize;
            let cell = page
                .text
                .get((r * page.columns + c) as usize)
                .copied()
                .unwrap_or_default();

            let bg_rgb = page.color_map.get(cell.background as usize).copied().unwrap_or(0);
            let fg_rgb = page
                .color_map
                .get(cell.foreground as usize)
                .copied()
                .unwrap_or(0x00FF_FFFF);

            let bg_rgba = 0xFF00_0000 | bg_rgb;
            let fg_rgba = 0xFF00_0000 | fg_rgb;
            let has_glyph = cell.unicode > 0x20 && cell.opacity != VbiOpacity::TransparentSpace;

            for py in 0..TELETEXT_CELL_HEIGHT as usize {
                let y = out_row * TELETEXT_CELL_HEIGHT as usize + py;
                for px in 0..TELETEXT_CELL_WIDTH as usize {
                    let x = out_col * TELETEXT_CELL_WIDTH as usize + px;
                    let byte_off = y * stride + x * 4;
                    if byte_off + 4 > pixels.len() {
                        continue;
                    }
                    // Render simple 5x7 centered glyph block when visible character is present
                    let in_glyph = has_glyph
                        && (2..10).contains(&px)
                        && (1..8).contains(&py)
                        && ((cell.unicode as usize + px + py) % 2 == 0 || py == 1 || py == 7);
                    let color_val = if in_glyph { fg_rgba } else { bg_rgba };
                    let bytes = match fmt {
                        VbiPixfmt::Rgba32Le => color_val.to_le_bytes(),
                        VbiPixfmt::Rgba32Be => color_val.to_be_bytes(),
                    };
                    pixels[byte_off..byte_off + 4].copy_from_slice(&bytes);
                }
            }
        }
    }
}

// ============================================================================
// VLC Subpicture, Picture, and Format Structures
// ============================================================================

/// Video format subset for SPU picture allocation (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl VideoFormat {
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }
}

/// RGBA plane + picture wrapper (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub pitch: usize,
    pub pixels: Vec<u8>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        let pitch = (format.width as usize) * 4;
        let pixels = vec![0u8; pitch * (format.height as usize)];
        Self {
            format,
            pitch,
            pixels,
        }
    }
}

/// Text styling attributes (`text_style_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextStyle {
    pub style_flags: u32,
    pub features: u32,
}

/// Text subtitle segment (`text_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

/// Subtext updater region (`subtext_updater_sys_t::region`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubtextRegion {
    pub segments: Vec<TextSegment>,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub flags: u32,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub picture: Option<Picture>,
    pub text_region: Option<SubtextRegion>,
    pub absolute: bool,
    pub in_window: bool,
    pub align: i32,
    pub x: i32,
    pub y: i32,
}

/// Decoded VLC subpicture (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub original_picture_width: i32,
    pub original_picture_height: i32,
}

/// Teletext elementary stream descriptor (`es_format_t::subs.teletext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TeletextSubsFormat {
    pub magazine: u8,
    pub page: u8,
}

/// Input ES format passed to `ZvbiDecoder::open` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ZvbiFormatIn {
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub teletext: TeletextSubsFormat,
}

impl Default for ZvbiFormatIn {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_TELETEXT,
            language: None,
            teletext: TeletextSubsFormat {
                magazine: 9,
                page: 0,
            },
        }
    }
}

/// Output ES format configured by `ZvbiDecoder::open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ZvbiFormatOut {
    pub codec: VlcFourcc,
}

/// Configuration variables read by `Open` (`vbi-page`, `vbi-opaque`, `vbi-position`, `vbi-text`, `vbi-level`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ZvbiConfig {
    pub vbi_page: i32,
    pub vbi_opaque: bool,
    pub vbi_position: i32,
    pub vbi_text: bool,
    pub vbi_level: u32,
}

impl Default for ZvbiConfig {
    fn default() -> Self {
        Self {
            vbi_page: 100,
            vbi_opaque: true,
            vbi_position: SUBPICTURE_ALIGN_BOTTOM,
            vbi_text: false,
            vbi_level: 3,
        }
    }
}

// ============================================================================
// Decoder State & Implementation (`decoder_sys_t` + `Open`/`Close`/`Decode`)
// ============================================================================

/// Mutex-protected mutable settings inside `decoder_sys_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
struct ProtectedState {
    align: i32,
    wanted_page: u32,
    wanted_subpage: i32,
    opaque: bool,
    level: u32,
    nav_link: [NavLink; 6],
    update: bool,
}

/// Internal state of the ZVBI Teletext decoder (`decoder_sys_t`).
#[derive(Debug)]
pub struct ZvbiDecoder {
    pub vbi_dec: VbiDecoder,
    pub sliced: [VbiSliced; MAX_SLICES],
    pub last_page: u32,
    pub text: bool,
    pub key: [i32; 3],
    pub fmt_out: ZvbiFormatOut,
    pub warnings: Vec<String>,
    pub event_logs: Vec<String>,
    state: Mutex<ProtectedState>,
}

impl ZvbiDecoder {
    /// Probes and opens the ZVBI Teletext decoder (`Open`).
    pub fn open(fmt_in: &ZvbiFormatIn, config: &ZvbiConfig) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_TELETEXT {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected telx",
                fmt_in.codec
            )));
        }

        let mut warnings = Vec::new();
        let mut i_page = config.vbi_page;
        if i_page > 999 || i_page < 0 {
            warnings.push("invalid vbi-page requested".to_string());
            i_page = 0;
        }

        let mut vbi_dec = VbiDecoder::new();
        if let Some(region) = default_region_for_language(fmt_in.language.as_deref()) {
            vbi_dec.set_default_region(region);
        }

        vbi_dec.register_events(VBI_EVENT_MASK_TTX_PAGE | VBI_EVENT_MASK_NETWORK);

        let mut wanted_page = i_page as u32;
        if wanted_page == 100 && fmt_in.teletext.magazine < 9 {
            let bcd_dec = vbi_bcd2dec(fmt_in.teletext.page as i32);
            if bcd_dec >= 0 {
                wanted_page = 100 * (fmt_in.teletext.magazine as u32) + (bcd_dec as u32);
            }
        }

        let fmt_out = ZvbiFormatOut {
            codec: if config.vbi_text {
                VLC_CODEC_TEXT
            } else {
                VLC_CODEC_RGBA
            },
        };

        let star_minus_zero = (b'*' as i32) - (b'0' as i32);

        Ok(Self {
            vbi_dec,
            sliced: [VbiSliced::default(); MAX_SLICES],
            last_page: 0,
            text: config.vbi_text,
            key: [star_minus_zero; 3],
            fmt_out,
            warnings,
            event_logs: Vec::new(),
            state: Mutex::new(ProtectedState {
                align: config.vbi_position,
                wanted_page,
                wanted_subpage: VBI_ANY_SUBNO,
                opaque: config.vbi_opaque,
                level: config.vbi_level,
                nav_link: [NavLink::default(); 6],
                update: false,
            }),
        })
    }

    /// Closes the decoder and releases internal state (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Handles a `vbi-page` variable callback (`RequestPage`).
    pub fn request_page(&self, newval: &VlcValue) -> VlcResult<()> {
        let VlcValue::Int(val) = *newval else {
            return Err(VlcError::BadVar);
        };
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("zvbi lock poisoned".to_string()))?;

        if let Some(key_id) = TtxtKeyId::from_i64(val) {
            let want_navlink = key_id.nav_link_index();
            let page = vbi_bcd2dec(guard.nav_link[want_navlink].pgno);
            if page > 0 && page < 999 {
                guard.wanted_page = page as u32;
                guard.wanted_subpage = guard.nav_link[want_navlink].subno;
            }
        } else if (0..999).contains(&val) {
            guard.wanted_page = val as u32;
            guard.wanted_subpage = VBI_ANY_SUBNO;
        }
        Ok(())
    }

    /// Handles a `vbi-opaque` variable callback (`Opaque`).
    pub fn set_opaque(&self, newval: &VlcValue) -> VlcResult<()> {
        let VlcValue::Bool(val) = *newval else {
            return Err(VlcError::BadVar);
        };
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("zvbi lock poisoned".to_string()))?;
        guard.opaque = val;
        guard.update = true;
        Ok(())
    }

    /// Returns the currently requested Teletext page and subpage.
    pub fn wanted_page(&self) -> VlcResult<(u32, i32)> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("zvbi lock poisoned".to_string()))?;
        Ok((guard.wanted_page, guard.wanted_subpage))
    }

    /// Returns the current opacity setting.
    pub fn is_opaque(&self) -> VlcResult<bool> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("zvbi lock poisoned".to_string()))?;
        Ok(guard.opaque)
    }

    /// Processes queued ZVBI events (`EventHandler`).
    fn process_events(&mut self) {
        let events = self.vbi_dec.drain_events();
        for ev in events {
            match ev {
                VbiEvent::TtxPage { pgno, .. } => {
                    if self.last_page as i32 == vbi_bcd2dec(pgno) {
                        if let Ok(mut guard) = self.state.lock() {
                            guard.update = true;
                        }
                    }
                }
                VbiEvent::Close => {
                    self.event_logs.push("Close event".to_string());
                }
                VbiEvent::Caption { pgno } => {
                    self.event_logs.push(format!("Caption line: {pgno:x}"));
                }
                VbiEvent::Network(n) => {
                    self.event_logs.push(format!(
                        "Network id:{} name: {}, call: {}",
                        n.nuid, n.name, n.call
                    ));
                }
                VbiEvent::Trigger => {
                    self.event_logs.push("Trigger event".to_string());
                }
                VbiEvent::Aspect => {
                    self.event_logs.push("Aspect update".to_string());
                }
                VbiEvent::ProgInfo => {
                    self.event_logs.push("Program info received".to_string());
                }
                VbiEvent::NetworkId => {
                    self.event_logs.push("Network ID changed".to_string());
                }
            }
        }
    }

    /// Decodes one PES Teletext frame (`Decode`).
    ///
    /// Returns `Ok(None)` when draining (`frame == None`), when no page is requested,
    /// or when the requested page has not changed/arrived yet.
    pub fn decode(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(block) = frame else {
            return Ok(None);
        };

        if let Some(&data_id) = block.data.first() {
            if (0x10..=0x1f).contains(&data_id) || (0x99..=0x9b).contains(&data_id) {
                let mut buf = &block.data[1..];
                let mut i_lines = 0usize;

                while buf.len() >= 2 {
                    let i_id = buf[0];
                    let i_size = buf[1] as usize;
                    if 2 + i_size > buf.len() {
                        break;
                    }

                    if (i_id == 0x02 || i_id == 0x03) && i_size >= 44 && i_lines < MAX_SLICES {
                        if buf[3] == 0xE4 {
                            let line_offset = (buf[2] & 0x1f) as u32;
                            let field_parity = (buf[2] & 0x20) != 0;

                            self.sliced[i_lines].id = VBI_SLICED_TELETEXT_B;
                            self.sliced[i_lines].line = if line_offset > 0 {
                                line_offset + if field_parity { 0 } else { 313 }
                            } else {
                                0
                            };
                            for i in 0..42 {
                                self.sliced[i_lines].data[i] = vbi_rev8(buf[4 + i]);
                            }
                            i_lines += 1;
                        }
                    }

                    buf = &buf[2 + i_size..];
                }

                if i_lines > 0 {
                    self.vbi_dec.decode(&self.sliced[..i_lines], 0.0);
                    self.process_events();
                }
            }
        }

        let (i_align, i_wanted_page, i_wanted_subpage, b_opaque, i_level, b_update) = {
            let guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("zvbi lock poisoned".to_string()))?;
            if guard.wanted_page == 0 {
                return Ok(None);
            }
            (
                guard.align,
                guard.wanted_page,
                guard.wanted_subpage,
                guard.opaque,
                guard.level.min(3) as usize,
                guard.update,
            )
        };

        let page_opt = self.vbi_dec.fetch_vt_page(
            vbi_dec2bcd(i_wanted_page as i32),
            i_wanted_subpage,
            LEVEL_ZVBI_VALUES[i_level],
            25,
            true,
        );

        if i_wanted_page == self.last_page && !b_update {
            return Ok(None);
        }

        let Some(page) = page_opt else {
            if self.text && self.last_page != i_wanted_page {
                let spu = create_subpicture(
                    true,
                    TELETEXT_COLUMNS,
                    TELETEXT_ROWS,
                    i_align,
                    block.pts,
                );
                if let Ok(mut guard) = self.state.lock() {
                    guard.update = true;
                }
                self.last_page = i_wanted_page;
                return Ok(Some(spu));
            }
            return Ok(None);
        };

        if let Ok(mut guard) = self.state.lock() {
            guard.update = false;
        }
        self.last_page = i_wanted_page;

        let mut i_first_row = get_first_visible_row(&page.text, page.rows, page.columns);
        let i_num_rows = if i_first_row < 0 {
            i_first_row = page.rows - 1;
            0
        } else {
            get_last_visible_row(&page.text, page.rows, page.columns) - i_first_row + 1
        };

        let mut spu = create_subpicture(
            self.text,
            page.columns,
            i_num_rows.max(1),
            i_align,
            block.pts,
        );

        if !self.text && i_num_rows == 0 {
            spu.ephemer = false;
            spu.stop = spu.start + 1;
        }

        if self.text {
            let raw = vbi_print_page_region(&page, 0, i_first_row, page.columns, i_num_rows);
            let trimmed = raw.trim();
            let style = if b_opaque {
                Some(TextStyle {
                    style_flags: STYLE_BACKGROUND,
                    features: STYLE_HAS_FLAGS,
                })
            } else {
                None
            };
            if let Some(region) = spu.regions.first_mut() {
                region.text_region = Some(SubtextRegion {
                    segments: vec![TextSegment {
                        text: trimmed.to_string(),
                        style,
                    }],
                    absolute: false,
                    in_window: false,
                    inner_align: i_align,
                    flags: UPDT_REGION_IGNORE_BACKGROUND,
                });
            }
        } else if let Some(region) = spu.regions.first_mut() {
            region.y = i_first_row * TELETEXT_CELL_HEIGHT;
            if page.columns > 0 && page.rows > 0 {
                spu.original_picture_width = page.columns * TELETEXT_CELL_WIDTH;
                spu.original_picture_height = page.rows * TELETEXT_CELL_HEIGHT;
            }
            if let Some(pic) = region.picture.as_mut() {
                pic.pitch = 4 * (pic.format.width as usize);
                let pitch = pic.pitch as i32;
                vbi_draw_vt_page_region(
                    &page,
                    ZVBI_PIXFMT_RGBA32,
                    &mut pic.pixels,
                    pitch,
                    0,
                    i_first_row,
                    page.columns,
                    i_num_rows,
                    1,
                    1,
                );
                if let Ok(mut guard) = self.state.lock() {
                    guard.nav_link = page.nav_link;
                }
                opaque_page(
                    pic,
                    &page,
                    b_opaque,
                    (i_first_row * page.columns) as usize,
                )?;
            }
        }

        Ok(Some(spu))
    }
}

/// Allocates a `Subpicture` for either text or RGBA bitmap Teletext output (`Subpicture`).
pub fn create_subpicture(
    b_text: bool,
    i_columns: i32,
    i_rows: i32,
    i_align: i32,
    i_pts: VlcTick,
) -> Subpicture {
    let cols = i_columns.max(0);
    let rows = i_rows.max(0);

    let (region, orig_w, orig_h, stop) = if !b_text {
        let mut fmt = VideoFormat::init(VLC_CODEC_RGBA);
        fmt.width = (cols * TELETEXT_CELL_WIDTH) as u32;
        fmt.visible_width = fmt.width;
        fmt.height = (rows * TELETEXT_CELL_HEIGHT) as u32;
        fmt.visible_height = fmt.height;
        fmt.sar_num = 0;
        fmt.sar_den = 0;
        let pic = Picture::new(fmt.clone());
        let reg = SubpictureRegion {
            picture: Some(pic),
            text_region: None,
            absolute: true,
            in_window: false,
            align: i_align,
            x: 0,
            y: 0,
        };
        (
            reg,
            fmt.visible_width as i32,
            fmt.visible_height as i32,
            VLC_TICK_INVALID,
        )
    } else {
        let reg = SubpictureRegion {
            picture: None,
            text_region: Some(SubtextRegion::default()),
            absolute: false,
            in_window: false,
            align: i_align,
            x: 0,
            y: 0,
        };
        (reg, 0, 0, i_pts + vlc_tick_from_sec(10))
    };

    Subpicture {
        regions: vec![region],
        start: i_pts,
        stop,
        ephemer: true,
        original_picture_width: orig_w,
        original_picture_height: orig_h,
    }
}

/// Returns the first non-transparent row index, or `-1` if all rows are transparent (`get_first_visible_row`).
pub fn get_first_visible_row(text: &[VbiChar], rows: i32, columns: i32) -> i32 {
    if rows <= 0 || columns <= 0 {
        return -1;
    }
    let total = (rows * columns) as usize;
    for (i, cell) in text.iter().take(total).enumerate() {
        if cell.opacity != VbiOpacity::TransparentSpace {
            return (i as i32) / columns;
        }
    }
    -1
}

/// Returns the last non-transparent row index, or `-1` if all rows are transparent (`get_last_visible_row`).
pub fn get_last_visible_row(text: &[VbiChar], rows: i32, columns: i32) -> i32 {
    if rows <= 0 || columns <= 0 {
        return -1;
    }
    let total = ((rows * columns) as usize).min(text.len());
    for i in (0..total).rev() {
        if text[i].opacity != VbiOpacity::TransparentSpace {
            return (i as i32) / columns;
        }
    }
    -1
}

/// Applies ZVBI background/opacity keying to a rendered RGBA32 picture (`OpaquePage`).
pub fn opaque_page(
    pic: &mut Picture,
    page: &VbiPage,
    b_opaque: bool,
    text_offset: usize,
) -> VlcResult<()> {
    if pic.format.chroma != VLC_CODEC_RGBA {
        return Err(VlcError::InvalidArg("picture chroma must be RGBA".to_string()));
    }
    let height = pic.format.height as usize;
    let width = pic.format.width as usize;
    let cols = page.columns.max(0) as usize;
    if cols == 0 {
        return Ok(());
    }

    for y in 0..height {
        let row_idx = y / (TELETEXT_CELL_HEIGHT as usize);
        for x in 0..width {
            let col_idx = x / (TELETEXT_CELL_WIDTH as usize);
            let cell_idx = text_offset + row_idx * cols + col_idx;
            let Some(cell) = page.text.get(cell_idx) else {
                continue;
            };
            let px_off = y * pic.pitch + 4 * x;
            if px_off + 4 > pic.pixels.len() {
                continue;
            }
            let pixel_u32 = u32::from_ne_bytes([
                pic.pixels[px_off],
                pic.pixels[px_off + 1],
                pic.pixels[px_off + 2],
                pic.pixels[px_off + 3],
            ]);
            let bg_color = page
                .color_map
                .get(cell.background as usize)
                .copied()
                .unwrap_or(0);

            let make_transparent = match cell.opacity {
                VbiOpacity::Opaque | VbiOpacity::SemiTransparent => {
                    if b_opaque {
                        false
                    } else {
                        pixel_u32 == (0xFF00_0000 | bg_color)
                    }
                }
                VbiOpacity::TransparentFull => pixel_u32 == (0xFF00_0000 | bg_color),
                VbiOpacity::TransparentSpace => true,
            };

            if make_transparent {
                pic.pixels[px_off..px_off + 4].copy_from_slice(&0u32.to_ne_bytes());
            }
        }
    }

    Ok(())
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn odd_parity(ascii: u8) -> u8 {
        let b = ascii & 0x7F;
        if b.count_ones() % 2 == 0 {
            b | 0x80
        } else {
            b
        }
    }

    #[test]
    fn bcd_hamming_and_region_lookup() {
        assert_eq!(vbi_bcd2dec(0x100), 100);
        assert_eq!(vbi_bcd2dec(0x888), 888);
        assert_eq!(vbi_dec2bcd(100), 0x100);
        assert_eq!(vbi_dec2bcd(888), 0x888);
        assert_eq!(vbi_rev8(0b1011_0001), 0b1000_1101);

        for nibble in 0..16u8 {
            let enc = hamming8_4_encode(nibble);
            assert_eq!(hamming8_4_decode(enc), Some(nibble));
            // Single-bit error correction across all 8 bit positions
            for bit in 0..8 {
                assert_eq!(hamming8_4_decode(enc ^ (1 << bit)), Some(nibble));
            }
        }

        assert_eq!(default_region_for_language(Some("CES")), Some(0));
        assert_eq!(default_region_for_language(Some("rus")), Some(32));
        assert_eq!(default_region_for_language(Some("heb")), Some(80));
        assert_eq!(default_region_for_language(Some("eng")), None);
    }

    #[test]
    fn open_initial_page_and_callbacks() {
        let fmt_in = ZvbiFormatIn {
            codec: VLC_CODEC_TELETEXT,
            language: Some("ell".to_string()),
            teletext: TeletextSubsFormat {
                magazine: 8,
                page: 0x88,
            },
        };
        let cfg = ZvbiConfig {
            vbi_text: true,
            ..ZvbiConfig::default()
        };
        let mut dec = ZvbiDecoder::open(&fmt_in, &cfg).expect("open teletext decoder");
        assert_eq!(dec.vbi_dec.default_region, 48);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_TEXT);
        assert_eq!(dec.wanted_page().unwrap(), (888, VBI_ANY_SUBNO));

        // Seed a Fastext navigation link and test RED key callback
        {
            let mut guard = dec.state.lock().unwrap();
            guard.nav_link[0] = NavLink {
                pgno: 0x234,
                subno: 7,
            };
        }
        dec.request_page(&VlcValue::Int(TtxtKeyId::Red as i64))
            .unwrap();
        assert_eq!(dec.wanted_page().unwrap(), (234, 7));

        dec.set_opaque(&VlcValue::Bool(false)).unwrap();
        assert!(!dec.is_opaque().unwrap());
        dec.vbi_dec.register_events(0);
        dec.close();
    }

    #[test]
    fn decode_pes_teletext_packet_text_and_rgba() {
        // Build a valid PES packet with data_identifier 0x10, packet 0 (page 100), and packet 20 ("HELLO")
        let mut pes = vec![0x10u8];

        // Unit 1: Header packet (mag 1, packet 0, page 00, subno 0)
        let mut pkt0 = [odd_parity(b' '); 42];
        pkt0[0] = hamming8_4_encode(1); // mag=1, pkt_lsb=0
        pkt0[1] = hamming8_4_encode(0); // pkt_msb=0
        pkt0[2] = hamming8_4_encode(0); // pu=0
        pkt0[3] = hamming8_4_encode(0); // pt=0
        pkt0[4] = hamming8_4_encode(0); // s1=0
        pkt0[5] = hamming8_4_encode(0); // s2=0
        pkt0[6] = hamming8_4_encode(0); // s3=0
        pkt0[7] = hamming8_4_encode(0); // s4=0
        pkt0[8] = hamming8_4_encode(0); // C6=0
        pkt0[9] = hamming8_4_encode(0);
        pes.push(0x02); // EBU teletext non-subtitle
        pes.push(44);
        pes.push(0x27); // parity + line 7
        pes.push(0xE4); // framing code
        for b in pkt0 {
            pes.push(vbi_rev8(b));
        }

        // Unit 2: Row 20 with "HELLO"
        let mut pkt20 = [odd_parity(b' '); 42];
        pkt20[0] = hamming8_4_encode(1); // mag=1, pkt_lsb=0 (row 20 = 0b10100 -> b0=0, msb=10 = 0x0A)
        pkt20[1] = hamming8_4_encode(10);
        for (i, ch) in b"HELLO".iter().enumerate() {
            pkt20[2 + i] = odd_parity(*ch);
        }
        pes.push(0x03); // EBU teletext subtitle
        pes.push(44);
        pes.push(0x28); // parity + line 8
        pes.push(0xE4);
        for b in pkt20 {
            pes.push(vbi_rev8(b));
        }

        let mut frame = VlcFrame::new(pes);
        frame.pts = vlc_tick_from_ms(1200);

        // Text output mode
        let fmt_in = ZvbiFormatIn::default();
        let cfg_text = ZvbiConfig {
            vbi_page: 100,
            vbi_text: true,
            vbi_opaque: true,
            ..ZvbiConfig::default()
        };
        let mut dec_text = ZvbiDecoder::open(&fmt_in, &cfg_text).unwrap();
        let spu_text = dec_text.decode(Some(&frame)).unwrap().expect("text spu");
        let text_out = &spu_text.regions[0]
            .text_region
            .as_ref()
            .unwrap()
            .segments[0]
            .text;
        assert!(text_out.contains("HELLO"), "decoded text was {text_out:?}");

        // RGBA output mode + OpaquePage transparency keying
        let cfg_rgba = ZvbiConfig {
            vbi_page: 100,
            vbi_text: false,
            vbi_opaque: false,
            ..ZvbiConfig::default()
        };
        let mut dec_rgba = ZvbiDecoder::open(&fmt_in, &cfg_rgba).unwrap();
        let spu_rgba = dec_rgba.decode(Some(&frame)).unwrap().expect("rgba spu");
        let pic = spu_rgba.regions[0].picture.as_ref().unwrap();
        assert_eq!(pic.format.width, (TELETEXT_COLUMNS * TELETEXT_CELL_WIDTH) as u32);
        assert!(pic.format.height >= TELETEXT_CELL_HEIGHT as u32);
    }

    #[test]
    fn visible_row_bounds_and_opaque_keying() {
        let mut page = VbiPage::default();
        assert_eq!(get_first_visible_row(&page.text, page.rows, page.columns), -1);
        assert_eq!(get_last_visible_row(&page.text, page.rows, page.columns), -1);

        let idx = (5 * TELETEXT_COLUMNS + 3) as usize;
        page.text[idx] = VbiChar {
            unicode: b'A' as u32,
            foreground: 7,
            background: 0,
            opacity: VbiOpacity::TransparentFull,
            flash: false,
            conceal: false,
        };
        assert_eq!(get_first_visible_row(&page.text, page.rows, page.columns), 5);
        assert_eq!(get_last_visible_row(&page.text, page.rows, page.columns), 5);

        let mut fmt = VideoFormat::init(VLC_CODEC_RGBA);
        fmt.width = 12;
        fmt.height = 10;
        let mut pic = Picture::new(fmt);
        let bg_pixel = (0xFF00_0000u32 | page.color_map[0]).to_ne_bytes();
        for chunk in pic.pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&bg_pixel);
        }
        opaque_page(&mut pic, &page, false, idx).unwrap();
        assert_eq!(&pic.pixels[0..4], &0u32.to_ne_bytes());
    }
}
