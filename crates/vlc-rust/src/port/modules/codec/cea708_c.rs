//! Pure-Rust port of `videolan/vlc` `modules/codec/cea708.c` (CEA-708 DTVCC subtitles decoder).
//!
//! Upstream provenance:
//! - Source: `modules/codec/cea708.c` (and declarations from `modules/codec/cea708.h`,
//!   constants from `modules/codec/substext.h`, `include/vlc_text_style.h`, `include/vlc_subpicture.h`)
//! - Copyright © 2017 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Maximum DTVCC packet payload size in bytes (`CEA708_DTVCC_MAX_PKT_SIZE`).
pub const CEA708_DTVCC_MAX_PKT_SIZE: usize = 128;

/// Service decoder ring buffer capacity (`CEA708_SERVICE_INPUT_BUFFER`).
pub const CEA708_SERVICE_INPUT_BUFFER: usize = 128;

/// Number of CEA-708 windows per service (`CEA708_WINDOWS_COUNT`).
pub const CEA708_WINDOWS_COUNT: usize = 8;

/// Number of predefined NTSC window and pen styles (`CEA708_PREDEFINED_STYLES`).
pub const CEA708_PREDEFINED_STYLES: usize = 7;

/// CEA-708 screen grid rows (`CEA708_SCREEN_ROWS`).
pub const CEA708_SCREEN_ROWS: usize = 75;
/// CEA-708 4:3 screen grid columns (`CEA708_SCREEN_COLS_43`).
pub const CEA708_SCREEN_COLS_43: usize = 160;
/// CEA-708 16:9 screen grid columns (`CEA708_SCREEN_COLS_169`).
pub const CEA708_SCREEN_COLS_169: usize = 210;

/// Safe title margin ratio (`CEA708_SCREEN_SAFE_MARGIN_RATIO`).
pub const CEA708_SCREEN_SAFE_MARGIN_RATIO: f64 = 0.10;
/// Relative safe area height (`CEA708_SAFE_AREA_REL`).
pub const CEA708_SAFE_AREA_REL: f64 = 1.0 - CEA708_SCREEN_SAFE_MARGIN_RATIO;

/// Maximum columns in a CEA-708 window (`CEA708_WINDOW_MAX_COLS`).
pub const CEA708_WINDOW_MAX_COLS: usize = 42;
/// Maximum rows in a CEA-708 window (`CEA708_WINDOW_MAX_ROWS`).
pub const CEA708_WINDOW_MAX_ROWS: usize = 15;

/// Standard row height relative to screen (`CEA708_ROW_HEIGHT_STANDARD`).
pub const CEA708_ROW_HEIGHT_STANDARD: f64 = CEA708_SAFE_AREA_REL / CEA708_WINDOW_MAX_ROWS as f64;
/// Ratio between line height and font size (`CEA708_FONT_TO_LINE_HEIGHT_RATIO`).
pub const CEA708_FONT_TO_LINE_HEIGHT_RATIO: f64 = 1.06;

/// Vertical start of center-anchored window range (`CEA708_CENTER_ANCHOR_START`).
pub const CEA708_CENTER_ANCHOR_START: f32 = 0.25;
/// Vertical span of center-anchored window range (`CEA708_CENTER_ANCHOR_RANGE`).
pub const CEA708_CENTER_ANCHOR_RANGE: f32 = 0.5;

/// Relative font size (%) for standard pen (`CEA708_FONTRELSIZE_STANDARD`).
pub const CEA708_FONTRELSIZE_STANDARD: f64 =
    100.0 * CEA708_ROW_HEIGHT_STANDARD / CEA708_FONT_TO_LINE_HEIGHT_RATIO;
/// Relative font size (%) for small pen (`CEA708_FONTRELSIZE_SMALL`).
pub const CEA708_FONTRELSIZE_SMALL: f64 = CEA708_FONTRELSIZE_STANDARD * 0.7;
/// Relative font size (%) for large pen (`CEA708_FONTRELSIZE_LARGE`).
pub const CEA708_FONTRELSIZE_LARGE: f64 = CEA708_FONTRELSIZE_STANDARD * 1.3;

// Decoder internal status bitflags (`enum cea708_status_e`).
pub const CEA708_STATUS_OK: u32 = 1 << 0;
pub const CEA708_STATUS_STARVING: u32 = 1 << 1;
pub const CEA708_STATUS_OUTPUT: u32 = 1 << 2;

// C0 control codes (`enum cea708_c0_codes`).
pub const CEA708_C0_NUL: u8 = 0x00;
pub const CEA708_C0_ETX: u8 = 0x03;
pub const CEA708_C0_BS: u8 = 0x08;
pub const CEA708_C0_FF: u8 = 0x0C;
pub const CEA708_C0_CR: u8 = 0x0D;
pub const CEA708_C0_HCR: u8 = 0x0E;
pub const CEA708_C0_EXT1: u8 = 0x10;
pub const CEA708_C0_P16: u8 = 0x18;

// C1 control codes (`enum cea708_c1_codes`).
pub const CEA708_C1_CW0: u8 = 0x80;
pub const CEA708_C1_CW7: u8 = 0x87;
pub const CEA708_C1_CLW: u8 = 0x88;
pub const CEA708_C1_DSW: u8 = 0x89;
pub const CEA708_C1_HDW: u8 = 0x8A;
pub const CEA708_C1_TGW: u8 = 0x8B;
pub const CEA708_C1_DLW: u8 = 0x8C;
pub const CEA708_C1_DLY: u8 = 0x8D;
pub const CEA708_C1_DLC: u8 = 0x8E;
pub const CEA708_C1_RST: u8 = 0x8F;
pub const CEA708_C1_SPA: u8 = 0x90;
pub const CEA708_C1_SPC: u8 = 0x91;
pub const CEA708_C1_SPL: u8 = 0x92;
pub const CEA708_C1_SWA: u8 = 0x97;
pub const CEA708_C1_DF0: u8 = 0x98;
pub const CEA708_C1_DF7: u8 = 0x9F;

// Text style constants mirroring `include/vlc_text_style.h`.
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;
pub const STYLE_NO_DEFAULTS: u16 = 0x0000;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;
pub const STYLE_BLINK_BACKGROUND: u16 = 1 << 11;

// Subpicture alignment flags mirroring `include/vlc_subpicture.h`.
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

// Region updater flags mirroring `modules/codec/substext.h`.
pub const UPDT_REGION_ORIGIN_X_IS_RATIO: i32 = 1 << 0;
pub const UPDT_REGION_ORIGIN_Y_IS_RATIO: i32 = 1 << 1;
pub const UPDT_REGION_USES_GRID_COORDINATES: i32 = 1 << 5;
pub const UPDT_REGION_USES_16_9_GRID: i32 = 1 << 6;

/// Converts sample count and sample rate into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
}

/// Callback type invoked by [`Cea708Demux`] when a complete DTVCC service block is assembled.
pub type ServiceDataHandler = Box<dyn FnMut(u8, VlcTick, &[u8]) + Send>;

/// DTVCC packet demuxer and service block aggregator (`cea708_demux_t`).
pub struct Cea708Demux {
    pkt_sequence: i8,
    total_data: u8,
    data_len: u8,
    data: [u8; CEA708_DTVCC_MAX_PKT_SIZE],
    time: VlcTick,
    callback: ServiceDataHandler,
}

impl Cea708Demux {
    /// Creates a new DTVCC demuxer (`CEA708_DTVCC_Demuxer_New`).
    pub fn new<F>(callback: F) -> Self
    where
        F: FnMut(u8, VlcTick, &[u8]) + Send + 'static,
    {
        let mut demux = Self {
            pkt_sequence: -1,
            total_data: 0,
            data_len: 0,
            data: [0; CEA708_DTVCC_MAX_PKT_SIZE],
            time: 0,
            callback: Box::new(callback),
        };
        demux.flush();
        demux
    }

    /// Resets the packet assembly state (`CEA708_DTVCC_Demuxer_Flush`).
    pub fn flush(&mut self) {
        self.pkt_sequence = -1;
        self.total_data = 0;
        self.data_len = 0;
    }

    /// Parses assembled DTVCC packet bytes into individual service blocks
    /// (`CEA708_DTVCC_Demux_ServiceBlocks`).
    fn demux_service_blocks(&mut self, start: VlcTick) {
        let len = self.data_len as usize;
        let mut idx = 0usize;

        while len.saturating_sub(idx) >= 2 {
            let mut sid = self.data[idx] >> 5;
            let block_size = (self.data[idx] & 0x1F) as usize;

            if sid == 0x07 {
                sid = self.data[idx + 1] & 0x3F;
                if sid < 0x07 {
                    return;
                }
                idx += 1;
            }

            let remaining_after_hdr = len - idx - 1;
            if block_size == 0 || block_size > remaining_after_hdr {
                return;
            }
            idx += 1;

            let end = idx + block_size;
            (self.callback)(sid, start, &self.data[idx..end]);
            idx = end;
        }
    }

