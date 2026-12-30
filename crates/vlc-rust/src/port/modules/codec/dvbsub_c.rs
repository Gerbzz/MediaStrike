//! Pure-Rust port of `videolan/vlc` `modules/codec/dvbsub.c`.
//!
//! DVB subtitles decoder and encoder (ETSI EN 300 743).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/dvbsub.c` from `videolan/vlc`
//! - Copyright (C) 2003 ANEVIA
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// FourCC for DVB subtitles (`'d','v','b','s'`).
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
/// FourCC for palettized YUV (`'Y','U','V','P'`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
/// FourCC for planar YUVA (`'Y','U','V','A'`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Subpicture alignment flags.
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Block discontinuity flag (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
/// Block corrupted flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

/// Supported subpicture position enum values.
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

/// Descriptions matching `PI_POS_VALUES`.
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

// Segment types according to ETSI EN 300 743, table 2.
pub const DVBSUB_ST_PAGE_COMPOSITION: u8 = 0x10;
pub const DVBSUB_ST_REGION_COMPOSITION: u8 = 0x11;
pub const DVBSUB_ST_CLUT_DEFINITION: u8 = 0x12;
pub const DVBSUB_ST_OBJECT_DATA: u8 = 0x13;
pub const DVBSUB_ST_DISPLAY_DEFINITION: u8 = 0x14;
pub const DVBSUB_ST_ALTERNATE_CLUT: u8 = 0x16;
pub const DVBSUB_ST_ENDOFDISPLAY: u8 = 0x80;
pub const DVBSUB_ST_STUFFING: u8 = 0xff;

// Object types according to ETSI EN 300 743, table 6.
pub const DVBSUB_OT_BASIC_BITMAP: u8 = 0x00;
pub const DVBSUB_OT_BASIC_CHAR: u8 = 0x01;
pub const DVBSUB_OT_COMPOSITE_STRING: u8 = 0x02;

// Pixel data types according to ETSI EN 300 743, table 9.
pub const DVBSUB_DT_2BP_CODE_STRING: u8 = 0x10;
pub const DVBSUB_DT_4BP_CODE_STRING: u8 = 0x11;
pub const DVBSUB_DT_8BP_CODE_STRING: u8 = 0x12;
pub const DVBSUB_DT_24_TABLE_DATA: u8 = 0x20;
pub const DVBSUB_DT_28_TABLE_DATA: u8 = 0x21;
pub const DVBSUB_DT_48_TABLE_DATA: u8 = 0x22;
pub const DVBSUB_DT_END_LINE: u8 = 0xf0;

// Page Composition Segment states according to ETSI EN 300 743, 7.2.1 table 3.
pub const DVBSUB_PCS_STATE_NORMAL: u8 = 0x00;
pub const DVBSUB_PCS_STATE_ACQUISITION: u8 = 0x01;
pub const DVBSUB_PCS_STATE_CHANGE: u8 = 0x02;

// Alternative CLUT output bit depths according to ETSI EN 300 743, 7.2.8 table 33.
pub const DVBSUB_ST_BITDEPTH_8BIT: u8 = 0x00;
pub const DVBSUB_ST_BITDEPTH_10BIT: u8 = 0x01;

// Alternative CLUT colorimetry according to ETSI EN 300 743, 7.2.8 table 34.
pub const DVBSUB_ST_COLORIMETRY_CDS: i32 = -1;
pub const DVBSUB_ST_COLORIMETRY_SDR_709: i32 = 0x00;
pub const DVBSUB_ST_COLORIMETRY_SDR_2020: i32 = 0x01;
pub const DVBSUB_ST_COLORIMETRY_HDR_PQ: i32 = 0x02;
pub const DVBSUB_ST_COLORIMETRY_HDR_HLG: i32 = 0x03;

/// PES subtitle data identifier (`0x20`).
pub const DVBSUB_DATA_IDENTIFIER: u8 = 0x20;
/// Subtitle stream id (`0x00`).
pub const DVBSUB_SUBTITLE_STREAM_ID: u8 = 0x00;
/// Segment sync byte (`0x0f`).
pub const DVBSUB_SYNC_BYTE: u8 = 0x0f;
/// End-of-PES-data marker low 6 bits (`0x3f`).
pub const DVBSUB_END_MARKER_MASK: u8 = 0x3f;

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt709,
    Bt2020,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Bt709,
    SmpteSt2084,
    Hlg,
}

/// 256-entry YUVA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: usize,
    /// Each entry is `[Y, U(Cb), V(Cr), Alpha]`.
    pub palette: [[u8; 4]; 256],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0u8; 4]; 256],
        }
    }
}

/// Video / picture format (`video_format_t`).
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
    pub palette: Option<VideoPalette>,
    pub space: VideoColorSpace,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color_range: VideoColorRange,
}

impl VideoFormat {
    /// Initializes a format with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            sar_den: 1,
            ..Self::default()
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
}

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Allocates a palettized `YUVP` picture of `width x height`.
    pub fn new_yuvp(fmt: VideoFormat) -> Self {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        Self {
            format: fmt,
            planes: vec![PicturePlane {
                pixels: vec![0u8; w.saturating_mul(h)],
                pitch: w,
                visible_lines: h,
            }],
        }
    }

    /// Allocates a 4-plane `YUVA` picture of `width x height`.
    pub fn new_yuva(width: u32, height: u32) -> Self {
        let mut fmt = VideoFormat::init(VLC_CODEC_YUVA);
        fmt.width = width;
        fmt.visible_width = width;
        fmt.height = height;
        fmt.visible_height = height;
        let w = width as usize;
        let h = height as usize;
        let plane = PicturePlane {
            pixels: vec![0u8; w.saturating_mul(h)],
            pitch: w,
            visible_lines: h,
        };
        Self {
            format: fmt,
            planes: vec![plane.clone(), plane.clone(), plane.clone(), plane],
        }
    }
}

/// Text segment (`text_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub picture: Option<Picture>,
    pub text: Option<TextSegment>,
    pub is_text: bool,
    pub absolute: bool,
    pub in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
}

impl SubpictureRegion {
    /// Creates a new bitmap SPU region (`subpicture_region_New`).
    pub fn new_bitmap(fmt: VideoFormat) -> Self {
        let picture = Picture::new_yuvp(fmt.clone());
        Self {
            fmt,
            picture: Some(picture),
            text: None,
            is_text: false,
            absolute: false,
            in_window: false,
            x: 0,
            y: 0,
            align: 0,
        }
    }

    /// Creates a new text SPU region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        Self {
            fmt: VideoFormat::default(),
            picture: None,
            text: None,
            is_text: true,
            absolute: false,
            in_window: false,
            x: 0,
            y: 0,
            align: 0,
        }
    }
}

/// Decoded or source subpicture (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub subtitle: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
}

/// Object definition inside a region (ETSI EN 300 743, [7.2.5]).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvbSubObjectDef {
    pub id: u16,
    pub obj_type: u8,
    pub x: i32,
    pub y: i32,
    pub fg_pc: u8,
    pub bg_pc: u8,
    pub text: Option<String>,
}

/// Entry in the palette CLUT (`dvbsub_color_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbSubColor {
    pub y: u8,
    pub cr: u8,
    pub cb: u8,
    pub t: u8,
}

/// Display dimensions from Display Definition Segment (ETSI EN 300 743, [7.2.1]).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbSubDisplay {
    pub id: u8,
    pub version: u8,
    pub width_minus1: u16,
    pub height_minus1: u16,
    pub windowed: bool,
    pub x: i32,
    pub y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl Default for DvbSubDisplay {
    fn default() -> Self {
        Self {
            id: 0,
            version: 0xff,
            width_minus1: 720 - 1,
            height_minus1: 576 - 1,
            windowed: false,
            x: 0,
            y: 0,
            max_x: 720 - 1,
            max_y: 576 - 1,
        }
    }
}

/// Color Look-Up Table (ETSI EN 300 743, [7.2.4] and [7.2.8]).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbSubClut {
    pub id: u8,
    pub version: u8,
    pub c_2b: [DvbSubColor; 4],
    pub c_4b: [DvbSubColor; 16],
    pub c_8b: [DvbSubColor; 256],
    pub c_8b_entries: usize,
    pub color_range: VideoColorRange,
    pub dynamic_range_and_colour_gamut: i32,
}

impl Default for DvbSubClut {
    fn default() -> Self {
        Self {
            id: 0,
            version: 0,
            c_2b: [DvbSubColor::default(); 4],
            c_4b: [DvbSubColor::default(); 16],
            c_8b: [DvbSubColor::default(); 256],
            c_8b_entries: 256,
            color_range: VideoColorRange::Limited,
            dynamic_range_and_colour_gamut: DVBSUB_ST_COLORIMETRY_CDS,
        }
    }
}

/// Region area on the subtitle image (ETSI EN 300 743, [7.2.3]).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvbSubRegion {
    pub id: u8,
    pub version: u8,
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub level_comp: u8,
    pub depth: u8,
    pub clut: u8,
    pub pixbuf: Vec<u8>,
    pub object_defs: Vec<DvbSubObjectDef>,
}

/// Region reference in a page composition segment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbSubRegionDef {
    pub id: u8,
    pub x: i32,
    pub y: i32,
}

/// Page composition segment (ETSI EN 300 743, [7.2.2]).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvbSubPage {
    pub id: u16,
    pub timeout: u8,
    pub state: u8,
    pub version: u8,
    pub region_defs: Vec<DvbSubRegionDef>,
}