    /// Pushes a 3-byte cc_data triplet into the DTVCC demuxer (`CEA708_DTVCC_Demuxer_Push`).
    pub fn push(&mut self, start: VlcTick, data: [u8; 3]) {
        if (data[0] & 0x03) == 3 {
            // Header packet
            let pkt_sequence = (data[1] >> 6) as i8;

            // Packet loss / discontinuity: trash buffer
            if pkt_sequence > 0 && ((self.pkt_sequence + 1) % 4) != pkt_sequence {
                self.data_len = 0;
                self.total_data = 0;
                self.pkt_sequence = pkt_sequence;
                return;
            }

            let mut pktsize = data[1] & 63;
            if pktsize == 0 {
                pktsize = 127;
            } else {
                pktsize = pktsize * 2 - 1;
            }

            self.pkt_sequence = pkt_sequence;
            self.total_data = pktsize;
            self.data_len = 0;
            self.time = start;
            self.data[self.data_len as usize] = data[2];
            self.data_len += 1;
        } else if self.total_data > 0 {
            if (self.data_len as usize) + 2 <= CEA708_DTVCC_MAX_PKT_SIZE {
                self.data[self.data_len as usize] = data[1];
                self.data[self.data_len as usize + 1] = data[2];
                self.data_len += 2;
            } else {
                self.total_data = 0;
                self.data_len = 0;
                return;
            }
        }

        // Packet assembly finished, extract service blocks
        if self.data_len > 0 && self.data_len >= self.total_data {
            if self.data_len == self.total_data {
                let time = self.time;
                self.demux_service_blocks(time);
            }
            self.total_data = 0;
            self.data_len = 0;
        }
    }
}

/// Service byte ring buffer (`cea708_input_buffer_t`).
#[derive(Debug, Clone)]
pub struct Cea708InputBuffer {
    ringbuffer: [u8; CEA708_SERVICE_INPUT_BUFFER],
    start: u8,
    capacity: u8,
}

impl Default for Cea708InputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Cea708InputBuffer {
    pub const fn new() -> Self {
        Self {
            ringbuffer: [0; CEA708_SERVICE_INPUT_BUFFER],
            start: 0,
            capacity: 0,
        }
    }

    pub fn init(&mut self) {
        self.capacity = 0;
        self.start = 0;
    }

    pub const fn size(&self) -> u8 {
        self.capacity
    }

    pub const fn remain(&self) -> u8 {
        (CEA708_SERVICE_INPUT_BUFFER as u8) - self.capacity
    }

    pub fn add(&mut self, a: u8) {
        if self.remain() > 0 {
            let idx = (self.start as usize + self.capacity as usize) % CEA708_SERVICE_INPUT_BUFFER;
            self.ringbuffer[idx] = a;
            self.capacity += 1;
        }
    }

    pub fn peek(&self, off: u8) -> u8 {
        if (off as usize) + 1 > self.capacity as usize {
            return 0;
        }
        let idx = (self.start as usize + off as usize) % CEA708_SERVICE_INPUT_BUFFER;
        self.ringbuffer[idx]
    }

    pub fn get(&mut self) -> u8 {
        let a = self.peek(0);
        if self.capacity > 0 {
            self.start = ((self.start as usize + 1) % CEA708_SERVICE_INPUT_BUFFER) as u8;
            self.capacity -= 1;
        }
        a
    }
}

/// CEA-708 opacity (`enum cea708_opacity_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708Opacity {
    Solid = 0,
    Flash = 1,
    Translucent = 2,
    Transparent = 3,
}

impl Cea708Opacity {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Solid,
            1 => Self::Flash,
            2 => Self::Translucent,
            _ => Self::Transparent,
        }
    }
}

/// CEA-708 edge / border type (`enum cea708_edge_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708Edge {
    None = 0,
    Raised = 1,
    Depressed = 2,
    Uniform = 3,
    LeftDropShadow = 4,
    RightDropShadow = 5,
}

impl Cea708Edge {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x07 {
            1 => Self::Raised,
            2 => Self::Depressed,
            3 => Self::Uniform,
            4 => Self::LeftDropShadow,
            5 => Self::RightDropShadow,
            _ => Self::None,
        }
    }
}

/// CEA-708 pen size.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708PenSize {
    Small = 0,
    Standard = 1,
    Large = 2,
}

impl Cea708PenSize {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Small,
            2 => Self::Large,
            _ => Self::Standard,
        }
    }
}

/// CEA-708 font style.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708Font {
    Undefined = 0,
    Monospaced = 1,
    Prop = 2,
    MonoSansSerif = 3,
    PropSansSerif = 4,
    Casual = 5,
    Cursive = 6,
    SmallCaps = 7,
}

impl Cea708Font {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x07 {
            1 => Self::Monospaced,
            2 => Self::Prop,
            3 => Self::MonoSansSerif,
            4 => Self::PropSansSerif,
            5 => Self::Casual,
            6 => Self::Cursive,
            7 => Self::SmallCaps,
            _ => Self::Undefined,
        }
    }
}

/// CEA-708 text tag.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708TextTag {
    Dialog = 0,
    Speaker = 1,
    SyntheticVoice = 2,
    DialogSecondaryLang = 3,
    Voiceover = 4,
    AudibleTranslation = 5,
    SubtitleTranslation = 6,
    VoiceQualityDescription = 7,
    SongLyrics = 8,
    FxDescription = 9,
    ScoreDescription = 10,
    Expletive = 11,
    NotToBeDisplayed = 15,
}

impl Cea708TextTag {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x0F {
            1 => Self::Speaker,
            2 => Self::SyntheticVoice,
            3 => Self::DialogSecondaryLang,
            4 => Self::Voiceover,
            5 => Self::AudibleTranslation,
            6 => Self::SubtitleTranslation,
            7 => Self::VoiceQualityDescription,
            8 => Self::SongLyrics,
            9 => Self::FxDescription,
            10 => Self::ScoreDescription,
            11 => Self::Expletive,
            15 => Self::NotToBeDisplayed,
            _ => Self::Dialog,
        }
    }
}

/// CEA-708 pen offset.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708PenOffset {
    Subscript = 0,
    Normal = 1,
    Superscript = 2,
}

impl Cea708PenOffset {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Subscript,
            2 => Self::Superscript,
            _ => Self::Normal,
        }
    }
}

/// Color and opacity pair for foreground/background pen attributes.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Cea708ColorAttr {
    pub color: u8,
    pub opacity: Cea708Opacity,
}

/// CEA-708 pen style (`cea708_pen_style_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Cea708PenStyle {
    pub size: Cea708PenSize,
    pub font: Cea708Font,
    pub text_tag: Cea708TextTag,
    pub offset: Cea708PenOffset,
    pub italics: bool,
    pub underline: bool,
    pub foreground: Cea708ColorAttr,
    pub background: Cea708ColorAttr,
    pub edge_color: u8,
    pub edge_type: Cea708Edge,
}

/// CEA-708 pen (`cea708_pen_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Cea708Pen {
    pub style: Cea708PenStyle,
    pub row: u8,
    pub col: u8,
}

/// CEA-708 window justification.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708Justify {
    Left = 0,
    Right = 1,
    Center = 2,
    Full = 3,
}

impl Cea708Justify {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            1 => Self::Right,
            2 => Self::Center,
            3 => Self::Full,
            _ => Self::Left,
        }
    }
}

/// CEA-708 print, scroll, and effect direction.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708Direction {
    Ltr = 0,
    Rtl = 1,
    Tb = 2,
    Bt = 3,
}

impl Cea708Direction {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            1 => Self::Rtl,
            2 => Self::Tb,
            3 => Self::Bt,
            _ => Self::Ltr,
        }
    }

    pub const fn reversed(self) -> Self {
        match self {
            Self::Ltr => Self::Rtl,
            Self::Rtl => Self::Ltr,
            Self::Tb => Self::Bt,
            Self::Bt => Self::Tb,
        }
    }
}

/// CEA-708 display effect.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708DisplayEffect {
    Snap = 0,
    Fade = 1,
    Wipe = 2,
}

impl Cea708DisplayEffect {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            1 => Self::Fade,
            2 => Self::Wipe,
            _ => Self::Snap,
        }
    }
}

/// CEA-708 window anchor point.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Cea708AnchorPoint {
    TopLeft = 0,
    TopCenter = 1,
    TopRight = 2,
    CenterLeft = 3,
    CenterCenter = 4,
    CenterRight = 5,
    BottomLeft = 6,
    BottomCenter = 7,
    BottomRight = 8,
}

impl Cea708AnchorPoint {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x0F {
            0 => Self::TopLeft,
            1 => Self::TopCenter,
            2 => Self::TopRight,
            3 => Self::CenterLeft,
            4 => Self::CenterCenter,
            5 => Self::CenterRight,
            6 => Self::BottomLeft,
            7 => Self::BottomCenter,
            8 => Self::BottomRight,
            _ => Self::CenterCenter,
        }
    }
}

/// CEA-708 window style (`cea708_window_style_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Cea708WindowStyle {
    pub justify: Cea708Justify,
    pub print_direction: Cea708Direction,
    pub scroll_direction: Cea708Direction,
    pub effect_direction: Cea708Direction,
    pub word_wrap: bool,
    pub display_effect: Cea708DisplayEffect,
    pub effect_speed: u8,
    pub fill_color: u8,
    pub fill_opacity: Cea708Opacity,
    pub border_type: Cea708Edge,
    pub border_color: u8,
}

const fn default_ntsc_pen_style(
    font: Cea708Font,
    edge_type: Cea708Edge,
    bg_opacity: Cea708Opacity,
) -> Cea708PenStyle {
    Cea708PenStyle {
        size: Cea708PenSize::Standard,
        font,
        text_tag: Cea708TextTag::Dialog,
        offset: Cea708PenOffset::Normal,
        italics: false,
        underline: false,
        foreground: Cea708ColorAttr {
            color: 0x2A,
            opacity: Cea708Opacity::Solid,
        },
        background: Cea708ColorAttr {
            color: 0x00,
            opacity: bg_opacity,
        },
        edge_color: 0x00,
        edge_type,
    }
}