/// MSB-first bitstream reader mirroring `vlc_bits.h` (`bs_t`).
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos_bits: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos_bits: 0 }
    }

    pub fn total_bits(&self) -> usize {
        self.data.len().saturating_mul(8)
    }

    pub fn pos(&self) -> usize {
        self.pos_bits
    }

    pub fn eof(&self) -> bool {
        self.pos_bits >= self.total_bits()
    }

    /// Reads up to 32 bits in big-endian bit order. Zero-pads on EOF.
    pub fn read(&mut self, bits: usize) -> u32 {
        if bits == 0 {
            return 0;
        }
        let mut val: u32 = 0;
        let count = bits.min(32);
        for _ in 0..count {
            val <<= 1;
            if self.pos_bits < self.total_bits() {
                let byte_idx = self.pos_bits >> 3;
                let bit_in_byte = 7 - (self.pos_bits & 7);
                let bit = (self.data[byte_idx] >> bit_in_byte) & 1;
                val |= bit as u32;
                self.pos_bits += 1;
            }
        }
        val
    }

    /// Skips `bits` bits (clamped at end of buffer).
    pub fn skip(&mut self, bits: usize) {
        self.pos_bits = self.pos_bits.saturating_add(bits).min(self.total_bits());
    }

    /// Aligns the read position up to the next byte boundary.
    pub fn align(&mut self) {
        let rem = self.pos_bits & 7;
        if rem != 0 {
            self.skip(8 - rem);
        }
    }

    /// Returns a slice starting at the current byte position (assuming byte alignment).
    pub fn slice_from_pos(&self, len: usize) -> Option<&'a [u8]> {
        let start = self.pos_bits / 8;
        let end = start.checked_add(len)?;
        self.data.get(start..end)
    }
}