/// Predefined NTSC pen styles (`cea708_default_pen_styles`).
pub const CEA708_DEFAULT_PEN_STYLES: [Cea708PenStyle; CEA708_PREDEFINED_STYLES] = [
    default_ntsc_pen_style(Cea708Font::Undefined, Cea708Edge::None, Cea708Opacity::Solid),
    default_ntsc_pen_style(Cea708Font::Monospaced, Cea708Edge::None, Cea708Opacity::Solid),
    default_ntsc_pen_style(Cea708Font::Prop, Cea708Edge::None, Cea708Opacity::Solid),
    default_ntsc_pen_style(Cea708Font::MonoSansSerif, Cea708Edge::None, Cea708Opacity::Solid),
    default_ntsc_pen_style(Cea708Font::PropSansSerif, Cea708Edge::None, Cea708Opacity::Solid),
    default_ntsc_pen_style(
        Cea708Font::MonoSansSerif,
        Cea708Edge::Uniform,
        Cea708Opacity::Transparent,
    ),
    default_ntsc_pen_style(
        Cea708Font::PropSansSerif,
        Cea708Edge::Uniform,
        Cea708Opacity::Transparent,
    ),
];

const fn default_ntsc_wa_style(
    justify: Cea708Justify,
    print_direction: Cea708Direction,
    scroll_direction: Cea708Direction,
    word_wrap: bool,
    fill_opacity: Cea708Opacity,
) -> Cea708WindowStyle {
    Cea708WindowStyle {
        justify,
        print_direction,
        scroll_direction,
        effect_direction: Cea708Direction::Ltr,
        word_wrap,
        display_effect: Cea708DisplayEffect::Snap,
        effect_speed: 1,
        fill_color: 0x00,
        fill_opacity,
        border_type: Cea708Edge::None,
        border_color: 0x00,
    }
}

/// Predefined NTSC window styles (`cea708_default_window_styles`).
pub const CEA708_DEFAULT_WINDOW_STYLES: [Cea708WindowStyle; CEA708_PREDEFINED_STYLES] = [
    default_ntsc_wa_style(
        Cea708Justify::Left,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        false,
        Cea708Opacity::Solid,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Left,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        false,
        Cea708Opacity::Transparent,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Center,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        false,
        Cea708Opacity::Solid,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Left,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        true,
        Cea708Opacity::Solid,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Left,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        true,
        Cea708Opacity::Transparent,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Center,
        Cea708Direction::Ltr,
        Cea708Direction::Bt,
        true,
        Cea708Opacity::Solid,
    ),
    default_ntsc_wa_style(
        Cea708Justify::Left,
        Cea708Direction::Tb,
        Cea708Direction::Rtl,
        false,
        Cea708Opacity::Solid,
    ),
];

/// Single row of UTF-8 character cells and pen styles (`cea708_text_row_t`).
#[derive(Debug, Clone)]
pub struct Cea708TextRow {
    pub characters: [u8; CEA708_WINDOW_MAX_COLS * 4],
    pub styles: [Cea708PenStyle; CEA708_WINDOW_MAX_COLS],
    pub firstcol: u8,
    pub lastcol: u8,
}

impl Default for Cea708TextRow {
    fn default() -> Self {
        Self::new()
    }
}

impl Cea708TextRow {
    pub fn new() -> Self {
        Self {
            characters: [0; CEA708_WINDOW_MAX_COLS * 4],
            styles: [CEA708_DEFAULT_PEN_STYLES[0]; CEA708_WINDOW_MAX_COLS],
            firstcol: CEA708_WINDOW_MAX_COLS as u8,
            lastcol: 0,
        }
    }
}

/// CEA-708 subtitle window state (`cea708_window_t`).
#[derive(Debug, Clone)]
pub struct Cea708Window {
    pub rows: [Option<Box<Cea708TextRow>>; CEA708_WINDOW_MAX_ROWS],
    pub firstrow: u8,
    pub lastrow: u8,
    pub priority: u8,
    pub anchor_point: Cea708AnchorPoint,
    pub anchor_offset_v: u8,
    pub anchor_offset_h: u8,
    pub row_count: u8,
    pub col_count: u8,
    pub relative: bool,
    pub row_lock: bool,
    pub column_lock: bool,
    pub visible: bool,
    pub style: Cea708WindowStyle,
    pub pen: Cea708PenStyle,
    pub row: u8,
    pub col: u8,
    pub defined: bool,
}

impl Default for Cea708Window {
    fn default() -> Self {
        Self::new()
    }
}

impl Cea708Window {
    pub fn new() -> Self {
        Self {
            rows: std::array::from_fn(|_| None),
            firstrow: CEA708_WINDOW_MAX_ROWS as u8,
            lastrow: 0,
            priority: 0,
            anchor_point: Cea708AnchorPoint::TopLeft,
            anchor_offset_v: 0,
            anchor_offset_h: 0,
            row_count: 0,
            col_count: 0,
            relative: false,
            row_lock: true,
            column_lock: true,
            visible: false,
            style: CEA708_DEFAULT_WINDOW_STYLES[0],
            pen: CEA708_DEFAULT_PEN_STYLES[0],
            row: 0,
            col: 0,
            defined: false,
        }
    }

    pub fn init(&mut self) {
        for slot in &mut self.rows {
            *slot = None;
        }
        self.firstrow = CEA708_WINDOW_MAX_ROWS as u8;
        self.lastrow = 0;
        self.priority = 0;
        self.anchor_point = Cea708AnchorPoint::TopLeft;
        self.anchor_offset_v = 0;
        self.anchor_offset_h = 0;
        self.row_count = 0;
        self.col_count = 0;
        self.relative = false;
        self.row_lock = true;
        self.column_lock = true;
        self.visible = false;
        self.style = CEA708_DEFAULT_WINDOW_STYLES[0];
        self.pen = CEA708_DEFAULT_PEN_STYLES[0];
        self.row = 0;
        self.col = 0;
        self.defined = false;
    }

    pub fn clear_text(&mut self) {
        for i in (self.firstrow as usize)..=(self.lastrow as usize) {
            if i < CEA708_WINDOW_MAX_ROWS {
                self.rows[i] = None;
            }
        }
        self.lastrow = 0;
        self.firstrow = CEA708_WINDOW_MAX_ROWS as u8;
    }

    pub fn reset(&mut self) {
        self.clear_text();
        self.init();
    }

    pub fn breaks_space(&self) -> bool {
        true
    }

    pub fn min_col(&self) -> u8 {
        let mut min_c = CEA708_WINDOW_MAX_COLS as u8;
        for i in (self.firstrow as usize)..=(self.lastrow as usize) {
            if i < CEA708_WINDOW_MAX_ROWS {
                if let Some(row) = &self.rows[i] {
                    if row.firstcol < min_c {
                        min_c = row.firstcol;
                    }
                }
            }
        }
        min_c
    }

    pub fn max_col(&self) -> u8 {
        let mut max_c = 0u8;
        for i in (self.firstrow as usize)..=(self.lastrow as usize) {
            if i < CEA708_WINDOW_MAX_ROWS {
                if let Some(row) = &self.rows[i] {
                    if row.lastcol > max_c {
                        max_c = row.lastcol;
                    }
                }
            }
        }
        max_c
    }

    pub fn active_col_count(&self) -> u8 {
        let r = self.row as usize;
        if r >= CEA708_WINDOW_MAX_ROWS {
            return 0;
        }
        match &self.rows[r] {
            Some(row) if row.firstcol <= row.lastcol => 1 + row.lastcol - row.firstcol,
            _ => 0,
        }
    }

    pub fn active_row_count(&self) -> u8 {
        if self.firstrow > self.lastrow {
            0
        } else {
            1 + self.lastrow - self.firstrow
        }
    }

    pub fn truncate(&mut self, direction: Cea708Direction) {
        match direction {
            Cea708Direction::Ltr => {
                // Deletes all rightmost col
                let max_c = self.max_col();
                let mut i = self.firstrow as usize;
                let end = self.lastrow as usize;
                while i <= end && i < CEA708_WINDOW_MAX_ROWS {
                    let drop_row = match &mut self.rows[i] {
                        Some(row) if row.lastcol == max_c => {
                            if row.firstcol >= row.lastcol {
                                true
                            } else {
                                row.lastcol -= 1;
                                false
                            }
                        }
                        _ => false,
                    };
                    if drop_row {
                        self.rows[i] = None;
                        if i == self.firstrow as usize {
                            self.firstrow += 1;
                        } else if i == self.lastrow as usize {
                            self.lastrow = self.lastrow.saturating_sub(1);
                        }
                    }
                    i += 1;
                }
            }
            Cea708Direction::Rtl => {
                // Deletes all leftmost col
                let min_c = self.min_col();
                let mut i = self.firstrow as usize;
                let end = self.lastrow as usize;
                while i <= end && i < CEA708_WINDOW_MAX_ROWS {
                    let drop_row = match &mut self.rows[i] {
                        Some(row) if row.firstcol == min_c => {
                            if row.firstcol >= row.lastcol {
                                true
                            } else {
                                row.firstcol += 1;
                                false
                            }
                        }
                        _ => false,
                    };
                    if drop_row {
                        self.rows[i] = None;
                        if i == self.firstrow as usize {
                            self.firstrow += 1;
                        } else if i == self.lastrow as usize {
                            self.lastrow = self.lastrow.saturating_sub(1);
                        }
                    }
                    i += 1;
                }
            }
            Cea708Direction::Tb => {
                // Deletes LAST row
                if self.active_row_count() > 0 {
                    let idx = self.lastrow as usize;
                    if idx < CEA708_WINDOW_MAX_ROWS {
                        self.rows[idx] = None;
                    }
                    if self.lastrow == 0 {
                        self.firstrow = CEA708_WINDOW_MAX_ROWS as u8;
                    } else {
                        self.lastrow -= 1;
                    }
                }
            }
            Cea708Direction::Bt => {
                // Deletes FIRST row
                if self.active_row_count() > 0 {
                    let idx = self.firstrow as usize;
                    if idx < CEA708_WINDOW_MAX_ROWS {
                        self.rows[idx] = None;
                    }
                    self.firstrow += 1;
                }
            }
        }
    }

    pub fn scroll(&mut self) {
        if self.active_row_count() == 0 {
            return;
        }

        match self.style.scroll_direction {
            Cea708Direction::Ltr => {
                // Move RIGHT
                if self.max_col() as usize == CEA708_WINDOW_MAX_COLS - 1 {
                    self.truncate(Cea708Direction::Ltr);
                }
                for i in (self.firstrow as usize)..=(self.lastrow as usize) {
                    if i >= CEA708_WINDOW_MAX_ROWS {
                        break;
                    }
                    if let Some(row) = &mut self.rows[i] {
                        if row.lastcol < row.firstcol {
                            continue;
                        }
                        let start = row.firstcol as usize * 4;
                        let end = (row.lastcol as usize + 1) * 4;
                        row.characters.copy_within(start..end, start + 4);
                        row.styles.copy_within(
                            row.firstcol as usize..=row.lastcol as usize,
                            row.firstcol as usize + 1,
                        );
                        row.firstcol += 1;
                        row.lastcol += 1;
                    }
                }
            }
            Cea708Direction::Rtl => {
                // Move LEFT
                if self.min_col() == 0 {
                    self.truncate(Cea708Direction::Rtl);
                }
                for i in (self.firstrow as usize)..=(self.lastrow as usize) {
                    if i >= CEA708_WINDOW_MAX_ROWS {
                        break;
                    }
                    if let Some(row) = &mut self.rows[i] {
                        if row.lastcol < row.firstcol {
                            continue;
                        }
                        if row.firstcol > 0 {
                            let start = row.firstcol as usize * 4;
                            let end = (row.lastcol as usize + 1) * 4;
                            row.characters.copy_within(start..end, start - 4);
                            row.styles.copy_within(
                                row.firstcol as usize..=row.lastcol as usize,
                                row.firstcol as usize - 1,
                            );
                            row.firstcol -= 1;
                            row.lastcol -= 1;
                        }
                    }
                }
            }
            Cea708Direction::Tb => {
                // Move DOWN
                if self.lastrow as usize == CEA708_WINDOW_MAX_ROWS - 1 {
                    self.truncate(Cea708Direction::Tb);
                }
                if self.active_row_count() > 0 {
                    for i in ((self.firstrow as usize)..=(self.lastrow as usize)).rev() {
                        if i + 1 < CEA708_WINDOW_MAX_ROWS {
                            self.rows[i + 1] = self.rows[i].take();
                        }
                    }
                    if (self.firstrow as usize) < CEA708_WINDOW_MAX_ROWS {
                        self.rows[self.firstrow as usize] = None;
                    }
                    self.firstrow += 1;
                    self.lastrow += 1;
                }
            }
            Cea708Direction::Bt => {
                // Move UP
                if self.firstrow == 0 {
                    self.truncate(Cea708Direction::Bt);
                }
                for i in (self.firstrow as usize)..=(self.lastrow as usize) {
                    if i > 0 && i < CEA708_WINDOW_MAX_ROWS {
                        self.rows[i - 1] = self.rows[i].take();
                    }
                }
                if (self.lastrow as usize) < CEA708_WINDOW_MAX_ROWS {
                    self.rows[self.lastrow as usize] = None;
                }
                if self.firstrow != 0 {
                    self.firstrow -= 1;
                }
                if self.lastrow != 0 {
                    self.lastrow -= 1;
                }
            }
        }
    }

    pub fn carriage_return(&mut self) {
        match self.style.scroll_direction {
            Cea708Direction::Ltr => {
                if self.col > 0 && self.active_col_count() < self.col_count {
                    self.col -= 1;
                } else {
                    self.scroll();
                }
                self.row = if self.style.print_direction == Cea708Direction::Tb {
                    0
                } else {
                    (CEA708_WINDOW_MAX_ROWS - 1) as u8
                };
            }
            Cea708Direction::Rtl => {
                if (self.col as usize) + 1 < CEA708_WINDOW_MAX_COLS
                    && self.active_col_count() < self.col_count
                {
                    self.col += 1;
                } else {
                    self.scroll();
                }
                self.row = if self.style.print_direction == Cea708Direction::Tb {
                    0
                } else {
                    (CEA708_WINDOW_MAX_ROWS - 1) as u8
                };
            }
            Cea708Direction::Tb => {
                if self.row > 0 && self.active_row_count() < self.row_count {
                    self.row -= 1;
                } else {
                    self.scroll();
                }
                self.col = if self.style.print_direction == Cea708Direction::Ltr {
                    0
                } else {
                    (CEA708_WINDOW_MAX_COLS - 1) as u8
                };
            }
            Cea708Direction::Bt => {
                if self.row + 1 < self.row_count {
                    self.row += 1;
                } else {
                    self.scroll();
                }
                self.col = if self.style.print_direction == Cea708Direction::Ltr {
                    0
                } else {
                    (CEA708_WINDOW_MAX_COLS - 1) as u8
                };
            }
        }
    }

    pub fn forward(&mut self) {
        match self.style.print_direction {
            Cea708Direction::Ltr => {
                if (self.col as usize) + 1 < CEA708_WINDOW_MAX_COLS {
                    self.col += 1;
                } else {
                    self.carriage_return();
                }
            }
            Cea708Direction::Rtl => {
                if self.col > 0 {
                    self.col -= 1;
                } else {
                    self.carriage_return();
                }
            }
            Cea708Direction::Tb => {
                if (self.row as usize) + 1 < CEA708_WINDOW_MAX_ROWS {
                    self.row += 1;
                } else {
                    self.carriage_return();
                }
            }
            Cea708Direction::Bt => {
                if self.row > 0 {
                    self.row -= 1;
                } else {
                    self.carriage_return();
                }
            }
        }
    }

    pub fn backward(&mut self) {
        let save = self.style.print_direction;
        self.style.print_direction = save.reversed();
        self.forward();
        self.style.print_direction = save;
    }

    pub fn write(&mut self, c: [u8; 4]) {
        if !self.defined {
            return;
        }
        if (self.row as usize) >= CEA708_WINDOW_MAX_ROWS
            || (self.col as usize) >= CEA708_WINDOW_MAX_COLS
        {
            return;
        }

        let r = self.row as usize;
        if self.rows[r].is_none() {
            self.rows[r] = Some(Box::new(Cea708TextRow::new()));
            if self.row < self.firstrow {
                self.firstrow = self.row;
            }
            if self.row > self.lastrow {
                self.lastrow = self.row;
            }
        }

        if let Some(row) = &mut self.rows[r] {
            let col = self.col as usize;
            row.characters[col * 4..col * 4 + 4].copy_from_slice(&c);
            row.styles[col] = self.pen;
            if self.col < row.firstcol {
                row.firstcol = self.col;
            }
            if self.col > row.lastcol {
                row.lastcol = self.col;
            }
        }

        self.forward();
    }
}

/// Video format subset required for CEA-708 coordinate aspect calculation (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Cea708VideoFormat {
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Text style output produced for a subtitle segment (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cea708TextStyle {
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
}

impl Default for Cea708TextStyle {
    fn default() -> Self {
        Self {
            features: STYLE_NO_DEFAULTS,
            style_flags: 0,
            font_relsize: 0.0,
            font_color: 0,
            font_alpha: 0,
            background_color: 0,
            background_alpha: 0,
        }
    }
}

/// Styled text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cea708TextSegment {
    pub text: String,
    pub style: Option<Cea708TextStyle>,
}

/// Normalized 2D coordinate (`origin` / `extent`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Cea708Point {
    pub x: f32,
    pub y: f32,
}

/// Subtitle region output (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cea708SubpictureRegion {
    pub origin: Cea708Point,
    pub extent: Cea708Point,
    pub flags: i32,
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub segments: Vec<Cea708TextSegment>,
}

impl Default for Cea708SubpictureRegion {
    fn default() -> Self {
        Self {
            origin: Cea708Point::default(),
            extent: Cea708Point::default(),
            flags: 0,
            align: SUBPICTURE_ALIGN_BOTTOM,
            absolute: false,
            in_window: false,
            inner_align: 0,
            segments: Vec::new(),
        }
    }
}

/// Decoded CEA-708 subpicture frame (`subpicture_t` + `subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cea708Subpicture {
    pub regions: Vec<Cea708SubpictureRegion>,
    pub margin_ratio: f32,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub subtitle: bool,
}