/// MSB-first bitstream writer mirroring `vlc_bits.h` (`bs_t`).
#[derive(Debug, Clone, Default)]
pub struct BitWriter {
    data: Vec<u8>,
    pos_bits: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(bytes: usize) -> Self {
        Self {
            data: Vec::with_capacity(bytes),
            pos_bits: 0,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos_bits
    }

    /// Writes `bits` (up to 32) from the LSBs of `value`, MSB-first.
    pub fn write(&mut self, bits: usize, value: u32) {
        let count = bits.min(32);
        for shift in (0..count).rev() {
            let bit = ((value >> shift) & 1) as u8;
            let byte_idx = self.pos_bits >> 3;
            let bit_in_byte = 7 - (self.pos_bits & 7);
            if byte_idx >= self.data.len() {
                self.data.resize(byte_idx + 1, 0);
            }
            if bit != 0 {
                self.data[byte_idx] |= 1 << bit_in_byte;
            } else {
                self.data[byte_idx] &= !(1 << bit_in_byte);
            }
            self.pos_bits += 1;
        }
    }

    /// Pads with zero bits to the next byte boundary (`bs_align_0`).
    pub fn align_0(&mut self) {
        let rem = self.pos_bits & 7;
        if rem != 0 {
            self.write(8 - rem, 0);
        }
    }

    /// Overwrites a big-endian 16-bit word at `byte_offset` (`SetWBE`).
    pub fn set_u16_be(&mut self, byte_offset: usize, val: u16) {
        let bytes = val.to_be_bytes();
        if byte_offset + 1 < self.data.len() {
            self.data[byte_offset] = bytes[0];
            self.data[byte_offset + 1] = bytes[1];
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}

#[inline]
fn rgb_to_y(r: u8, g: u8, b: u8) -> u8 {
    ((77i32 * r as i32 + 150 * g as i32 + 29 * b as i32) / 256) as u8
}

#[inline]
fn rgb_to_u(r: u8, g: u8, b: u8) -> u8 {
    ((-44i32 * r as i32 - 87 * g as i32 + 131 * b as i32) / 256) as u8
}

#[inline]
fn rgb_to_v(r: u8, g: u8, b: u8) -> u8 {
    ((131i32 * r as i32 - 110 * g as i32 - 21 * b as i32) / 256) as u8
}

/// Builds the default CLUT defined in ETSI EN 300 743 section 10.
pub fn build_default_clut() -> DvbSubClut {
    let mut clut = DvbSubClut::default();

    // 4 entries CLUT
    for i in 0..4u8 {
        let (mut r, mut g, mut b, mut t) = (0u8, 0u8, 0u8, 0u8);
        if (i & 0x2) == 0 && (i & 0x1) == 0 {
            t = 0xff;
        } else if (i & 0x2) == 0 && (i & 0x1) != 0 {
            r = 0xff;
            g = 0xff;
            b = 0xff;
        } else if (i & 0x2) != 0 && (i & 0x1) == 0 {
            r = 0;
            g = 0;
            b = 0;
        } else {
            r = 0x7f;
            g = 0x7f;
            b = 0x7f;
        }
        clut.c_2b[i as usize] = DvbSubColor {
            y: rgb_to_y(r, g, b),
            cb: rgb_to_v(r, g, b),
            cr: rgb_to_u(r, g, b),
            t,
        };
    }

    // 16 entries CLUT
    for i in 0..16u8 {
        let (mut r, mut g, mut b, mut t) = (0u8, 0u8, 0u8, 0u8);
        if (i & 0x8) == 0 {
            if (i & 0x4) == 0 && (i & 0x2) == 0 && (i & 0x1) == 0 {
                t = 0xff;
            } else {
                r = if (i & 0x1) != 0 { 0xff } else { 0 };
                g = if (i & 0x2) != 0 { 0xff } else { 0 };
                b = if (i & 0x4) != 0 { 0xff } else { 0 };
            }
        } else {
            r = if (i & 0x1) != 0 { 0x7f } else { 0 };
            g = if (i & 0x2) != 0 { 0x7f } else { 0 };
            b = if (i & 0x4) != 0 { 0x7f } else { 0 };
        }
        clut.c_4b[i as usize] = DvbSubColor {
            y: rgb_to_y(r, g, b),
            cr: rgb_to_v(r, g, b),
            cb: rgb_to_u(r, g, b),
            t,
        };
    }

    // 256 entries CLUT (all 0xff matching C memset(0xff))
    clut.c_8b = [DvbSubColor {
        y: 0xff,
        cr: 0xff,
        cb: 0xff,
        t: 0xff,
    }; 256];
    clut.c_8b_entries = 256;
    clut.color_range = VideoColorRange::Limited;
    clut.dynamic_range_and_colour_gamut = DVBSUB_ST_COLORIMETRY_CDS;
    clut
}

/// DVB subtitle decoder state (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct DvbSubDecoder {
    pub id: u16,
    pub ancillary_id: u16,
    pub pts: VlcTick,
    pub spu_position: i32,
    pub spu_x: i32,
    pub spu_y: i32,
    pub has_page: bool,
    pub page: Option<DvbSubPage>,
    pub regions: Vec<DvbSubRegion>,
    pub cluts: Vec<DvbSubClut>,
    pub display: DvbSubDisplay,
    pub default_clut: DvbSubClut,
}

impl DvbSubDecoder {
    /// Opens a DVB subtitle decoder (`Open`).
    pub fn open(
        codec: VlcFourcc,
        dvb_id: u32,
        spu_position: i32,
        spu_x: i32,
        spu_y: i32,
    ) -> VlcResult<Self> {
        if codec != VLC_CODEC_DVBS {
            return Err(VlcError::Unsupported(format!("codec {codec} is not dvbs")));
        }

        let (eff_x, eff_y) = if spu_x >= 0 && spu_y >= 0 {
            (spu_x, spu_y)
        } else {
            (0, 0)
        };

        let mut dec = Self {
            id: (dvb_id & 0xffff) as u16,
            ancillary_id: ((dvb_id >> 16) & 0xffff) as u16,
            pts: VLC_TICK_INVALID,
            spu_position,
            spu_x: eff_x,
            spu_y: eff_y,
            has_page: false,
            page: None,
            regions: Vec::new(),
            cluts: Vec::new(),
            display: DvbSubDisplay::default(),
            default_clut: build_default_clut(),
        };
        dec.default_dds_init();
        Ok(dec)
    }

    /// Resets display definition to SD 720x576 defaults (`default_dds_init`).
    pub fn default_dds_init(&mut self) {
        self.display.version = 0xff;
        self.display.width_minus1 = 720 - 1;
        self.display.height_minus1 = 576 - 1;
        self.display.windowed = false;
        self.display.x = 0;
        self.display.y = 0;
        self.display.max_x = self.display.width_minus1 as i32;
        self.display.max_y = self.display.height_minus1 as i32;
    }

    /// Flushes decoder PTS state (`Flush`).
    pub fn flush(&mut self) {
        self.pts = VLC_TICK_INVALID;
    }

    /// Frees epoch page, regions, and CLUTs (`free_all`).
    pub fn free_all(&mut self) {
        self.cluts.clear();
        self.regions.clear();
        self.page = None;
    }

    /// Decodes a single DVB subtitle packet (`Decode`).
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(block) = block else {
            return Ok(None);
        };

        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if self.pts != block.pts {
            self.default_dds_init();
        }

        self.pts = block.pts;
        if self.pts == VLC_TICK_INVALID {
            return Ok(None);
        }

        let mut s = BitReader::new(&block.data);

        if s.read(8) as u8 != DVBSUB_DATA_IDENTIFIER {
            return Ok(None);
        }
        if s.read(8) as u8 != DVBSUB_SUBTITLE_STREAM_ID {
            return Ok(None);
        }

        self.has_page = false;

        let mut sync_byte = s.read(8) as u8;
        while sync_byte == DVBSUB_SYNC_BYTE && !s.eof() {
            self.decode_segment(&mut s);
            sync_byte = s.read(8) as u8;
        }

        if (sync_byte & DVBSUB_END_MARKER_MASK) != DVBSUB_END_MARKER_MASK {
            return Ok(None);
        }

        if self.page.is_some() && self.has_page {
            return Ok(self.render());
        }

        Ok(None)
    }

    fn decode_segment(&mut self, s: &mut BitReader<'_>) {
        let seg_type = s.read(8) as u8;
        let page_id = s.read(16) as u16;
        let size = s.read(16) as u16;

        if page_id != self.id && page_id != self.ancillary_id {
            s.skip((size as usize) * 8);
            return;
        }

        if self.ancillary_id != self.id
            && seg_type == DVBSUB_ST_PAGE_COMPOSITION
            && page_id == self.ancillary_id
        {
            s.skip((size as usize) * 8);
            return;
        }

        match seg_type {
            DVBSUB_ST_PAGE_COMPOSITION => self.decode_page_composition(s, size),
            DVBSUB_ST_REGION_COMPOSITION => self.decode_region_composition(s, size),
            DVBSUB_ST_CLUT_DEFINITION => self.decode_clut(s, size),
            DVBSUB_ST_OBJECT_DATA => self.decode_object(s, size),
            DVBSUB_ST_DISPLAY_DEFINITION => self.decode_display_definition(s, size),
            DVBSUB_ST_ALTERNATE_CLUT => self.alternative_clut(s, size),
            DVBSUB_ST_ENDOFDISPLAY | DVBSUB_ST_STUFFING => s.skip((size as usize) * 8),
            _ => s.skip((size as usize) * 8),
        }
    }

    fn decode_clut(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 2 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let id = s.read(8) as u8;
        let version = s.read(4) as u8;

        if self.cluts.iter().any(|c| c.id == id && c.version == version) {
            s.skip((segment_length as usize) * 8 - 12);
            return;
        }

        let idx = if let Some(pos) = self.cluts.iter().position(|c| c.id == id) {
            self.cluts[pos] = self.default_clut.clone();
            pos
        } else {
            self.cluts.push(self.default_clut.clone());
            self.cluts.len() - 1
        };

        s.skip(4); // Reserved bits

        let clut = &mut self.cluts[idx];
        clut.version = version;
        clut.id = id;

        let mut processed_length: u16 = 2;
        while processed_length < segment_length && !s.eof() {
            let cid = s.read(8) as u8;
            let entry_type = s.read(3) as u8;
            s.skip(4);

            let full_range = s.read(1) != 0;
            clut.color_range = if full_range {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            };

            let (y, mut cr, mut cb, mut t);
            if full_range {
                y = s.read(8) as u8;
                cr = s.read(8) as u8;
                cb = s.read(8) as u8;
                t = s.read(8) as u8;
                processed_length = processed_length.saturating_add(6);
            } else {
                y = (s.read(6) as u8) << 2;
                cr = (s.read(4) as u8) << 4;
                cb = (s.read(4) as u8) << 4;
                t = (s.read(2) as u8) << 6;
                processed_length = processed_length.saturating_add(4);
            }

            if y == 0 {
                cr = 0;
                cb = 0;
                t = 0xff;
            }

            let color = DvbSubColor { y, cr, cb, t };
            if (entry_type & 0x04) != 0 && (cid as usize) < 4 {
                clut.c_2b[cid as usize] = color;
            }
            if (entry_type & 0x02) != 0 && (cid as usize) < 16 {
                clut.c_4b[cid as usize] = color;
            }
            if (entry_type & 0x01) != 0 {
                clut.c_8b[cid as usize] = color;
            }
        }
    }

    fn decode_page_composition(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 2 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let timeout = s.read(8) as u8;
        let version = s.read(4) as u8;
        let state = s.read(2) as u8;
        s.skip(2); // Reserved

        if state == DVBSUB_PCS_STATE_CHANGE {
            self.free_all();
        }

        if self.page.as_ref().is_some_and(|p| p.version == version) {
            s.skip((segment_length as usize - 2) * 8);
            return;
        }

        let page = self.page.get_or_insert_with(DvbSubPage::default);
        page.region_defs.clear();
        page.version = version;
        page.timeout = timeout;
        page.state = state;
        self.has_page = true;

        let region_defs = (segment_length - 2) / 6;
        if region_defs == 0 {
            s.skip(((segment_length - 2) % 6) as usize * 8);
            return;
        }

        page.region_defs.reserve(region_defs as usize);
        for _ in 0..region_defs {
            let id = s.read(8) as u8;
            s.skip(8); // Reserved
            let x = s.read(16) as i32;
            let y = s.read(16) as i32;
            page.region_defs.push(DvbSubRegionDef { id, x, y });
        }
    }

    fn decode_region_composition(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 10 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let id = s.read(8) as u8;
        let version = s.read(4) as u8;

        if self.regions.iter().any(|r| r.id == id && r.version == version) {
            s.skip((segment_length as usize - 1) * 8 - 4);
            return;
        }

        let idx = if let Some(pos) = self.regions.iter().position(|r| r.id == id) {
            pos
        } else {
            self.regions.push(DvbSubRegion::default());
            self.regions.len() - 1
        };

        let mut b_fill = s.read(1) != 0;
        s.skip(3); // Reserved

        let width = s.read(16) as usize;
        let height = s.read(16) as usize;
        let level_comp = s.read(3) as u8;
        let depth = s.read(3) as u8;
        s.skip(2); // Reserved
        let clut = s.read(8) as u8;

        let i_8_bg = s.read(8) as u8;
        let i_4_bg = s.read(4) as u8;
        let i_2_bg = s.read(2) as u8;
        s.skip(2); // Reserved

        let region = &mut self.regions[idx];
        region.id = id;
        region.version = version;
        region.object_defs.clear();

        if region.width != width || region.height != height {
            match width.checked_mul(height) {
                Some(alloc_len) if alloc_len > 0 => {
                    region.pixbuf.resize(alloc_len, 0);
                    region.depth = 0;
                    b_fill = true;
                }
                _ => {
                    region.pixbuf.clear();
                    b_fill = false;
                }
            }
        }

        if b_fill && !region.pixbuf.is_empty() {
            let background = if depth == 1 {
                i_2_bg
            } else if depth == 2 {
                i_4_bg
            } else {
                i_8_bg
            };
            region.pixbuf.fill(background);
        }

        region.width = width;
        region.height = height;
        region.level_comp = level_comp;
        region.depth = depth;
        region.clut = clut;

        let mut processed_length: u16 = 10;
        while processed_length + 6 <= segment_length && !s.eof() {
            let obj_id = s.read(16) as u16;
            let obj_type = s.read(2) as u8;
            s.skip(2); // Provider
            let obj_x = s.read(12) as i32;
            s.skip(4); // Reserved
            let obj_y = s.read(12) as i32;
            processed_length += 6;

            let mut fg_pc = 0u8;
            let mut bg_pc = 0u8;
            if obj_type == DVBSUB_OT_BASIC_CHAR || obj_type == DVBSUB_OT_COMPOSITE_STRING {
                if processed_length + 2 > segment_length {
                    break;
                }
                fg_pc = s.read(8) as u8;
                bg_pc = s.read(8) as u8;
                processed_length += 2;
            }

            region.object_defs.push(DvbSubObjectDef {
                id: obj_id,
                obj_type,
                x: obj_x,
                y: obj_y,
                fg_pc,
                bg_pc,
                text: None,
            });
        }
    }

    fn alternative_clut(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 4 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let id = s.read(8) as u8;
        let version = s.read(4) as u8;

        if self.cluts.iter().any(|c| c.id == id && c.version == version) {
            s.skip((segment_length as usize) * 8 - 12);
            return;
        }

        let idx = if let Some(pos) = self.cluts.iter().position(|c| c.id == id) {
            pos
        } else {
            self.cluts.push(self.default_clut.clone());
            self.cluts.len() - 1
        };

        s.skip(4); // reserved_zero_future_use

        let clut_entry_max_number = s.read(2) as u8;
        let colour_component_type = s.read(2) as u8;
        let output_bit_depth = s.read(3) as u8;
        s.skip(1); // reserved_zero_future_use
        let dynamic_range_and_colour_gamut = s.read(8) as i32;

        let mut processed_length: u16 = 4;
        let invalid = (output_bit_depth != DVBSUB_ST_BITDEPTH_8BIT
            && output_bit_depth != DVBSUB_ST_BITDEPTH_10BIT)
            || clut_entry_max_number != 0
            || colour_component_type != 0
            || dynamic_range_and_colour_gamut > DVBSUB_ST_COLORIMETRY_HDR_HLG;

        if invalid {
            s.skip((segment_length.saturating_sub(processed_length)) as usize * 8);
            return;
        }

        let clut = &mut self.cluts[idx];
        clut.id = id;
        clut.version = version;
        clut.c_8b_entries = 0;

        while processed_length < segment_length && !s.eof() {
            let (y, mut cr, mut cb, mut t);
            if output_bit_depth == DVBSUB_ST_BITDEPTH_10BIT {
                if processed_length + 5 > segment_length {
                    break;
                }
                y = (s.read(10) >> 2) as u8;
                cr = (s.read(10) >> 2) as u8;
                cb = (s.read(10) >> 2) as u8;
                t = (s.read(10) >> 2) as u8;
                processed_length += 5;
            } else {
                if processed_length + 4 > segment_length {
                    break;
                }
                y = s.read(8) as u8;
                cr = s.read(8) as u8;
                cb = s.read(8) as u8;
                t = s.read(8) as u8;
                processed_length += 4;
            }

            if y == 0 {
                cr = 0;
                cb = 0;
                t = 0xff;
            }

            if clut.c_8b_entries < clut.c_8b.len() {
                clut.c_8b[clut.c_8b_entries] = DvbSubColor { y, cr, cb, t };
                clut.c_8b_entries += 1;
            }
            if clut.c_8b_entries >= clut.c_8b.len() {
                break;
            }
        }

        clut.dynamic_range_and_colour_gamut = dynamic_range_and_colour_gamut;
        clut.color_range = VideoColorRange::Full;

        if segment_length > processed_length {
            s.skip((segment_length - processed_length) as usize * 8);
        }
    }

    fn decode_display_definition(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 5 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let version = s.read(4) as u8;
        if self.display.version == version {
            s.skip((segment_length as usize) * 8 - 4);
            return;
        }

        self.display.version = version;
        self.display.windowed = s.read(1) != 0;
        s.skip(3); // Reserved bits
        self.display.width_minus1 = s.read(16) as u16;
        self.display.height_minus1 = s.read(16) as u16;

        let mut processed_bits = 40usize;
        if self.display.windowed {
            self.display.x = s.read(16) as i32;
            self.display.max_x = s.read(16) as i32;
            self.display.y = s.read(16) as i32;
            self.display.max_y = s.read(16) as i32;
            processed_bits += 64;
        } else {
            self.display.x = 0;
            self.display.max_x = self.display.width_minus1 as i32;
            self.display.y = 0;
            self.display.max_y = self.display.height_minus1 as i32;
        }

        let total_bits = (segment_length as usize) * 8;
        if total_bits > processed_bits {
            s.skip(total_bits - processed_bits);
        }
    }

    fn decode_object(&mut self, s: &mut BitReader<'_>, segment_length: u16) {
        if segment_length < 3 {
            s.skip((segment_length as usize) * 8);
            return;
        }

        let id = s.read(16) as u16;
        s.skip(4); // version
        let coding_method = s.read(2) as u8;

        if coding_method > 1 {
            s.skip((segment_length as usize - 2) * 8 - 6);
            return;
        }

        let referenced = self
            .regions
            .iter()
            .any(|r| r.object_defs.iter().any(|o| o.id == id));
        if !referenced {
            s.skip((segment_length as usize - 2) * 8 - 6);
            return;
        }

        s.skip(1); // non_modify_color
        s.skip(1); // Reserved

        if coding_method == 0x00 {
            if segment_length < 7 {
                s.skip((segment_length as usize - 3) * 8);
                return;
            }
            let topfield_len = s.read(16) as usize;
            let bottomfield_len = s.read(16) as usize;
            let fields_len = topfield_len.saturating_add(bottomfield_len);

            let topfield = s.slice_from_pos(topfield_len).map(|b| b.to_vec());
            let bottomfield = if bottomfield_len > 0 {
                s.slice_from_pos(fields_len)
                    .map(|b| b[topfield_len..fields_len].to_vec())
            } else {
                None
            };

            s.skip((segment_length as usize - 7) * 8);

            if (segment_length as usize) < fields_len + 7 {
                return;
            }
            let Some(top_bytes) = topfield else {
                return;
            };
            if bottomfield_len > 0 && bottomfield.is_none() {
                return;
            }

            for region in &mut self.regions {
                let matching: Vec<(i32, i32)> = region
                    .object_defs
                    .iter()
                    .filter(|o| o.id == id)
                    .map(|o| (o.x, o.y))
                    .collect();
                for (ox, oy) in matching {
                    render_pdata(region, ox, oy, &top_bytes);
                    if let Some(ref bot_bytes) = bottomfield {
                        render_pdata(region, ox, oy + 1, bot_bytes);
                    } else {
                        render_pdata(region, ox, oy + 1, &top_bytes);
                    }
                }
            }
        } else {
            if segment_length < 4 {
                s.skip((segment_length as usize - 3) * 8);
                return;
            }
            let number_of_codes = s.read(8) as usize;
            if (segment_length as usize) < number_of_codes * 2 + 4 {
                s.skip((segment_length as usize - 4) * 8);
                return;
            }
            let mut chars = String::with_capacity(number_of_codes);
            for _ in 0..number_of_codes {
                let code = (s.read(16) & 0xff) as u8;
                if code != 0 {
                    chars.push(code as char);
                }
            }
            let consumed = 4 + number_of_codes * 2;
            if (segment_length as usize) > consumed {
                s.skip((segment_length as usize - consumed) * 8);
            }

            for region in &mut self.regions {
                for obj in &mut region.object_defs {
                    if obj.id == id {
                        obj.text = Some(chars.clone());
                    }
                }
            }
        }
    }

    /// Renders active page regions into a `Subpicture` (`render`).
    pub fn render(&self) -> Option<Subpicture> {
        let page = self.page.as_ref()?;

        let mut spu = Subpicture {
            start: self.pts,
            stop: VLC_TICK_INVALID,
            ephemer: true,
            subtitle: true,
            original_picture_width: (self.display.width_minus1 as u32) + 1,
            original_picture_height: (self.display.height_minus1 as u32) + 1,
            regions: Vec::new(),
        };

        let mut base_x = self.spu_x;
        let mut base_y = self.spu_y;
        if self.display.windowed {
            base_x += self.display.x;
            base_y += self.display.y;
        }

        for regiondef in &page.region_defs {
            let Some(region) = self.regions.iter().find(|r| r.id == regiondef.id) else {
                continue;
            };
            if region.pixbuf.is_empty() {
                continue;
            }
            let Some(clut) = self.cluts.iter().find(|c| c.id == region.clut) else {
                continue;
            };

            let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
            fmt.sar_num = 0;
            fmt.sar_den = 1;
            fmt.width = region.width as u32;
            fmt.visible_width = region.width as u32;
            fmt.height = region.height as u32;
            fmt.visible_height = region.height as u32;

            let entries = if region.depth == 1 {
                4
            } else if region.depth == 2 {
                16
            } else {
                clut.c_8b_entries
            };
            let colors: &[DvbSubColor] = if region.depth == 1 {
                &clut.c_2b
            } else if region.depth == 2 {
                &clut.c_4b
            } else {
                &clut.c_8b
            };

            let mut palette = VideoPalette {
                entries: entries.min(256),
                palette: [[0u8; 4]; 256],
            };
            for j in 0..palette.entries {
                palette.palette[j][0] = colors[j].y;
                palette.palette[j][1] = colors[j].cb;
                palette.palette[j][2] = colors[j].cr;
                palette.palette[j][3] = 0xff - colors[j].t;
            }
            fmt.palette = Some(palette);

            match clut.dynamic_range_and_colour_gamut {
                DVBSUB_ST_COLORIMETRY_CDS => {
                    fmt.space = VideoColorSpace::Bt601;
                    fmt.primaries = VideoColorPrimaries::Bt601_525;
                    fmt.transfer = VideoTransferFunc::Bt709;
                }
                DVBSUB_ST_COLORIMETRY_SDR_709 => {
                    fmt.space = VideoColorSpace::Bt709;
                    fmt.primaries = VideoColorPrimaries::Bt709;
                    fmt.transfer = VideoTransferFunc::Bt709;
                }
                DVBSUB_ST_COLORIMETRY_SDR_2020 => {
                    fmt.space = VideoColorSpace::Bt2020;
                    fmt.primaries = VideoColorPrimaries::Bt2020;
                    fmt.transfer = VideoTransferFunc::Bt709;
                }
                DVBSUB_ST_COLORIMETRY_HDR_PQ => {
                    fmt.space = VideoColorSpace::Bt2020;
                    fmt.primaries = VideoColorPrimaries::Bt2020;
                    fmt.transfer = VideoTransferFunc::SmpteSt2084;
                }
                DVBSUB_ST_COLORIMETRY_HDR_HLG => {
                    fmt.space = VideoColorSpace::Bt2020;
                    fmt.primaries = VideoColorPrimaries::Bt2020;
                    fmt.transfer = VideoTransferFunc::Hlg;
                }
                _ => {}
            }
            fmt.color_range = clut.color_range;

            let mut spu_region = SubpictureRegion::new_bitmap(fmt);
            spu_region.absolute = true;
            spu_region.in_window = false;
            spu_region.x = base_x + regiondef.x;
            spu_region.y = base_y + regiondef.y;
            spu_region.align = self.spu_position;

            if let Some(ref mut pic) = spu_region.picture {
                if let Some(plane) = pic.planes.first_mut() {
                    let pitch = plane.pitch;
                    for row in 0..region.height {
                        let src_start = row * region.width;
                        let dst_start = row * pitch;
                        if src_start + region.width <= region.pixbuf.len()
                            && dst_start + region.width <= plane.pixels.len()
                        {
                            plane.pixels[dst_start..dst_start + region.width]
                                .copy_from_slice(&region.pixbuf[src_start..src_start + region.width]);
                        }
                    }
                }
            }
            spu.regions.push(spu_region);

            for obj_def in &region.object_defs {
                if obj_def.obj_type != DVBSUB_OT_BASIC_CHAR {
                    continue;
                }
                let Some(ref text) = obj_def.text else {
                    continue;
                };
                let mut text_region = SubpictureRegion::new_text();
                text_region.fmt.sar_num = 1;
                text_region.fmt.sar_den = 1;
                text_region.fmt.width = region.width as u32;
                text_region.fmt.visible_width = region.width as u32;
                text_region.fmt.height = region.height as u32;
                text_region.fmt.visible_height = region.height as u32;
                text_region.text = Some(TextSegment { text: text.clone() });
                text_region.absolute = true;
                text_region.in_window = false;
                text_region.x = base_x + regiondef.x + obj_def.x;
                text_region.y = base_y + regiondef.y + obj_def.y;
                text_region.align = self.spu_position;
                spu.regions.push(text_region);
            }
        }

        Some(spu)
    }
}

/// Renders one interlaced field of pixel-data sub-blocks into a region's pixel buffer (`dvbsub_render_pdata`).
pub fn render_pdata(region: &mut DvbSubRegion, x: i32, mut y: i32, field: &[u8]) {
    if region.pixbuf.is_empty() {
        return;
    }
    if y < 0 || x < 0 || (y as usize) >= region.height || (x as usize) >= region.width {
        return;
    }

    let x_usize = x as usize;
    let mut row_base = (y as usize) * region.width;
    let mut offset: usize = 0;
    let mut bs = BitReader::new(field);

    while !bs.eof() {
        if (y as usize) >= region.height {
            return;
        }
        let data_type = bs.read(8) as u8;
        match data_type {
            DVBSUB_DT_2BP_CODE_STRING => {
                let line_start = row_base + x_usize;
                let max_w = region.width - x_usize;
                if line_start + max_w <= region.pixbuf.len() {
                    pdata_2bpp(&mut bs, &mut region.pixbuf[line_start..line_start + max_w], &mut offset);
                }
            }
            DVBSUB_DT_4BP_CODE_STRING => {
                let line_start = row_base + x_usize;
                let max_w = region.width - x_usize;
                if line_start + max_w <= region.pixbuf.len() {
                    pdata_4bpp(&mut bs, &mut region.pixbuf[line_start..line_start + max_w], &mut offset);
                }
            }
            DVBSUB_DT_8BP_CODE_STRING => {
                let line_start = row_base + x_usize;
                let max_w = region.width - x_usize;
                if line_start + max_w <= region.pixbuf.len() {
                    pdata_8bpp(&mut bs, &mut region.pixbuf[line_start..line_start + max_w], &mut offset);
                }
            }
            DVBSUB_DT_24_TABLE_DATA | DVBSUB_DT_28_TABLE_DATA | DVBSUB_DT_48_TABLE_DATA => {
                // Map tables are not used in upstream dvbsub.c
            }
            DVBSUB_DT_END_LINE => {
                row_base = row_base.saturating_add(2 * region.width);
                offset = 0;
                y += 2;
            }
            _ => {}
        }
    }
}

/// Decodes a 2bpp run-length pixel line (`dvbsub_pdata2bpp`).
pub fn pdata_2bpp(s: &mut BitReader<'_>, line: &mut [u8], off: &mut usize) {
    let width = line.len();
    let mut stop = false;

    while !stop && !s.eof() {
        let mut count: usize = 0;
        let mut color = s.read(2) as u8;

        if color != 0x00 {
            count = 1;
        } else if s.read(1) == 0x01 {
            count = 3 + s.read(3) as usize;
            color = s.read(2) as u8;
        } else if s.read(1) == 0x00 {
            match s.read(2) {
                0x00 => stop = true,
                0x01 => count = 2,
                0x02 => {
                    count = 12 + s.read(4) as usize;
                    color = s.read(2) as u8;
                }
                0x03 => {
                    count = 29 + s.read(8) as usize;
                    color = s.read(2) as u8;
                }
                _ => {}
            }
        } else {
            count = 1;
        }

        if count == 0 {
            continue;
        }
        if count + *off > width {
            break;
        }
        line[*off..*off + count].fill(color);
        *off += count;
    }

    s.align();
}

/// Decodes a 4bpp run-length pixel line (`dvbsub_pdata4bpp`).
pub fn pdata_4bpp(s: &mut BitReader<'_>, line: &mut [u8], off: &mut usize) {
    let width = line.len();
    let mut stop = false;

    while !stop && !s.eof() {
        let mut count: usize = 0;
        let mut color = s.read(4) as u8;

        if color != 0x00 {
            count = 1;
        } else if s.read(1) == 0x00 {
            let run = s.read(3) as usize;
            if run != 0 {
                count = run + 2;
            } else {
                stop = true;
            }
        } else if s.read(1) == 0x00 {
            count = 4 + s.read(2) as usize;
            color = s.read(4) as u8;
        } else {
            match s.read(2) {
                0x0 => count = 1,
                0x1 => count = 2,
                0x2 => {
                    count = 9 + s.read(4) as usize;
                    color = s.read(4) as u8;
                }
                0x3 => {
                    count = 25 + s.read(8) as usize;
                    color = s.read(4) as u8;
                }
                _ => {}
            }
        }

        if count == 0 {
            continue;
        }
        if count + *off > width {
            break;
        }
        line[*off..*off + count].fill(color);
        *off += count;
    }

    s.align();
}

/// Decodes an 8bpp run-length pixel line (`dvbsub_pdata8bpp`).
pub fn pdata_8bpp(s: &mut BitReader<'_>, line: &mut [u8], off: &mut usize) {
    let width = line.len();
    let mut stop = false;

    while !stop && !s.eof() {
        let mut count: usize = 0;
        let mut color = s.read(8) as u8;

        if color != 0x00 {
            count = 1;
        } else if s.read(1) == 0x00 {
            let run = s.read(7) as usize;
            if run == 0 {
                stop = true;
            } else {
                count = run;
            }
        } else {
            count = s.read(7) as usize;
            color = s.read(8) as u8;
        }

        if count == 0 {
            continue;
        }
        if count + *off > width {
            break;
        }
        line[*off..*off + count].fill(color);
        *off += count;
    }

    s.align();
}

/// Tracked encoder region dimensions (`encoder_region_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EncoderRegion {
    pub width: i32,
    pub height: i32,
}

/// DVB subtitle encoder state (`encoder_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct DvbSubEncoder {
    pub page_ver: u32,
    pub region_ver: u32,
    pub clut_ver: u32,
    pub regions: Vec<EncoderRegion>,
    pub pts: VlcTick,
    pub offset_x: i32,
    pub offset_y: i32,
}

impl DvbSubEncoder {
    /// Opens a DVB subtitle encoder (`OpenEncoder`).
    pub fn open(codec: VlcFourcc, force: bool, offset_x: i32, offset_y: i32) -> VlcResult<Self> {
        if codec != VLC_CODEC_DVBS && !force {
            return Err(VlcError::Unsupported(format!("codec {codec} is not dvbs")));
        }

        Ok(Self {
            page_ver: 0,
            region_ver: 0,
            clut_ver: 0,
            regions: Vec::new(),
            pts: VLC_TICK_INVALID,
            offset_x,
            offset_y,
        })
    }

    /// Converts `YUVA` subpicture regions in place into 256-entry `YUVP` regions (`YuvaYuvp`).
    pub fn yuva_to_yuvp(subpic: &mut Subpicture) {
        for region in &mut subpic.regions {
            let Some(ref mut pic) = region.picture else {
                continue;
            };
            if pic.planes.len() < 4 {
                continue;
            }

            let pitch = pic.planes[0].pitch;
            let visible_lines = pic.planes[0].visible_lines;
            let pixels = visible_lines.saturating_mul(pitch);
            if pixels == 0
                || pic.planes[0].pixels.len() < pixels
                || pic.planes[1].pixels.len() < pixels
                || pic.planes[2].pixels.len() < pixels
                || pic.planes[3].pixels.len() < pixels
            {
                continue;
            }

            let max_entries = 256usize;
            let mut iterator = (visible_lines * 3 / 4) * pitch + pitch / 3;
            if iterator >= pixels {
                iterator = pixels.saturating_sub(1);
            }

            // Find coprime step using Euclid's algorithm
            while iterator > 1 {
                let mut a = pixels;
                let mut b = iterator;
                while b != 0 {
                    let c = a % b;
                    a = b;
                    b = c;
                }
                if a == 1 {
                    break;
                }
                iterator -= 1;
            }
            if iterator == 0 {
                iterator = 1;
            }

            let mut palette = VideoPalette::default();
            let mut final_tolerance = 0i32;

            for tolerance in 0..128i32 {
                final_tolerance = tolerance;
                let mut success = true;
                palette.entries = 0;

                let mut i = 0usize;
                for _ in 0..pixels {
                    let y = pic.planes[0].pixels[i];
                    let u = pic.planes[1].pixels[i];
                    let v = pic.planes[2].pixels[i];
                    let a = pic.planes[3].pixels[i];

                    let mut found = false;
                    for j in 0..palette.entries {
                        let e = palette.palette[j];
                        if (e[0] as i32 - y as i32).abs() <= tolerance
                            && (e[1] as i32 - u as i32).abs() <= tolerance
                            && (e[2] as i32 - v as i32).abs() <= tolerance
                            && (e[3] as i32 - a as i32).abs() <= tolerance / 2
                        {
                            found = true;
                            break;
                        }
                    }

                    if !found {
                        if palette.entries >= max_entries {
                            success = false;
                            break;
                        }
                        palette.palette[palette.entries] = [y, u, v, a];
                        palette.entries += 1;
                    }

                    i += iterator;
                    if i >= pixels {
                        i -= pixels;
                    }
                }

                if success {
                    break;
                }
            }

            let _ = final_tolerance;
            let mut delta = vec![0i32; (pitch + 1) * 4];

            for p in 0..visible_lines {
                let mut ydelta = 0i32;
                let mut udelta = 0i32;
                let mut vdelta = 0i32;
                let mut adelta = 0i32;

                for n in 0..pitch {
                    let offset = p * pitch + n;
                    let y = pic.planes[0].pixels[offset] as i32 + ydelta + delta[n * 4];
                    let u = pic.planes[1].pixels[offset] as i32 + udelta + delta[n * 4 + 1];
                    let v = pic.planes[2].pixels[offset] as i32 + vdelta + delta[n * 4 + 2];
                    let a = pic.planes[3].pixels[offset] as i32 + adelta + delta[n * 4 + 3];

                    let mut mindist = i32::MAX;
                    let mut best = 0usize;
                    for j in 0..palette.entries {
                        let e = palette.palette[j];
                        let dist = (e[0] as i32 - y).abs()
                            + (e[1] as i32 - u).abs()
                            + (e[2] as i32 - v).abs()
                            + 2 * (e[3] as i32 - a).abs();
                        if dist < mindist {
                            mindist = dist;
                            best = j;
                        }
                    }

                    pic.planes[0].pixels[offset] = best as u8;

                    let e = palette.palette[best];
                    let ey = y - e[0] as i32;
                    let eu = u - e[1] as i32;
                    let ev = v - e[2] as i32;
                    let ea = a - e[3] as i32;

                    delta[n * 4] = ey * 3 / 8;
                    delta[n * 4 + 1] = eu * 3 / 8;
                    delta[n * 4 + 2] = ev * 3 / 8;
                    delta[n * 4 + 3] = ea * 3 / 8;

                    ydelta = ey * 5 / 8;
                    udelta = eu * 5 / 8;
                    vdelta = ev * 5 / 8;
                    adelta = ea * 5 / 8;
                }
            }

            for entry in &mut palette.palette[palette.entries..max_entries] {
                *entry = [0, 0, 0, 0];
            }
            palette.entries = max_entries;

            pic.format.chroma = VLC_CODEC_YUVP;
            pic.format.palette = Some(palette.clone());
            region.fmt.chroma = VLC_CODEC_YUVP;
            region.fmt.palette = Some(palette);
        }
    }