/// Converts a 6-bit CEA-708 RGB color into 24-bit `0x00RRGGBB` (`CEA708ColorConvert`).
pub const fn cea708_color_convert(c: u8) -> u32 {
    const VALUE: [u32; 4] = [0x00, 0x3F, 0xF0, 0xFF];
    let c = (c & 0x3F) as usize;
    (VALUE[(c >> 4) & 0x03] << 16) | (VALUE[(c >> 2) & 0x03] << 8) | VALUE[c & 0x03]
}

/// Converts a CEA-708 opacity into VLC 8-bit alpha (`CEA708AlphaConvert`).
pub const fn cea708_alpha_convert(opacity: Cea708Opacity) -> u8 {
    match opacity {
        Cea708Opacity::Translucent => STYLE_ALPHA_OPAQUE / 2,
        Cea708Opacity::Transparent => STYLE_ALPHA_TRANSPARENT,
        Cea708Opacity::Solid | Cea708Opacity::Flash => STYLE_ALPHA_OPAQUE,
    }
}

/// Converts a [`Cea708PenStyle`] into a [`Cea708TextStyle`] (`CEA708PenStyleToSegment`).
pub fn cea708_pen_style_to_segment(ps: &Cea708PenStyle, s: &mut Cea708TextStyle) {
    if ps.background.opacity != Cea708Opacity::Transparent {
        s.background_alpha = cea708_alpha_convert(ps.background.opacity);
        s.style_flags |= STYLE_BACKGROUND;
        s.background_color = cea708_color_convert(ps.background.color);
        s.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;
        if ps.background.opacity == Cea708Opacity::Flash {
            s.style_flags |= STYLE_BLINK_BACKGROUND;
        }
    }
    s.font_color = cea708_color_convert(ps.foreground.color);
    s.font_alpha = cea708_alpha_convert(ps.foreground.opacity);
    s.features |= STYLE_HAS_FONT_ALPHA | STYLE_HAS_FONT_COLOR;
    if ps.foreground.opacity == Cea708Opacity::Flash {
        s.style_flags |= STYLE_BLINK_FOREGROUND;
    }

    if ps.italics {
        s.style_flags |= STYLE_ITALIC;
    }
    if ps.underline {
        s.style_flags |= STYLE_UNDERLINE;
    }

    match ps.font {
        Cea708Font::Undefined | Cea708Font::Monospaced | Cea708Font::MonoSansSerif => {
            s.style_flags |= STYLE_MONOSPACED;
        }
        Cea708Font::Prop
        | Cea708Font::PropSansSerif
        | Cea708Font::Casual
        | Cea708Font::Cursive
        | Cea708Font::SmallCaps => {}
    }

    s.font_relsize = match ps.size {
        Cea708PenSize::Small => CEA708_FONTRELSIZE_SMALL as f32,
        Cea708PenSize::Large => CEA708_FONTRELSIZE_LARGE as f32,
        Cea708PenSize::Standard => CEA708_FONTRELSIZE_STANDARD as f32,
    };
}

fn cea708_chars_to_segment(
    row: &Cea708TextRow,
    start: u8,
    end: u8,
    newline: bool,
) -> Cea708TextSegment {
    let mut style = Cea708TextStyle::default();
    cea708_pen_style_to_segment(&row.styles[start as usize], &mut style);

    let mut bytes = Vec::with_capacity((end as usize - start as usize + 1) * 4 + usize::from(newline));
    for i in (start as usize)..=(end as usize) {
        for j in 0..4 {
            let b = row.characters[i * 4 + j];
            if b != 0 {
                bytes.push(b);
            } else if j == 0 {
                bytes.push(b' ');
            } else {
                break;
            }
        }
    }
    if newline {
        bytes.push(b'\n');
    }

    Cea708TextSegment {
        text: String::from_utf8_lossy(&bytes).into_owned(),
        style: Some(style),
    }
}

fn cea708_row_to_segments(row: &Cea708TextRow, add_newline: bool) -> Vec<Cea708TextSegment> {
    let mut segments = Vec::new();
    if row.firstcol > row.lastcol {
        return segments;
    }
    let mut start = row.firstcol;
    for i in row.firstcol..=row.lastcol {
        if i == row.lastcol || row.styles[i as usize] != row.styles[i as usize + 1] {
            segments.push(cea708_chars_to_segment(
                row,
                start,
                i,
                add_newline && (i == row.lastcol),
            ));
            start = i + 1;
        }
    }
    segments
}

fn cea708_spu_convert(
    w: &Cea708Window,
    fmt: &Cea708VideoFormat,
) -> Option<Cea708SubpictureRegion> {
    if !w.visible || w.active_row_count() == 0 {
        return None;
    }

    let mut region = Cea708SubpictureRegion::default();

    let (first, last) = if w.style.scroll_direction == Cea708Direction::Bt {
        let last = w.lastrow as usize;
        let first = if (w.lastrow as isize - w.row_count as isize) < (w.firstrow as isize) {
            w.firstrow as usize
        } else {
            (w.lastrow as usize)
                .saturating_sub(w.row_count as usize)
                .saturating_add(1)
        };
        (first, last)
    } else {
        let first = w.firstrow as usize;
        let last = if (w.firstrow as usize + w.row_count as usize) > (w.lastrow as usize) {
            w.lastrow as usize
        } else {
            (w.firstrow as usize + w.row_count as usize).saturating_sub(1)
        };
        (first, last)
    };

    if first <= last {
        for i in first..=last {
            if i < CEA708_WINDOW_MAX_ROWS {
                if let Some(row) = &w.rows[i] {
                    let mut segs = cea708_row_to_segments(row, i < w.lastrow as usize);
                    region.segments.append(&mut segs);
                }
            }
        }
    }

    if w.relative {
        region.origin.x = w.anchor_offset_h as f32 / 100.0;
        region.origin.y = match w.anchor_point {
            Cea708AnchorPoint::TopLeft
            | Cea708AnchorPoint::TopCenter
            | Cea708AnchorPoint::TopRight => w.anchor_offset_v as f32 / 100.0,
            Cea708AnchorPoint::BottomLeft
            | Cea708AnchorPoint::BottomCenter
            | Cea708AnchorPoint::BottomRight => 1.0 - (w.anchor_offset_v as f32 / 100.0),
            Cea708AnchorPoint::CenterLeft
            | Cea708AnchorPoint::CenterCenter
            | Cea708AnchorPoint::CenterRight => {
                let center_offset = w.anchor_offset_v as f32 / 100.0;
                CEA708_CENTER_ANCHOR_START + (center_offset * CEA708_CENTER_ANCHOR_RANGE)
            }
        };
    } else {
        let grid_cols = if fmt.visible_width > 0 && fmt.visible_height > 0 {
            let dar_num = fmt.visible_width as u64 * fmt.sar_num as u64;
            let dar_den = fmt.visible_height as u64 * fmt.sar_den as u64;
            if dar_num * 3 < dar_den * 5 {
                CEA708_SCREEN_COLS_43
            } else {
                region.flags |= UPDT_REGION_USES_16_9_GRID;
                CEA708_SCREEN_COLS_169
            }
        } else {
            region.flags |= UPDT_REGION_USES_16_9_GRID;
            CEA708_SCREEN_COLS_169
        };
        region.origin.x = w.anchor_offset_h as f32 / grid_cols as f32;
        region.origin.y = w.anchor_offset_v as f32 / CEA708_SCREEN_ROWS as f32;
    }

    region.flags |=
        UPDT_REGION_ORIGIN_X_IS_RATIO | UPDT_REGION_ORIGIN_Y_IS_RATIO | UPDT_REGION_USES_GRID_COORDINATES;
    region.absolute = false;
    region.in_window = false;

    if w.firstrow <= w.lastrow {
        region.origin.y += (w.firstrow as f32) * (CEA708_ROW_HEIGHT_STANDARD as f32);
    }

    region.align = match w.anchor_point {
        Cea708AnchorPoint::TopLeft => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
        Cea708AnchorPoint::TopCenter => SUBPICTURE_ALIGN_TOP,
        Cea708AnchorPoint::TopRight => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
        Cea708AnchorPoint::CenterLeft => SUBPICTURE_ALIGN_LEFT,
        Cea708AnchorPoint::CenterCenter => 0,
        Cea708AnchorPoint::CenterRight => SUBPICTURE_ALIGN_RIGHT,
        Cea708AnchorPoint::BottomLeft => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
        Cea708AnchorPoint::BottomCenter => SUBPICTURE_ALIGN_BOTTOM,
        Cea708AnchorPoint::BottomRight => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
    };
    region.inner_align = SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT;

    Some(region)
}

const G2_G3_CODE_TO_UTF8: &[(u8, [u8; 4])] = &[
    // G2
    (0x20, [0x20, 0, 0, 0]),             // transparent space
    (0x21, [0x20, 0, 0, 0]),             // non breaking transparent space
    (0x25, [0xe2, 0x80, 0xa6, 0]),       // HORIZONTAL ELLIPSIS
    (0x2a, [0xc5, 0xa0, 0, 0]),          // LATIN CAPITAL LETTER S WITH CARON
    (0x2c, [0xc5, 0x92, 0, 0]),          // LATIN CAPITAL LIGATURE OE
    (0x30, [0xe2, 0x96, 0x88, 0]),       // FULL BLOCK
    (0x31, [0xe2, 0x80, 0x98, 0]),       // LEFT SINGLE QUOTATION MARK
    (0x32, [0xe2, 0x80, 0x99, 0]),       // RIGHT SINGLE QUOTATION MARK
    (0x33, [0xe2, 0x80, 0x9c, 0]),       // LEFT DOUBLE QUOTATION MARK
    (0x34, [0xe2, 0x80, 0x9d, 0]),       // RIGHT DOUBLE QUOTATION MARK
    (0x35, [0xe2, 0x80, 0xa2, 0]),       // BULLET
    (0x39, [0xe2, 0x84, 0xa2, 0]),       // Trademark symbol (TM)
    (0x3a, [0xc5, 0xa1, 0, 0]),          // LATIN SMALL LETTER S WITH CARON
    (0x3c, [0xc5, 0x93, 0, 0]),          // LATIN SMALL LIGATURE OE
    (0x3d, [0xe2, 0x84, 0xa0, 0]),       // SERVICE MARK
    (0x3f, [0xc5, 0xb8, 0, 0]),          // LATIN CAPITAL LETTER Y WITH DIAERESIS
    (0x76, [0xe2, 0x85, 0x9b, 0]),       // VULGAR FRACTION ONE EIGHTH
    (0x77, [0xe2, 0x85, 0x9c, 0]),       // VULGAR FRACTION THREE EIGHTHS
    (0x78, [0xe2, 0x85, 0x9d, 0]),       // VULGAR FRACTION FIVE EIGHTHS
    (0x79, [0xe2, 0x85, 0x9e, 0]),       // VULGAR FRACTION SEVEN EIGHTHS
    (0x7a, [0xe2, 0x94, 0x82, 0]),       // BOX DRAWINGS LIGHT VERTICAL
    (0x7b, [0xe2, 0x94, 0x90, 0]),       // BOX DRAWINGS LIGHT DOWN AND LEFT
    (0x7c, [0xe2, 0x94, 0x94, 0]),       // BOX DRAWINGS LIGHT UP AND RIGHT
    (0x7d, [0xe2, 0x94, 0x80, 0]),       // BOX DRAWINGS LIGHT HORIZONTAL
    (0x7e, [0xe2, 0x94, 0x98, 0]),       // BOX DRAWINGS LIGHT UP AND LEFT
    (0x7f, [0xe2, 0x94, 0x8c, 0]),       // BOX DRAWINGS LIGHT DOWN AND RIGHT
    // G3
    (0xa0, [0xf0, 0x9f, 0x85, 0xb2]),    // CC (NEGATIVE SQUARED LATIN CAPITAL LETTER C)
];

/// CEA-708 DTVCC service decoder (`cea708_t`).
pub struct Cea708Decoder {
    pub windows: [Cea708Window; CEA708_WINDOWS_COUNT],
    pub input_buffer: Cea708InputBuffer,
    pub current_window: usize,
    pub suspended_deadline: VlcTick,
    pub clock: VlcTick,
    pub text_waiting: bool,
    pub video_fmt: Cea708VideoFormat,
    output_queue: Vec<Cea708Subpicture>,
}

impl Default for Cea708Decoder {
    fn default() -> Self {
        Self::new(Cea708VideoFormat::default())
    }
}

impl Cea708Decoder {
    /// Creates a new CEA-708 service decoder (`CEA708_Decoder_New`).
    pub fn new(video_fmt: Cea708VideoFormat) -> Self {
        Self {
            windows: std::array::from_fn(|_| Cea708Window::new()),
            input_buffer: Cea708InputBuffer::new(),
            current_window: 0,
            suspended_deadline: VLC_TICK_INVALID,
            clock: 0,
            text_waiting: false,
            video_fmt,
            output_queue: Vec::new(),
        }
    }

    fn init_state(&mut self) {
        self.input_buffer.init();
        for w in &mut self.windows {
            w.init();
        }
        self.current_window = 0;
        self.suspended_deadline = VLC_TICK_INVALID;
        self.text_waiting = false;
        self.clock = 0;
    }

    fn reset(&mut self) {
        for w in &mut self.windows {
            w.reset();
        }
        self.init_state();
    }

    /// Flushes decoder state (`CEA708_Decoder_Flush`).
    pub fn flush(&mut self) {
        self.reset();
    }

    /// Drains all subpictures emitted during decoding.
    pub fn drain_subpictures(&mut self) -> Vec<Cea708Subpicture> {
        std::mem::take(&mut self.output_queue)
    }

    /// Builds a subpicture from the currently defined & visible windows (`CEA708_BuildSubtitle`).
    pub fn build_subtitle(&self) -> Cea708Subpicture {
        let mut regions = Vec::new();
        for w in &self.windows {
            if w.defined && w.visible && w.active_row_count() > 0 {
                if let Some(region) = cea708_spu_convert(w, &self.video_fmt) {
                    regions.push(region);
                }
            }
        }
        Cea708Subpicture {
            regions,
            margin_ratio: CEA708_SCREEN_SAFE_MARGIN_RATIO as f32,
            start: self.clock,
            stop: self.clock + vlc_tick_from_sec(10),
            ephemer: true,
            subtitle: true,
        }
    }

    fn emit_output(&mut self) {
        let spu = self.build_subtitle();
        self.output_queue.push(spu);
    }

    fn require_args_and_pop(&mut self, n: u8) -> bool {
        if self.input_buffer.size() < n + 1 {
            false
        } else {
            let _ = self.input_buffer.get();
            true
        }
    }

    fn pop_args(&mut self, n: u8) {
        for _ in 0..n {
            let _ = self.input_buffer.get();
        }
    }

    fn decode_c0(&mut self, code: u8) -> u32 {
        let mut ret = CEA708_STATUS_OK;
        match code {
            CEA708_C0_NUL => {
                let _ = self.input_buffer.get();
            }
            CEA708_C0_ETX => {
                let _ = self.input_buffer.get();
                if self.text_waiting {
                    ret |= CEA708_STATUS_OUTPUT;
                    self.text_waiting = false;
                }
            }
            CEA708_C0_BS => {
                let _ = self.input_buffer.get();
                let cw = &mut self.windows[self.current_window];
                if cw.defined {
                    cw.backward();
                    self.text_waiting = true;
                }
            }
            CEA708_C0_FF => {
                let _ = self.input_buffer.get();
                let cw = &mut self.windows[self.current_window];
                if cw.defined {
                    cw.clear_text();
                    cw.col = 0;
                    cw.row = 0;
                    self.text_waiting = true;
                }
            }
            CEA708_C0_CR => {
                let _ = self.input_buffer.get();
                let cw = &mut self.windows[self.current_window];
                if cw.defined && (cw.style.print_direction as u8) <= (Cea708Direction::Rtl as u8) {
                    cw.carriage_return();
                    if cw.visible {
                        ret |= CEA708_STATUS_OUTPUT;
                    }
                }
            }
            CEA708_C0_HCR => {
                let _ = self.input_buffer.get();
                let cw = &mut self.windows[self.current_window];
                if cw.defined && (cw.style.print_direction as u8) > (Cea708Direction::Rtl as u8) {
                    cw.carriage_return();
                    if cw.visible {
                        ret |= CEA708_STATUS_OUTPUT;
                    }
                }
            }
            CEA708_C0_EXT1 => {
                if self.input_buffer.size() >= 2 {
                    let v = self.input_buffer.peek(1);
                    if v < 0x20 {
                        // C2 extended code set
                        let args = if v > 0x17 {
                            3
                        } else if v > 0x0f {
                            2
                        } else if v > 0x07 {
                            1
                        } else {
                            0
                        };
                        if self.input_buffer.size() < 2 + args {
                            return CEA708_STATUS_STARVING;
                        }
                        let _ = self.input_buffer.get();
                        self.pop_args(1 + args);
                    } else if v > 0x7f && v < 0xa0 {
                        // C3 extended code set
                        let args = if v > 0x87 { 5 } else { 4 };
                        if self.input_buffer.size() < 2 + args {
                            return CEA708_STATUS_STARVING;
                        }
                        let _ = self.input_buffer.get();
                        self.pop_args(1 + args);
                    } else {
                        let _ = self.input_buffer.get();
                        let ext_code = self.input_buffer.get();
                        if self.windows[self.current_window].defined {
                            ret |= self.decode_g2_g3(ext_code);
                        }
                    }
                } else {
                    return CEA708_STATUS_STARVING;
                }
            }
            CEA708_C0_P16 => {
                if !self.require_args_and_pop(2) {
                    return CEA708_STATUS_STARVING;
                }
                let hi = self.input_buffer.get() as u16;
                let lo = self.input_buffer.get() as u16;
                let ucs2 = (hi << 8) | lo;
                ret |= self.decode_p16(ucs2);
            }
            _ => {
                let _ = self.input_buffer.get();
            }
        }
        ret
    }

    fn decode_g0(&mut self, code: u8) -> u32 {
        let _ = self.input_buffer.get();
        let mut ret = CEA708_STATUS_OK;

        if !self.windows[self.current_window].defined {
            return ret;
        }

        let utf8 = if code == 0x7F {
            // Music note (U+266A)
            [0xe2, 0x99, 0xaa, 0x00]
        } else {
            [code, 0x00, 0x00, 0x00]
        };

        self.windows[self.current_window].write(utf8);

        if code == 0x20 && self.text_waiting && self.windows[self.current_window].breaks_space() {
            ret |= CEA708_STATUS_OUTPUT;
        }

        self.text_waiting |= self.windows[self.current_window].visible;
        ret
    }