    /// Encodes a `Subpicture` into one or two DVB subtitle `VlcFrame` packets (`Encode`).
    pub fn encode(&mut self, subpic: &mut Subpicture) -> VlcResult<Vec<VlcFrame>> {
        if subpic.regions.is_empty() {
            return Ok(Vec::new());
        }

        let first_is_text = subpic.regions[0].is_text;
        if !first_is_text {
            let needs_yuva = subpic.regions[0]
                .picture
                .as_ref()
                .is_some_and(|p| p.format.chroma == VLC_CODEC_YUVA);
            if needs_yuva {
                Self::yuva_to_yuvp(subpic);
            }

            let first_pic = subpic.regions[0]
                .picture
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("region has no picture".into()))?;
            if first_pic.format.chroma != VLC_CODEC_YUVP {
                return Err(VlcError::Unsupported(format!(
                    "chroma {} not supported",
                    first_pic.format.chroma
                )));
            }
            if let Some(ref pal) = first_pic.format.palette {
                match pal.entries {
                    0 | 4 | 16 | 256 => {}
                    n => {
                        return Err(VlcError::Unsupported(format!(
                            "subpicture palette ({n}) not handled"
                        )));
                    }
                }
            }
        }

        let mut s = BitWriter::with_capacity(1024);
        s.write(8, DVBSUB_DATA_IDENTIFIER as u32);
        s.write(8, DVBSUB_SUBTITLE_STREAM_ID as u32);

        self.encode_page_composition(&mut s, Some(subpic));
        self.encode_region_composition(&mut s, subpic);
        self.encode_clut(&mut s, &subpic.regions[0]);
        self.encode_object(&mut s, subpic);

        // End of display
        s.write(8, DVBSUB_SYNC_BYTE as u32);
        s.write(8, DVBSUB_ST_ENDOFDISPLAY as u32);
        s.write(16, 1);
        s.write(16, 0);
        s.write(8, 0xff);

        let mut frame = VlcFrame::new(s.into_bytes());
        frame.pts = subpic.start;
        frame.dts = subpic.start;

        let mut frames = Vec::new();
        if !subpic.ephemer && subpic.stop != VLC_TICK_INVALID && subpic.stop > subpic.start {
            frame.length = subpic.stop - subpic.start;
            frames.push(frame);

            let mut s_stop = BitWriter::with_capacity(64);
            s_stop.write(8, DVBSUB_DATA_IDENTIFIER as u32);
            s_stop.write(8, DVBSUB_SUBTITLE_STREAM_ID as u32);
            self.encode_page_composition(&mut s_stop, None);
            s_stop.write(8, DVBSUB_SYNC_BYTE as u32);
            s_stop.write(8, DVBSUB_ST_ENDOFDISPLAY as u32);
            s_stop.write(16, 1);
            s_stop.write(16, 0);
            s_stop.write(8, 0xff);

            let mut stop_frame = VlcFrame::new(s_stop.into_bytes());
            stop_frame.pts = subpic.stop;
            stop_frame.dts = subpic.stop;
            stop_frame.length = vlc_tick_from_ms(100);
            frames.push(stop_frame);
        } else {
            frames.push(frame);
        }

        Ok(frames)
    }

    fn encode_page_composition(&mut self, s: &mut BitWriter, subpic: Option<&Subpicture>) {
        s.write(8, DVBSUB_SYNC_BYTE as u32);
        s.write(8, DVBSUB_ST_PAGE_COMPOSITION as u32);
        s.write(16, 1); // Page id

        let mut mode_change = false;
        let mut region_count = 0usize;

        if let Some(sp) = subpic {
            for (i, region) in sp.regions.iter().enumerate() {
                if i >= self.regions.len() {
                    self.regions.push(EncoderRegion::default());
                }
                let vis_w = region.fmt.visible_width as i32;
                let vis_h = region.fmt.visible_height as i32;
                if self.regions[i].width != vis_w {
                    mode_change = true;
                    self.regions[i].width = vis_w;
                }
                if self.regions[i].height < vis_h {
                    mode_change = true;
                    self.regions[i].height = vis_h;
                }
                region_count += 1;
            }
        }

        s.write(16, (region_count * 6 + 2) as u32);

        let mut timeout = 0u32;
        if let Some(sp) = subpic {
            if !sp.ephemer && sp.stop != VLC_TICK_INVALID && sp.stop > sp.start {
                timeout = sec_from_vlc_tick(sp.stop - sp.start).clamp(0, 255) as u32;
            }
        }

        s.write(8, timeout);
        s.write(4, self.page_ver);
        self.page_ver = self.page_ver.wrapping_add(1);
        s.write(
            2,
            if mode_change {
                DVBSUB_PCS_STATE_CHANGE as u32
            } else {
                DVBSUB_PCS_STATE_ACQUISITION as u32
            },
        );
        s.write(2, 0); // Reserved

        if let Some(sp) = subpic {
            for (i, region) in sp.regions.iter().enumerate() {
                s.write(8, i as u32);
                s.write(8, 0); // Reserved
                if self.offset_x > 0 && self.offset_y > 0 {
                    s.write(16, self.offset_x as u32);
                    s.write(16, self.offset_y as u32);
                } else {
                    s.write(16, region.x.max(0) as u32);
                    s.write(16, region.y.max(0) as u32);
                }
            }
        }
    }

    fn encode_clut(&mut self, s: &mut BitWriter, region: &SubpictureRegion) {
        let mut empty_palette = VideoPalette::default();
        empty_palette.entries = 4;

        let pal: &VideoPalette = if !region.is_text {
            region
                .picture
                .as_ref()
                .filter(|pic| pic.format.chroma == VLC_CODEC_YUVP)
                .and_then(|pic| pic.format.palette.as_ref())
                .unwrap_or(&empty_palette)
        } else {
            &empty_palette
        };

        s.write(8, DVBSUB_SYNC_BYTE as u32);
        s.write(8, DVBSUB_ST_CLUT_DEFINITION as u32);
        s.write(16, 1); // Page id
        s.write(16, (pal.entries * 6 + 2) as u32);
        s.write(8, 1); // Clut id
        s.write(4, self.clut_ver);
        self.clut_ver = self.clut_ver.wrapping_add(1);
        s.write(4, 0); // Reserved

        for i in 0..pal.entries {
            let entry = pal.palette[i];
            s.write(8, i as u32);
            s.write(1, u32::from(pal.entries == 4));
            s.write(1, u32::from(pal.entries == 16));
            s.write(1, u32::from(pal.entries == 256));
            s.write(4, 0); // Reserved
            s.write(1, 1); // Full range flag
            let y = if entry[3] != 0 {
                if entry[0] != 0 { entry[0] } else { 16 }
            } else {
                0
            };
            s.write(8, y as u32);
            s.write(8, entry[1] as u32);
            s.write(8, entry[2] as u32);
            s.write(8, (0xff - entry[3]) as u32);
        }
    }

    fn encode_region_composition(&mut self, s: &mut BitWriter, subpic: &Subpicture) {
        for (i_region, region) in subpic.regions.iter().enumerate() {
            let mut entries = 4usize;
            let mut depth = 0x1u32;
            let mut bg = 0usize;
            let is_text = region.is_text;

            if !is_text {
                let Some(ref pic) = region.picture else {
                    break;
                };
                let Some(ref pal) = pic.format.palette else {
                    break;
                };
                entries = pal.entries;
                depth = if entries == 4 {
                    0x1
                } else if entries == 16 {
                    0x2
                } else {
                    0x3
                };
                bg = (0..pal.entries)
                    .find(|&idx| pal.palette[idx][3] == 0)
                    .unwrap_or(pal.entries);
            }

            s.write(8, DVBSUB_SYNC_BYTE as u32);
            s.write(8, DVBSUB_ST_REGION_COMPOSITION as u32);
            s.write(16, 1); // Page id
            s.write(16, 10 + 6 + if is_text { 2 } else { 0 });
            s.write(8, i_region as u32);
            s.write(4, self.region_ver);
            self.region_ver = self.region_ver.wrapping_add(1);

            s.write(1, u32::from(bg < entries)); // Fill
            s.write(3, 0); // Reserved
            s.write(16, self.regions[i_region].width as u32);
            s.write(16, self.regions[i_region].height as u32);
            s.write(3, depth);
            s.write(3, depth);
            s.write(2, 0); // Reserved
            s.write(8, 1); // Clut id
            s.write(8, bg as u32);
            s.write(4, bg as u32);
            s.write(2, bg as u32);
            s.write(2, 0); // Reserved

            s.write(16, i_region as u32);
            s.write(
                2,
                if is_text {
                    DVBSUB_OT_BASIC_CHAR as u32
                } else {
                    DVBSUB_OT_BASIC_BITMAP as u32
                },
            );
            s.write(2, 0); // Object provider flag
            s.write(12, 0); // Object horizontal position
            s.write(4, 0); // Reserved
            s.write(12, 0); // Object vertical position

            if is_text {
                s.write(8, 1); // foreground pixel code
                s.write(8, 0); // background pixel code
            }
        }
    }

    fn encode_object(&mut self, s: &mut BitWriter, subpic: &Subpicture) {
        for (i_region, region) in subpic.regions.iter().enumerate() {
            s.write(8, DVBSUB_SYNC_BYTE as u32);
            s.write(8, DVBSUB_ST_OBJECT_DATA as u32);
            s.write(16, 1); // Page id

            let length_pos = s.pos();
            s.write(16, 0); // Segment length placeholder
            s.write(16, i_region as u32); // Object id
            s.write(4, self.region_ver);
            self.region_ver = self.region_ver.wrapping_add(1);

            if region.is_text {
                s.write(2, 1);
            } else if region
                .picture
                .as_ref()
                .is_some_and(|p| p.format.chroma == VLC_CODEC_YUVP)
            {
                s.write(2, 0);
            } else {
                continue;
            }

            s.write(1, 0); // non modifying color flag
            s.write(1, 0); // Reserved

            if region.is_text {
                let Some(ref text_seg) = region.text else {
                    continue;
                };
                let bytes = text_seg.text.as_bytes();
                let count = bytes.len().min(256);
                s.write(8, count as u32);
                for &b in &bytes[..count] {
                    s.write(16, b as u32);
                }
                let seg_len = ((s.pos() - length_pos) / 8).saturating_sub(2) as u16;
                s.set_u16_be(length_pos / 8, seg_len);
                continue;
            }

            let update_pos = s.pos();
            s.write(16, 0); // topfield data block length
            s.write(16, 0); // bottomfield data block length

            let top_start = s.pos();
            encode_pixel_data(s, region, true);
            let top_len = ((s.pos() - top_start) / 8) as u16;
            s.set_u16_be(update_pos / 8, top_len);

            let bot_start = s.pos();
            encode_pixel_data(s, region, false);
            let bot_len = ((s.pos() - bot_start) / 8) as u16;
            s.set_u16_be(update_pos / 8 + 2, bot_len);

            s.align_0();
            if s.pos() % 16 != 0 {
                s.write(8, 0);
            }

            let seg_len = ((s.pos() - length_pos) / 8).saturating_sub(2) as u16;
            s.set_u16_be(length_pos / 8, seg_len);
        }
    }
}