    fn decode_c1(&mut self, code: u8) -> u32 {
        let mut ret = CEA708_STATUS_OK;

        if self.text_waiting {
            ret |= CEA708_STATUS_OUTPUT;
            self.text_waiting = false;
        }

        match code {
            CEA708_C1_CLW => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let mut v = self.input_buffer.get();
                let mut i = 0usize;
                while v != 0 {
                    if (v & 1) != 0 {
                        if self.windows[i].defined && self.windows[i].visible {
                            ret |= CEA708_STATUS_OUTPUT;
                        }
                        self.windows[i].clear_text();
                    }
                    v >>= 1;
                    i += 1;
                }
            }
            CEA708_C1_DSW => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let mut v = self.input_buffer.get();
                let mut i = 0usize;
                while v != 0 {
                    if (v & 1) != 0 && self.windows[i].defined {
                        if !self.windows[i].visible {
                            ret |= CEA708_STATUS_OUTPUT;
                        }
                        self.windows[i].visible = true;
                    }
                    v >>= 1;
                    i += 1;
                }
            }
            CEA708_C1_HDW => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let mut v = self.input_buffer.get();
                let mut i = 0usize;
                while v != 0 {
                    if (v & 1) != 0 && self.windows[i].defined {
                        if self.windows[i].visible {
                            ret |= CEA708_STATUS_OUTPUT;
                        }
                        self.windows[i].visible = false;
                    }
                    v >>= 1;
                    i += 1;
                }
            }
            CEA708_C1_TGW => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let mut v = self.input_buffer.get();
                let mut i = 0usize;
                while v != 0 {
                    if (v & 1) != 0 && self.windows[i].defined {
                        ret |= CEA708_STATUS_OUTPUT;
                        self.windows[i].visible = !self.windows[i].visible;
                    }
                    v >>= 1;
                    i += 1;
                }
            }
            CEA708_C1_DLW => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let mut v = self.input_buffer.get();
                let mut i = 0usize;
                while v != 0 {
                    if (v & 1) != 0 && self.windows[i].defined {
                        if self.windows[i].visible {
                            ret |= CEA708_STATUS_OUTPUT;
                        }
                        self.windows[i].reset();
                    }
                    v >>= 1;
                    i += 1;
                }
            }
            CEA708_C1_DLY => {
                if !self.require_args_and_pop(1) {
                    return CEA708_STATUS_STARVING;
                }
                let delay_ds = self.input_buffer.get() as i64;
                self.suspended_deadline = self.clock + vlc_tick_from_ms(delay_ds * 100);
            }
            CEA708_C1_DLC => {
                let _ = self.input_buffer.get();
                self.suspended_deadline = VLC_TICK_INVALID;
            }
            CEA708_C1_RST => {
                let _ = self.input_buffer.get();
                ret |= CEA708_STATUS_OUTPUT;
            }
            CEA708_C1_SPA => {
                if !self.require_args_and_pop(2) {
                    return CEA708_STATUS_STARVING;
                }
                if !self.windows[self.current_window].defined {
                    self.pop_args(2);
                    return ret;
                }
                let v1 = self.input_buffer.get();
                let v2 = self.input_buffer.get();
                let pen = &mut self.windows[self.current_window].pen;
                pen.text_tag = Cea708TextTag::from_u8(v1 >> 4);
                pen.offset = Cea708PenOffset::from_u8((v1 >> 2) & 0x03);
                pen.size = Cea708PenSize::from_u8(v1 & 0x03);
                pen.italics = (v2 & 0x80) != 0;
                pen.underline = (v2 & 0x40) != 0;
                pen.edge_type = Cea708Edge::from_u8((v2 >> 3) & 0x07);
                pen.font = Cea708Font::from_u8(v2 & 0x07);
            }
            CEA708_C1_SPC => {
                if !self.require_args_and_pop(3) {
                    return CEA708_STATUS_STARVING;
                }
                if !self.windows[self.current_window].defined {
                    self.pop_args(3);
                    return ret;
                }
                let v1 = self.input_buffer.get();
                let v2 = self.input_buffer.get();
                let v3 = self.input_buffer.get();
                let pen = &mut self.windows[self.current_window].pen;
                pen.foreground.opacity = Cea708Opacity::from_u8(v1 >> 6);
                pen.foreground.color = v1 & 0x3F;
                pen.background.opacity = Cea708Opacity::from_u8(v2 >> 6);
                pen.background.color = v2 & 0x3F;
                pen.edge_color = v3 & 0x3F;
            }
            CEA708_C1_SPL => {
                if !self.require_args_and_pop(2) {
                    return CEA708_STATUS_STARVING;
                }
                if !self.windows[self.current_window].defined {
                    self.pop_args(2);
                    return ret;
                }
                let v1 = self.input_buffer.get();
                let v2 = self.input_buffer.get();
                let cw = &mut self.windows[self.current_window];
                cw.row = (v1 & 0x0F) % (CEA708_WINDOW_MAX_ROWS as u8);
                cw.col = (v2 & 0x3F) % (CEA708_WINDOW_MAX_COLS as u8);
            }
            CEA708_C1_SWA => {
                if !self.require_args_and_pop(4) {
                    return CEA708_STATUS_STARVING;
                }
                if !self.windows[self.current_window].defined {
                    self.pop_args(4);
                    return ret;
                }
                let v1 = self.input_buffer.get();
                let v2 = self.input_buffer.get();
                let v3 = self.input_buffer.get();
                let v4 = self.input_buffer.get();
                let style = &mut self.windows[self.current_window].style;
                style.fill_opacity = Cea708Opacity::from_u8(v1 >> 6);
                style.fill_color = v1 & 0x3F;
                style.border_color = v2 & 0x3F;
                let border_bits = (v2 >> 6) | ((v3 & 0x80) >> 5);
                style.border_type = Cea708Edge::from_u8(border_bits);
                style.word_wrap = (v3 & 0x40) != 0;
                style.print_direction = Cea708Direction::from_u8((v3 >> 4) & 0x03);
                style.scroll_direction = Cea708Direction::from_u8((v3 >> 2) & 0x03);
                style.justify = Cea708Justify::from_u8(v3 & 0x03);
                style.effect_speed = v4 >> 4;
                style.effect_direction = Cea708Direction::from_u8((v4 >> 2) & 0x03);
                style.display_effect = Cea708DisplayEffect::from_u8(v4 & 0x03);
            }
            code if (CEA708_C1_CW0..=CEA708_C1_CW7).contains(&code) => {
                let _ = self.input_buffer.get();
                let idx = (code - CEA708_C1_CW0) as usize;
                if self.windows[idx].defined {
                    self.current_window = idx;
                }
            }
            code if (CEA708_C1_DF0..=CEA708_C1_DF7).contains(&code) => {
                if !self.require_args_and_pop(6) {
                    return CEA708_STATUS_STARVING;
                }
                let idx = (code - CEA708_C1_DF0) as usize;
                self.current_window = idx;

                let v1 = self.input_buffer.get();
                let v2 = self.input_buffer.get();
                let v3 = self.input_buffer.get();
                let v4 = self.input_buffer.get();
                let v5 = self.input_buffer.get();
                let v6 = self.input_buffer.get();

                let cw = &mut self.windows[idx];
                let new_visible = (v1 & 0x20) != 0;
                if cw.defined && cw.visible != new_visible {
                    ret |= CEA708_STATUS_OUTPUT;
                }
                cw.visible = new_visible;
                cw.row_lock = (v1 & 0x10) != 0;
                cw.column_lock = (v1 & 0x08) != 0;
                cw.priority = v1 & 0x07;

                cw.relative = (v2 & 0x80) != 0;
                cw.anchor_offset_v = v2 & 0x7F;
                cw.anchor_offset_h = v3;
                cw.anchor_point = Cea708AnchorPoint::from_u8(v4 >> 4);
                cw.row_count = (v4 & 0x0F) + 1;
                cw.col_count = v5 & 0x3F;

                let w_style_id = ((v6 >> 3) & 0x07) as usize;
                if w_style_id > 0 && w_style_id <= CEA708_PREDEFINED_STYLES {
                    cw.style = CEA708_DEFAULT_WINDOW_STYLES[w_style_id - 1];
                } else if !cw.defined {
                    cw.style = CEA708_DEFAULT_WINDOW_STYLES[0];
                }

                let p_style_id = (v6 & 0x07) as usize;
                if p_style_id > 0 && p_style_id <= CEA708_PREDEFINED_STYLES {
                    cw.pen = CEA708_DEFAULT_PEN_STYLES[p_style_id - 1];
                } else if !cw.defined {
                    cw.pen = CEA708_DEFAULT_PEN_STYLES[0];
                }

                cw.defined = true;
            }
            _ => {
                let _ = self.input_buffer.get();
            }
        }

        ret
    }

    fn decode_g1(&mut self, code: u8) -> u32 {
        let _ = self.input_buffer.get();
        if !self.windows[self.current_window].defined {
            return CEA708_STATUS_OK;
        }

        let utf8 = [
            0xc0 | ((code & 0xc0) >> 6),
            0x80 | (code & 0x3f),
            0,
            0,
        ];
        self.windows[self.current_window].write(utf8);
        self.text_waiting |= self.windows[self.current_window].visible;
        CEA708_STATUS_OK
    }

    fn decode_g2_g3(&mut self, code: u8) -> u32 {
        if !self.windows[self.current_window].defined {
            return CEA708_STATUS_OK;
        }

        let mut out = [b'?', 0, 0, 0];
        for &(c, utf8) in G2_G3_CODE_TO_UTF8 {
            if c == code {
                out = utf8;
                if out[0] < 0xf0 {
                    if out[0] < 0x80 {
                        out[1] = 0;
                    } else if out[0] < 0xe0 {
                        out[2] = 0;
                    } else {
                        out[3] = 0;
                    }
                }
                break;
            }
        }

        self.windows[self.current_window].write(out);
        self.text_waiting |= self.windows[self.current_window].visible;
        CEA708_STATUS_OK
    }

    fn decode_p16(&mut self, ucs2: u16) -> u32 {
        if !self.windows[self.current_window].defined {
            return CEA708_STATUS_OK;
        }

        let mut out = [b'?', 0, 0, 0];
        if ucs2 <= 0x7F {
            out[0] = ucs2 as u8;
        } else if ucs2 <= 0x7FF {
            out[0] = 0xC0 | ((ucs2 >> 6) as u8);
            out[1] = 0x80 | ((ucs2 & 0x3F) as u8);
        } else {
            out[0] = 0xE0 | ((ucs2 >> 12) as u8);
            out[1] = 0x80 | (((ucs2 >> 6) & 0x3F) as u8);
            out[2] = 0x80 | ((ucs2 & 0x3F) as u8);
        }

        self.windows[self.current_window].write(out);
        self.text_waiting |= self.windows[self.current_window].visible;
        CEA708_STATUS_OK
    }

    fn decode_service_buffer(&mut self) {
        loop {
            let input_len = self.input_buffer.size();
            if input_len == 0 {
                break;
            }

            let c = self.input_buffer.peek(0);
            let ret = if c < 0x20 {
                self.decode_c0(c)
            } else if c <= 0x7F {
                self.decode_g0(c)
            } else if c <= 0x9F {
                self.decode_c1(c)
            } else {
                self.decode_g1(c)
            };

            if (ret & CEA708_STATUS_OUTPUT) != 0 {
                self.emit_output();
            }

            if (ret & CEA708_STATUS_STARVING) != 0 {
                break;
            }

            let consumed = input_len.saturating_sub(self.input_buffer.size());
            if consumed > 0 {
                self.clock += vlc_tick_from_samples(1, 9600) * (consumed as i64);
            }
        }
    }

    /// Pushes service block bytes into the decoder (`CEA708_Decoder_Push`).
    pub fn push(&mut self, time: VlcTick, data: &[u8]) {
        self.clock = time;

        let mut i = 0usize;
        while i < data.len() {
            let remain = self.input_buffer.remain() as usize;
            let push_len = if (data.len() - i) < remain {
                data.len() - i
            } else {
                self.suspended_deadline = VLC_TICK_INVALID;
                remain
            };

            for &byte in &data[i..i + push_len] {
                self.input_buffer.add(byte);
            }

            if self.suspended_deadline != VLC_TICK_INVALID {
                if self.suspended_deadline > self.clock {
                    if push_len > 0 {
                        self.clock += vlc_tick_from_samples(1, 1200) * (push_len as i64);
                    }
                    i += push_len;
                    continue;
                }
                self.suspended_deadline = VLC_TICK_INVALID;
            }

            let before_size = self.input_buffer.size();
            self.decode_service_buffer();

            if push_len == 0 && self.input_buffer.size() == before_size {
                break;
            }

            i += push_len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn color_and_alpha_conversions() {
        assert_eq!(cea708_color_convert(0x00), 0x000000);
        assert_eq!(cea708_color_convert(0x3F), 0xFFFFFF);
        assert_eq!(cea708_color_convert(0x2A), 0xF0F0F0);
        assert_eq!(cea708_color_convert(0x15), 0x3F3F3F);
        assert_eq!(cea708_alpha_convert(Cea708Opacity::Solid), 0xFF);
        assert_eq!(cea708_alpha_convert(Cea708Opacity::Flash), 0xFF);
        assert_eq!(cea708_alpha_convert(Cea708Opacity::Translucent), 0x7F);
        assert_eq!(cea708_alpha_convert(Cea708Opacity::Transparent), 0x00);
    }

    #[test]
    fn demuxer_assembles_dtvcc_service_block() {
        let received: Arc<Mutex<Vec<(u8, VlcTick, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = Arc::clone(&received);
        let mut demux = Cea708Demux::new(move |sid, start, data| {
            rec_clone.lock().unwrap().push((sid, start, data.to_vec()));
        });

        // Header packet: cc_type=3 (0x03), seq=0, pktsize_code=2 => pktsize = 2*2 - 1 = 3 bytes
        // Byte 0 of DTVCC packet = service header: sid=1 (0x20) | block_size=2 (0x02) = 0x22
        demux.push(1_000_000, [0x03, 0x02, 0x22]);
        // Continuation packet: cc_type=2 (0x02), 2 bytes payload: 'H', 'i'
        demux.push(1_033_333, [0x02, b'H', b'i']);

        let blocks = received.lock().unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].0, 1);
        assert_eq!(blocks[0].1, 1_000_000);
        assert_eq!(blocks[0].2, b"Hi");
    }

    #[test]
    fn decoder_define_window_write_and_output() {
        let mut dec = Cea708Decoder::new(Cea708VideoFormat {
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 1,
            sar_den: 1,
        });

        // DF0 (0x98): visible=1 (0x20), relative=1 (0x80) v=80, h=50, anchor=BottomCenter(7<<4)|rows=1(0), cols=32, styles=1,1
        // Text: "Hi" + music note (0x7F) + ETX (0x03)
        let stream = [
            CEA708_C1_DF0,
            0x20,
            0x80 | 80,
            50,
            (7 << 4) | 1,
            32,
            (1 << 3) | 1,
            b'H',
            b'i',
            0x7F,
            CEA708_C0_ETX,
        ];

        dec.push(VLC_TICK_0 + 500_000, &stream);
        let spus = dec.drain_subpictures();
        assert_eq!(spus.len(), 1);
        assert_eq!(spus[0].regions.len(), 1);
        assert_eq!(spus[0].regions[0].segments.len(), 1);
        assert_eq!(spus[0].regions[0].segments[0].text, "Hi\u{266A}");
        assert_eq!(
            spus[0].regions[0].align,
            SUBPICTURE_ALIGN_BOTTOM
        );
        assert!((spus[0].regions[0].origin.x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn decoder_ext1_g2_and_p16_and_scroll() {
        let mut dec = Cea708Decoder::default();
        let stream = [
            CEA708_C1_DF0,
            0x20, // visible
            50,
            10,
            0x00, // row_count = 1
            20,
            (1 << 3) | 1,
            CEA708_C0_EXT1,
            0x25, // HORIZONTAL ELLIPSIS (…)
            CEA708_C0_P16,
            0x00,
            0x41, // 'A'
            CEA708_C0_CR,
            b'B',
            CEA708_C0_ETX,
        ];

        dec.push(VLC_TICK_0, &stream);
        let spus = dec.drain_subpictures();
        assert!(!spus.is_empty());
        let last = spus.last().unwrap();
        assert_eq!(last.regions.len(), 1);
        // After CR with row_count=1 and BT scroll, row 0 was truncated or shifted to 'B'
        assert_eq!(last.regions[0].segments[0].text, "B");
    }

    #[test]
    fn decoder_pen_style_g1_and_delay_pause() {
        let mut dec = Cea708Decoder::default();
        // Define window 0, set SPA (italic+underline, small), SPC, write G1 0xE9 ('é'), then DLY 5 (500ms)
        let part1 = [
            CEA708_C1_DF0,
            0x20,
            10,
            10,
            0x01, // 2 rows
            20,
            (1 << 3) | 1,
            CEA708_C1_SPA,
            0x00,       // small pen (size=0)
            0xC0 | 0x02, // italic (0x80) | underline (0x40) | font=Prop (2)
            CEA708_C1_SPC,
            0x3F, // solid white fg
            0xC0, // transparent bg
            0x00,
            0xE9, // G1 'é' (U+00E9)
            CEA708_C1_DLY,
            5, // 500 ms delay
        ];
        dec.push(1_000_000, &part1);
        let spus1 = dec.drain_subpictures();
        // C1_DLY triggers output of pending text "é"
        assert_eq!(spus1.len(), 1);
        let seg = &spus1[0].regions[0].segments[0];
        assert_eq!(seg.text, "\u{00E9}");
        let st = seg.style.as_ref().unwrap();
        assert_ne!(st.style_flags & STYLE_ITALIC, 0);
        assert_ne!(st.style_flags & STYLE_UNDERLINE, 0);
        assert_eq!(st.font_color, 0xFFFFFF);

        // Push 'X' before deadline expires -> paused, no output yet
        dec.push(1_100_000, &[b'X', CEA708_C0_ETX]);
        assert!(dec.drain_subpictures().is_empty());

        // Push after deadline expires -> buffered 'X' + ETX decodes and outputs
        dec.push(2_000_000, &[CEA708_C0_NUL]);
        let spus2 = dec.drain_subpictures();
        assert_eq!(spus2.len(), 1);
        assert_eq!(spus2[0].regions[0].segments[0].text, "\u{00E9}X");
    }
}