/// Encodes either the top (`true`) or bottom (`false`) interlaced field of a bitmap region (`encode_pixel_data`).
pub fn encode_pixel_data(s: &mut BitWriter, region: &SubpictureRegion, top: bool) {
    let Some(ref pic) = region.picture else {
        return;
    };
    let Some(ref pal) = pic.format.palette else {
        return;
    };
    let vis_h = region.fmt.visible_height as usize;
    let start_line = usize::from(!top);

    for line in (start_line..vis_h).step_by(2) {
        match pal.entries {
            0 => {}
            4 => {
                s.write(8, DVBSUB_DT_2BP_CODE_STRING as u32);
                encode_pixel_line_2bp(s, region, line);
            }
            16 => {
                s.write(8, DVBSUB_DT_4BP_CODE_STRING as u32);
                encode_pixel_line_4bp(s, region, line);
            }
            256 => {
                s.write(8, DVBSUB_DT_8BP_CODE_STRING as u32);
                encode_pixel_line_8bp(s, region, line);
            }
            _ => {}
        }
        s.write(8, DVBSUB_DT_END_LINE as u32);
    }
}

/// Encodes a single 2bpp pixel line (`encode_pixel_line_2bp`).
pub fn encode_pixel_line_2bp(s: &mut BitWriter, region: &SubpictureRegion, line: usize) {
    let Some(ref pic) = region.picture else {
        return;
    };
    let Some(plane) = pic.planes.first() else {
        return;
    };
    let width = region.fmt.visible_width as usize;
    let row_start = plane.pitch.saturating_mul(line);
    if width == 0 || row_start + width > plane.pixels.len() {
        s.write(2, 0);
        s.write(1, 0);
        s.write(1, 0);
        s.write(2, 0);
        s.align_0();
        return;
    }

    let data = &plane.pixels[row_start..row_start + width];
    let mut last_pixel = data[0];
    let mut length = 0usize;

    for i in 0..=width {
        if i != width && data[i] == last_pixel && length != 284 {
            length += 1;
            continue;
        }

        if length == 1 || length == 11 || length == 28 {
            if last_pixel != 0 {
                s.write(2, last_pixel as u32);
            } else {
                s.write(2, 0);
                s.write(1, 0);
                s.write(1, 1);
            }
            length -= 1;
        }

        if length == 2 {
            if last_pixel != 0 {
                s.write(2, last_pixel as u32);
                s.write(2, last_pixel as u32);
            } else {
                s.write(2, 0);
                s.write(1, 0);
                s.write(1, 0);
                s.write(2, 1);
            }
        } else if length > 2 {
            s.write(2, 0);
            if length <= 10 {
                s.write(1, 1);
                s.write(3, (length - 3) as u32);
                s.write(2, last_pixel as u32);
            } else {
                s.write(1, 0);
                s.write(1, 0);
                if length <= 27 {
                    s.write(2, 2);
                    s.write(4, (length - 12) as u32);
                    s.write(2, last_pixel as u32);
                } else {
                    s.write(2, 3);
                    s.write(8, (length - 29) as u32);
                    s.write(2, last_pixel as u32);
                }
            }
        }

        if i == width {
            break;
        }
        last_pixel = data[i];
        length = 1;
    }

    // Stop
    s.write(2, 0);
    s.write(1, 0);
    s.write(1, 0);
    s.write(2, 0);
    s.align_0();
}

/// Encodes a single 4bpp pixel line (`encode_pixel_line_4bp`).
pub fn encode_pixel_line_4bp(s: &mut BitWriter, region: &SubpictureRegion, line: usize) {
    let Some(ref pic) = region.picture else {
        return;
    };
    let Some(plane) = pic.planes.first() else {
        return;
    };
    let width = region.fmt.visible_width as usize;
    let row_start = plane.pitch.saturating_mul(line);
    if width == 0 || row_start + width > plane.pixels.len() {
        s.write(8, 0);
        s.align_0();
        return;
    }

    let data = &plane.pixels[row_start..row_start + width];
    let mut last_pixel = data[0];
    let mut length = 0usize;

    for i in 0..=width {
        if i != width && data[i] == last_pixel && length != 280 {
            length += 1;
            continue;
        }

        if length == 1 || (length == 3 && last_pixel != 0) || length == 8 {
            if last_pixel != 0 {
                s.write(4, last_pixel as u32);
            } else {
                s.write(4, 0);
                s.write(1, 1);
                s.write(1, 1);
                s.write(2, 0);
            }
            length -= 1;
        }

        if length == 2 {
            if last_pixel != 0 {
                s.write(4, last_pixel as u32);
                s.write(4, last_pixel as u32);
            } else {
                s.write(4, 0);
                s.write(1, 1);
                s.write(1, 1);
                s.write(2, 1);
            }
        } else if last_pixel == 0 && (3..=9).contains(&length) {
            s.write(4, 0);
            s.write(1, 0);
            s.write(3, (length - 2) as u32);
        } else if length > 2 {
            s.write(4, 0);
            s.write(1, 1);
            if length <= 7 {
                s.write(1, 0);
                s.write(2, (length - 4) as u32);
                s.write(4, last_pixel as u32);
            } else {
                s.write(1, 1);
                if length <= 24 {
                    s.write(2, 2);
                    s.write(4, (length - 9) as u32);
                    s.write(4, last_pixel as u32);
                } else {
                    s.write(2, 3);
                    s.write(8, (length - 25) as u32);
                    s.write(4, last_pixel as u32);
                }
            }
        }

        if i == width {
            break;
        }
        last_pixel = data[i];
        length = 1;
    }

    s.write(8, 0);
    s.align_0();
}

/// Encodes a single 8bpp pixel line (`encode_pixel_line_8bp`).
pub fn encode_pixel_line_8bp(s: &mut BitWriter, region: &SubpictureRegion, line: usize) {
    let Some(ref pic) = region.picture else {
        return;
    };
    let Some(plane) = pic.planes.first() else {
        return;
    };
    let width = region.fmt.visible_width as usize;
    let row_start = plane.pitch.saturating_mul(line);
    if width == 0 || row_start + width > plane.pixels.len() {
        s.write(8, 0);
        s.write(8, 0);
        s.align_0();
        return;
    }

    let data = &plane.pixels[row_start..row_start + width];
    let mut last_pixel = data[0];
    let mut length = 0usize;

    for i in 0..=width {
        if i != width && data[i] == last_pixel && length != 127 {
            length += 1;
            continue;
        }

        if length == 1 && last_pixel != 0 {
            s.write(8, last_pixel as u32);
        } else if length == 2 && last_pixel != 0 {
            s.write(8, last_pixel as u32);
            s.write(8, last_pixel as u32);
        } else if length <= 127 {
            s.write(8, 0);
            if last_pixel == 0 {
                s.write(1, 0);
                s.write(7, length as u32);
            } else {
                s.write(1, 1);
                s.write(7, length as u32);
                s.write(8, last_pixel as u32);
            }
        }

        if i == width {
            break;
        }
        last_pixel = data[i];
        length = 1;
    }

    s.write(8, 0);
    s.write(8, 0);
    s.align_0();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_clut_matches_en300743() {
        let clut = build_default_clut();
        // 2-bit entry 0 is fully transparent, entry 1 is white, entry 2 is black
        assert_eq!(clut.c_2b[0].t, 0xff);
        assert_eq!(clut.c_2b[1].y, 255);
        assert_eq!(clut.c_2b[1].t, 0);
        assert_eq!(clut.c_2b[2].y, 0);
        assert_eq!(clut.c_2b[2].t, 0);
        assert_eq!(clut.c_2b[3].y, 127);

        // 4-bit entry 0 is transparent, entry 1 is full red (R=255, G=0, B=0)
        assert_eq!(clut.c_4b[0].t, 0xff);
        assert_eq!(clut.c_4b[1].y, 76);
        assert_eq!(clut.c_4b[1].t, 0);
        assert_eq!(clut.c_8b_entries, 256);
    }

    #[test]
    fn rle_line_roundtrip_2bp_4bp_8bp() {
        for (entries, depth_kind) in [(4usize, 2u8), (16usize, 4u8), (256usize, 8u8)] {
            let pattern: Vec<u8> = match depth_kind {
                2 => vec![0, 1, 2, 2, 3, 3, 3, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
                4 => vec![0, 0, 0, 5, 5, 5, 5, 15, 0, 1, 2, 3, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7],
                _ => vec![0, 0, 0, 42, 42, 200, 200, 200, 200, 0, 1, 255, 128, 128, 128],
            };
            let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
            fmt.width = pattern.len() as u32;
            fmt.visible_width = pattern.len() as u32;
            fmt.height = 1;
            fmt.visible_height = 1;
            let mut pal = VideoPalette::default();
            pal.entries = entries;
            fmt.palette = Some(pal);

            let mut region = SubpictureRegion::new_bitmap(fmt);
            region.picture.as_mut().unwrap().planes[0].pixels = pattern.clone();

            let mut bw = BitWriter::new();
            match depth_kind {
                2 => encode_pixel_line_2bp(&mut bw, &region, 0),
                4 => encode_pixel_line_4bp(&mut bw, &region, 0),
                _ => encode_pixel_line_8bp(&mut bw, &region, 0),
            }

            let bytes = bw.into_bytes();
            let mut br = BitReader::new(&bytes);
            let mut decoded = vec![0xffu8; pattern.len()];
            let mut off = 0usize;
            match depth_kind {
                2 => pdata_2bpp(&mut br, &mut decoded, &mut off),
                4 => pdata_4bpp(&mut br, &mut decoded, &mut off),
                _ => pdata_8bpp(&mut br, &mut decoded, &mut off),
            }
            assert_eq!(off, pattern.len());
            assert_eq!(decoded, pattern);
        }
    }

    #[test]
    fn encoder_decoder_full_packet_roundtrip() {
        let mut enc = DvbSubEncoder::open(VLC_CODEC_DVBS, false, 0, 0).unwrap();
        let mut dec = DvbSubDecoder::open(VLC_CODEC_DVBS, 0x0001_0001, 0, -1, -1).unwrap();

        let mut fmt = VideoFormat::init(VLC_CODEC_YUVP);
        fmt.width = 8;
        fmt.visible_width = 8;
        fmt.height = 4;
        fmt.visible_height = 4;
        let mut pal = VideoPalette::default();
        pal.entries = 4;
        pal.palette[0] = [0, 128, 128, 0];
        pal.palette[1] = [235, 128, 128, 255];
        pal.palette[2] = [16, 128, 128, 255];
        pal.palette[3] = [120, 90, 160, 200];
        fmt.palette = Some(pal);

        let mut region = SubpictureRegion::new_bitmap(fmt);
        region.x = 100;
        region.y = 200;
        let pixels = vec![
            0, 1, 1, 2, 2, 3, 3, 0,
            1, 1, 2, 2, 3, 3, 0, 1,
            2, 2, 3, 3, 0, 0, 1, 1,
            3, 3, 0, 0, 1, 2, 3, 0,
        ];
        region.picture.as_mut().unwrap().planes[0].pixels = pixels.clone();

        let mut spu_in = Subpicture {
            start: vlc_tick_from_sec(2),
            stop: vlc_tick_from_sec(5),
            ephemer: false,
            subtitle: true,
            original_picture_width: 720,
            original_picture_height: 576,
            regions: vec![region],
        };

        let frames = enc.encode(&mut spu_in).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].pts, vlc_tick_from_sec(2));
        assert_eq!(frames[1].pts, vlc_tick_from_sec(5));

        let decoded_spu = dec.decode(Some(&frames[0])).unwrap().expect("expected subpicture");
        assert_eq!(decoded_spu.start, vlc_tick_from_sec(2));
        assert_eq!(decoded_spu.regions.len(), 1);
        let out_reg = &decoded_spu.regions[0];
        assert_eq!(out_reg.x, 100);
        assert_eq!(out_reg.y, 200);
        assert_eq!(out_reg.picture.as_ref().unwrap().planes[0].pixels, pixels);

        // End-of-display packet clears regions
        let clear_spu = dec.decode(Some(&frames[1])).unwrap().expect("expected clear subpicture");
        assert!(clear_spu.regions.is_empty());
    }

    #[test]
    fn dds_windowed_and_alternative_clut() {
        let mut dec = DvbSubDecoder::open(VLC_CODEC_DVBS, 0x0001_0001, 0, 10, 20).unwrap();

        let mut bw = BitWriter::new();
        bw.write(8, DVBSUB_DATA_IDENTIFIER as u32);
        bw.write(8, DVBSUB_SUBTITLE_STREAM_ID as u32);

        // Display Definition Segment (windowed, 1920x1080, offset 50,60)
        bw.write(8, DVBSUB_SYNC_BYTE as u32);
        bw.write(8, DVBSUB_ST_DISPLAY_DEFINITION as u32);
        bw.write(16, 1);
        bw.write(16, 13);
        bw.write(4, 1); // version
        bw.write(1, 1); // windowed
        bw.write(3, 0);
        bw.write(16, 1919);
        bw.write(16, 1079);
        bw.write(16, 50);
        bw.write(16, 1870);
        bw.write(16, 60);
        bw.write(16, 1020);

        // Alternative CLUT segment (8-bit, BT.2020 HDR PQ)
        bw.write(8, DVBSUB_SYNC_BYTE as u32);
        bw.write(8, DVBSUB_ST_ALTERNATE_CLUT as u32);
        bw.write(16, 1);
        bw.write(16, 8);
        bw.write(8, 2); // clut id
        bw.write(4, 1); // version
        bw.write(4, 0);
        bw.write(2, 0); // 256 max
        bw.write(2, 0); // YCbCr
        bw.write(3, DVBSUB_ST_BITDEPTH_8BIT as u32);
        bw.write(1, 0);
        bw.write(8, DVBSUB_ST_COLORIMETRY_HDR_PQ as u32);
        bw.write(8, 200);
        bw.write(8, 128);
        bw.write(8, 128);
        bw.write(8, 0);

        // Region Composition Segment
        bw.write(8, DVBSUB_SYNC_BYTE as u32);
        bw.write(8, DVBSUB_ST_REGION_COMPOSITION as u32);
        bw.write(16, 1);
        bw.write(16, 10);
        bw.write(8, 3); // region id
        bw.write(4, 1); // version
        bw.write(1, 1); // fill
        bw.write(3, 0);
        bw.write(16, 4);
        bw.write(16, 4);
        bw.write(3, 3);
        bw.write(3, 3);
        bw.write(2, 0);
        bw.write(8, 2); // clut id
        bw.write(8, 0);
        bw.write(4, 0);
        bw.write(2, 0);
        bw.write(2, 0);

        // Page Composition Segment
        bw.write(8, DVBSUB_SYNC_BYTE as u32);
        bw.write(8, DVBSUB_ST_PAGE_COMPOSITION as u32);
        bw.write(16, 1);
        bw.write(16, 8);
        bw.write(8, 5);
        bw.write(4, 1);
        bw.write(2, DVBSUB_PCS_STATE_ACQUISITION as u32);
        bw.write(2, 0);
        bw.write(8, 3);
        bw.write(8, 0);
        bw.write(16, 15);
        bw.write(16, 25);

        bw.write(8, 0xff); // End marker

        let mut frame = VlcFrame::new(bw.into_bytes());
        frame.pts = vlc_tick_from_sec(1);

        let spu = dec.decode(Some(&frame)).unwrap().expect("expected subpicture");
        assert_eq!(spu.original_picture_width, 1920);
        assert_eq!(spu.original_picture_height, 1080);
        assert_eq!(spu.regions.len(), 1);
        assert_eq!(spu.regions[0].x, 10 + 50 + 15);
        assert_eq!(spu.regions[0].y, 20 + 60 + 25);
        assert_eq!(spu.regions[0].fmt.space, VideoColorSpace::Bt2020);
        assert_eq!(spu.regions[0].fmt.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(spu.regions[0].fmt.color_range, VideoColorRange::Full);
    }

    #[test]
    fn yuva_to_yuvp_quantizes_and_dithers() {
        let mut pic = Picture::new_yuva(4, 4);
        for i in 0..16 {
            pic.planes[0].pixels[i] = ((i * 17) & 0xff) as u8;
            pic.planes[1].pixels[i] = 128;
            pic.planes[2].pixels[i] = 128;
            pic.planes[3].pixels[i] = if i % 2 == 0 { 255 } else { 0 };
        }
        let reg = SubpictureRegion {
            fmt: pic.format.clone(),
            picture: Some(pic),
            ..SubpictureRegion::default()
        };
        let mut spu = Subpicture {
            regions: vec![reg],
            ..Subpicture::default()
        };
        DvbSubEncoder::yuva_to_yuvp(&mut spu);
        let out = spu.regions[0].picture.as_ref().unwrap();
        assert_eq!(out.format.chroma, VLC_CODEC_YUVP);
        assert_eq!(out.format.palette.as_ref().unwrap().entries, 256);
    }
}
