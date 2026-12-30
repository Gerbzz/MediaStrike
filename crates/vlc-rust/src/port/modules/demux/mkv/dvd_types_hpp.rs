//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/dvd_types.hpp`.
//!
//! Matroska demuxer DVD navigation / PCI data structures (originally derived from
//! `libdvdnav` / `libdvdread`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mkv/dvd_types.hpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Size of a DVD VM command in bytes (`COMMAND_DATA_SIZE`).
pub const COMMAND_DATA_SIZE: usize = 8;

/// Minimum raw byte size of a DVD PCI packet buffer (`PCI_RAW_SIZE`).
pub const PCI_RAW_SIZE: usize = 1051;

/// Packed payload size of the parsed PCI fields + 189 trailing reserved bytes.
pub const PCI_PACKED_SIZE: usize = 979;

/// Number of non-seamless angle destination addresses in `nsml_agli_t`.
pub const NSML_AGL_COUNT: usize = 9;

/// Number of button color entries in `btn_colit_t`.
pub const BTN_COLI_COUNT: usize = 3;

/// Maximum number of highlight buttons in `hli_t`.
pub const HLI_BTN_COUNT: usize = 36;

/// DVD 90 kHz presentation time clock frequency.
pub const DVD_PTM_CLOCK_FREQ: i64 = 90_000;

/// Highlight status (`hl_gi_t::hli_ss` low 2 bits).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HliStatus {
    /// `0`: no buttons.
    None = 0,
    /// `1`: different from previous highlight info.
    Different = 1,
    /// `2`: equal to previous highlight info.
    Equal = 2,
    /// `3`: equal except for button commands.
    EqualExceptCmds = 3,
}

impl HliStatus {
    /// Decodes the low 2 bits of `hl_gi_t::hli_ss`.
    pub const fn from_hli_ss(hli_ss: u16) -> Self {
        match hli_ss & 0x03 {
            0 => Self::None,
            1 => Self::Different,
            2 => Self::Equal,
            _ => Self::EqualExceptCmds,
        }
    }
}

/// Display type bits for `hl_gi_t::btngr{1,2,3}_dsp_ty`.
pub const BTN_DSP_WIDE: u8 = 0b001;
pub const BTN_DSP_LETTERBOX: u8 = 0b010;
pub const BTN_DSP_PAN_SCAN: u8 = 0b100;

/// DVD Time Information (`dvd_time_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct dvd_time_t {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// The two high bits are the frame rate; low 6 bits are BCD frame count.
    pub frame_u: u8,
}

pub type DvdTime = dvd_time_t;

impl dvd_time_t {
    /// Constructs a `dvd_time_t` from 4 raw bytes `[hour, minute, second, frame_u]`.
    pub const fn from_bytes(bytes: [u8; 4]) -> Self {
        Self {
            hour: bytes[0],
            minute: bytes[1],
            second: bytes[2],
            frame_u: bytes[3],
        }
    }

    /// Serializes to 4 raw bytes `[hour, minute, second, frame_u]`.
    pub const fn to_bytes(self) -> [u8; 4] {
        [self.hour, self.minute, self.second, self.frame_u]
    }

    /// Returns the 2-bit frame rate code (`(frame_u >> 6) & 0x03`).
    pub const fn frame_rate_bits(self) -> u8 {
        (self.frame_u >> 6) & 0x03
    }

    /// Returns the frame rate in frames per second (`0b01` = 25.0, `0b11` = 29.97).
    pub fn frame_rate_fps(self) -> Option<f64> {
        match self.frame_rate_bits() {
            0b01 => Some(25.0),
            0b11 => Some(30_000.0 / 1001.0),
            _ => None,
        }
    }

    /// Converts BCD-encoded DVD elapsed time to a `VlcTick`.
    pub fn to_vlc_tick(self) -> VlcResult<VlcTick> {
        let h = decode_bcd(self.hour)?;
        let m = decode_bcd(self.minute)?;
        let s = decode_bcd(self.second)?;
        let f = decode_bcd(self.frame_u & 0x3F)?;

        if m >= 60 || s >= 60 {
            return Err(VlcError::InvalidArg("DVD time minute/second out of range".into()));
        }

        let frame_ticks = match self.frame_rate_bits() {
            0b01 => {
                if f >= 25 {
                    return Err(VlcError::InvalidArg("DVD 25fps frame out of range".into()));
                }
                (f as i64 * CLOCK_FREQ) / 25
            }
            0b11 => {
                if f >= 30 {
                    return Err(VlcError::InvalidArg("DVD 29.97fps frame out of range".into()));
                }
                (f as i64 * CLOCK_FREQ * 1001) / 30_000
            }
            _ => {
                return Err(VlcError::InvalidArg("invalid DVD frame rate code".into()));
            }
        };

        let total_secs = (h as i64) * 3600 + (m as i64) * 60 + (s as i64);
        Ok(vlc_tick_from_sec(total_secs).saturating_add(frame_ticks))
    }
}

/// User Operations (`user_ops_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct user_ops_t {
    pub zero: u8,                           /* 25-31 */
    pub video_pres_mode_change: u8,         /* 24 */
    pub karaoke_audio_pres_mode_change: u8, /* 23 */
    pub angle_change: u8,                   /* 22 */
    pub subpic_stream_change: u8,           /* 21 */
    pub audio_stream_change: u8,            /* 20 */
    pub pause_on: u8,                       /* 19 */
    pub still_off: u8,                      /* 18 */
    pub button_select_or_activate: u8,      /* 17 */
    pub resume: u8,                         /* 16 */
    pub chapter_menu_call: u8,              /* 15 */
    pub angle_menu_call: u8,                /* 14 */
    pub audio_menu_call: u8,                /* 13 */
    pub subpic_menu_call: u8,               /* 12 */
    pub root_menu_call: u8,                 /* 11 */
    pub title_menu_call: u8,                /* 10 */
    pub backward_scan: u8,                  /* 9 */
    pub forward_scan: u8,                   /* 8 */
    pub next_pg_search: u8,                 /* 7 */
    pub prev_or_top_pg_search: u8,          /* 6 */
    pub time_or_chapter_search: u8,         /* 5 */
    pub go_up: u8,                          /* 4 */
    pub stop: u8,                           /* 3 */
    pub title_play: u8,                     /* 2 */
    pub chapter_search_or_play: u8,         /* 1 */
    pub title_or_time_play: u8,             /* 0 */
}

pub type UserOps = user_ops_t;

impl user_ops_t {
    /// Decodes a 32-bit big-endian UOP bitmask (`31..=0`, MSB to LSB).
    pub const fn from_u32(raw: u32) -> Self {
        Self {
            zero: ((raw >> 25) & 0x7F) as u8,
            video_pres_mode_change: ((raw >> 24) & 1) as u8,
            karaoke_audio_pres_mode_change: ((raw >> 23) & 1) as u8,
            angle_change: ((raw >> 22) & 1) as u8,
            subpic_stream_change: ((raw >> 21) & 1) as u8,
            audio_stream_change: ((raw >> 20) & 1) as u8,
            pause_on: ((raw >> 19) & 1) as u8,
            still_off: ((raw >> 18) & 1) as u8,
            button_select_or_activate: ((raw >> 17) & 1) as u8,
            resume: ((raw >> 16) & 1) as u8,
            chapter_menu_call: ((raw >> 15) & 1) as u8,
            angle_menu_call: ((raw >> 14) & 1) as u8,
            audio_menu_call: ((raw >> 13) & 1) as u8,
            subpic_menu_call: ((raw >> 12) & 1) as u8,
            root_menu_call: ((raw >> 11) & 1) as u8,
            title_menu_call: ((raw >> 10) & 1) as u8,
            backward_scan: ((raw >> 9) & 1) as u8,
            forward_scan: ((raw >> 8) & 1) as u8,
            next_pg_search: ((raw >> 7) & 1) as u8,
            prev_or_top_pg_search: ((raw >> 6) & 1) as u8,
            time_or_chapter_search: ((raw >> 5) & 1) as u8,
            go_up: ((raw >> 4) & 1) as u8,
            stop: ((raw >> 3) & 1) as u8,
            title_play: ((raw >> 2) & 1) as u8,
            chapter_search_or_play: ((raw >> 1) & 1) as u8,
            title_or_time_play: (raw & 1) as u8,
        }
    }

    /// Encodes back into a 32-bit UOP bitmask (`31..=0`, MSB to LSB).
    pub const fn to_u32(self) -> u32 {
        (((self.zero & 0x7F) as u32) << 25)
            | (((self.video_pres_mode_change & 1) as u32) << 24)
            | (((self.karaoke_audio_pres_mode_change & 1) as u32) << 23)
            | (((self.angle_change & 1) as u32) << 22)
            | (((self.subpic_stream_change & 1) as u32) << 21)
            | (((self.audio_stream_change & 1) as u32) << 20)
            | (((self.pause_on & 1) as u32) << 19)
            | (((self.still_off & 1) as u32) << 18)
            | (((self.button_select_or_activate & 1) as u32) << 17)
            | (((self.resume & 1) as u32) << 16)
            | (((self.chapter_menu_call & 1) as u32) << 15)
            | (((self.angle_menu_call & 1) as u32) << 14)
            | (((self.audio_menu_call & 1) as u32) << 13)
            | (((self.subpic_menu_call & 1) as u32) << 12)
            | (((self.root_menu_call & 1) as u32) << 11)
            | (((self.title_menu_call & 1) as u32) << 10)
            | (((self.backward_scan & 1) as u32) << 9)
            | (((self.forward_scan & 1) as u32) << 8)
            | (((self.next_pg_search & 1) as u32) << 7)
            | (((self.prev_or_top_pg_search & 1) as u32) << 6)
            | (((self.time_or_chapter_search & 1) as u32) << 5)
            | (((self.go_up & 1) as u32) << 4)
            | (((self.stop & 1) as u32) << 3)
            | (((self.title_play & 1) as u32) << 2)
            | (((self.chapter_search_or_play & 1) as u32) << 1)
            | ((self.title_or_time_play & 1) as u32)
    }
}

/// Type to store per-command data (`vm_cmd_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct vm_cmd_t {
    pub bytes: [u8; COMMAND_DATA_SIZE],
}

pub type VmCmd = vm_cmd_t;

/// PCI General Information (`pci_gi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct pci_gi_t {
    /// Sector address of this nav pack.
    pub nv_pck_lbn: u32,
    /// 'category' of vobu.
    pub vobu_cat: u16,
    /// UOP of vobu.
    pub vobu_uop_ctl: user_ops_t,
    /// Start presentation time of vobu (90 kHz).
    pub vobu_s_ptm: u32,
    /// End presentation time of vobu (90 kHz).
    pub vobu_e_ptm: u32,
    /// End ptm of sequence end in vobu (90 kHz).
    pub vobu_se_e_ptm: u32,
    /// Cell elapsed time.
    pub e_eltm: dvd_time_t,
    /// VOBU ISRC bytes.
    pub vobu_isrc: [u8; 32],
}

pub type PciGi = pci_gi_t;

/// Non Seamless Angle Information (`nsml_agli_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct nsml_agli_t {
    /// Address of destination vobu in AGL_C#n.
    pub nsml_agl_dsta: [u32; NSML_AGL_COUNT],
}

pub type NsmlAgli = nsml_agli_t;

/// Highlight General Information (`hl_gi_t`).
///
/// For `btngrX_dsp_ty` the bits have the following meaning:
/// - `000b`: normal 4/3 only buttons
/// - `XX1b`: wide (16/9) buttons
/// - `X1Xb`: letterbox buttons
/// - `1XXb`: pan&scan buttons
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct hl_gi_t {
    /// Status, only low 2 bits: 0: no buttons, 1: different, 2: equal, 3: equal except for button cmds.
    pub hli_ss: u16,
    /// Start ptm of hli.
    pub hli_s_ptm: u32,
    /// End ptm of hli.
    pub hli_e_ptm: u32,
    /// End ptm of button select.
    pub btn_se_e_ptm: u32,
    /// Reserved (2 bits).
    pub zero1: u8,
    /// Number of button groups 1, 2 or 3 with 36/18/12 buttons (2 bits).
    pub btngr_ns: u8,
    /// Reserved (1 bit).
    pub zero2: u8,
    /// Display type of subpic stream for button group 1 (3 bits).
    pub btngr1_dsp_ty: u8,
    /// Reserved (1 bit).
    pub zero3: u8,
    /// Display type of subpic stream for button group 2 (3 bits).
    pub btngr2_dsp_ty: u8,
    /// Reserved (1 bit).
    pub zero4: u8,
    /// Display type of subpic stream for button group 3 (3 bits).
    pub btngr3_dsp_ty: u8,
    /// Button offset number range 0-255.
    pub btn_ofn: u8,
    /// Number of valid buttons <= 36/18/12 (low 6 bits).
    pub btn_ns: u8,
    /// Number of buttons selectable by U_BTNNi (low 6 bits) `nsl_btn_ns <= btn_ns`.
    pub nsl_btn_ns: u8,
    /// Forcedly selected button (low 6 bits).
    pub fosl_btnn: u8,
    /// Forcedly activated button (low 6 bits).
    pub foac_btnn: u8,
}

pub type HlGi = hl_gi_t;

impl hl_gi_t {
    /// Returns the decoded highlight status from `hli_ss`.
    pub const fn status(&self) -> HliStatus {
        HliStatus::from_hli_ss(self.hli_ss)
    }

    /// Maximum buttons per group implied by `btngr_ns` (`1 => 36`, `2 => 18`, `3 => 12`).
    pub const fn max_buttons_per_group(&self) -> usize {
        match self.btngr_ns & 0x03 {
            1 => 36,
            2 => 18,
            3 => 12,
            _ => 0,
        }
    }
}

/// Button Color Information Table (`btn_colit_t`).
///
/// Each entry is a 32-bit word that contains the color indices and alpha
/// values to use, represented as 4-bit nibbles `[Ci3, Ci2, Ci1, Ci0, A3, A2, A1, A0]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct btn_colit_t {
    /// `[button color number - 1][select: 0 / action: 1]`.
    pub btn_coli: [[u32; 2]; BTN_COLI_COUNT],
}

pub type BtnColit = btn_colit_t;

impl btn_colit_t {
    /// Extracts the 4 color palette indices `[Ci0, Ci1, Ci2, Ci3]` from a `btn_coli` word.
    pub const fn color_indices(word: u32) -> [u8; 4] {
        [
            ((word >> 16) & 0x0F) as u8,
            ((word >> 20) & 0x0F) as u8,
            ((word >> 24) & 0x0F) as u8,
            ((word >> 28) & 0x0F) as u8,
        ]
    }

    /// Extracts the 4 alpha nibbles `[A0, A1, A2, A3]` from a `btn_coli` word.
    pub const fn alpha_nibbles(word: u32) -> [u8; 4] {
        [
            (word & 0x0F) as u8,
            ((word >> 4) & 0x0F) as u8,
            ((word >> 8) & 0x0F) as u8,
            ((word >> 12) & 0x0F) as u8,
        ]
    }
}

/// Button Information (`btni_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct btni_t {
    /// Button color number (2 bits).
    pub btn_coln: u8,
    /// X start offset within the overlay (10 bits).
    pub x_start: u16,
    /// Reserved (2 bits).
    pub zero1: u8,
    /// X end offset within the overlay (10 bits).
    pub x_end: u16,
    /// Reserved (2 bits).
    pub zero3: u8,
    /// Button index when pressing up (6 bits).
    pub up: u8,
    /// Auto action mode: `0` = no, `1` = activated if selected (2 bits).
    pub auto_action_mode: u8,
    /// Y start offset within the overlay (10 bits).
    pub y_start: u16,
    /// Reserved (2 bits).
    pub zero2: u8,
    /// Y end offset within the overlay (10 bits).
    pub y_end: u16,
    /// Reserved (2 bits).
    pub zero4: u8,
    /// Button index when pressing down (6 bits).
    pub down: u8,
    /// Reserved (2 bits).
    pub zero5: u8,
    /// Button index when pressing left (6 bits).
    pub left: u8,
    /// Reserved (2 bits).
    pub zero6: u8,
    /// Button index when pressing right (6 bits).
    pub right: u8,
    /// VM command executed for this button.
    pub cmd: vm_cmd_t,
}

pub type Btni = btni_t;

impl btni_t {
    /// Returns `true` if `(x, y)` lies inside this button's inclusive bounding box.
    pub const fn contains(&self, x: u16, y: u16) -> bool {
        x >= self.x_start && x <= self.x_end && y >= self.y_start && y <= self.y_end
    }
}

/// Highlight Information (`hli_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct hli_t {
    pub hl_gi: hl_gi_t,
    pub btn_colit: btn_colit_t,
    pub btnit: [btni_t; HLI_BTN_COUNT],
}

pub type Hli = hli_t;

impl Default for hli_t {
    fn default() -> Self {
        Self {
            hl_gi: hl_gi_t::default(),
            btn_colit: btn_colit_t::default(),
            btnit: [btni_t::default(); HLI_BTN_COUNT],
        }
    }
}

/// PCI packet (`pci_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct pci_t {
    pub pci_gi: pci_gi_t,
    pub nsml_agli: nsml_agli_t,
    pub hli: hli_t,
}

pub type Pci = pci_t;

impl pci_t {
    /// Parses a raw big-endian DVD PCI packet buffer (at least `PCI_RAW_SIZE` bytes),
    /// matching the field/bitstream layout expected by VLC's MKV DVD command interpreter.
    pub fn parse_raw(data: &[u8]) -> VlcResult<Self> {
        if data.len() < PCI_RAW_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "PCI buffer too short: {} < {PCI_RAW_SIZE}",
                data.len()
            )));
        }

        let mut br = BitReader::new(data);
        let mut pci = Self::default();

        pci.pci_gi.nv_pck_lbn = br.read_u32(32)?;
        pci.pci_gi.vobu_cat = br.read_u32(16)? as u16;
        br.skip(16)?; // reserved zero1

        let uop_raw = br.read_u32(32)?;
        pci.pci_gi.vobu_uop_ctl = user_ops_t::from_u32(uop_raw);

        pci.pci_gi.vobu_s_ptm = br.read_u32(32)?;
        pci.pci_gi.vobu_e_ptm = br.read_u32(32)?;
        pci.pci_gi.vobu_se_e_ptm = br.read_u32(32)?;

        pci.pci_gi.e_eltm.hour = br.read_u32(8)? as u8;
        pci.pci_gi.e_eltm.minute = br.read_u32(8)? as u8;
        pci.pci_gi.e_eltm.second = br.read_u32(8)? as u8;
        pci.pci_gi.e_eltm.frame_u = br.read_u32(8)? as u8;

        for b in &mut pci.pci_gi.vobu_isrc {
            *b = br.read_u32(8)? as u8;
        }

        for dst in &mut pci.nsml_agli.nsml_agl_dsta {
            *dst = br.read_u32(32)?;
        }

        pci.hli.hl_gi.hli_ss = br.read_u32(16)? as u16;
        pci.hli.hl_gi.hli_s_ptm = br.read_u32(32)?;
        pci.hli.hl_gi.hli_e_ptm = br.read_u32(32)?;
        pci.hli.hl_gi.btn_se_e_ptm = br.read_u32(32)?;
        pci.hli.hl_gi.zero1 = br.read_u32(2)? as u8;
        pci.hli.hl_gi.btngr_ns = br.read_u32(2)? as u8;
        pci.hli.hl_gi.zero2 = br.read_u32(1)? as u8;
        pci.hli.hl_gi.btngr1_dsp_ty = br.read_u32(3)? as u8;
        pci.hli.hl_gi.zero3 = br.read_u32(1)? as u8;
        pci.hli.hl_gi.btngr2_dsp_ty = br.read_u32(3)? as u8;
        pci.hli.hl_gi.zero4 = br.read_u32(1)? as u8;
        pci.hli.hl_gi.btngr3_dsp_ty = br.read_u32(3)? as u8;
        pci.hli.hl_gi.btn_ofn = br.read_u32(8)? as u8;
        pci.hli.hl_gi.btn_ns = br.read_u32(8)? as u8;
        pci.hli.hl_gi.nsl_btn_ns = br.read_u32(8)? as u8;
        br.skip(8)?; // reserved zero5
        pci.hli.hl_gi.fosl_btnn = br.read_u32(8)? as u8;
        pci.hli.hl_gi.foac_btnn = br.read_u32(8)? as u8;

        for row in &mut pci.hli.btn_colit.btn_coli {
            for cell in row {
                *cell = br.read_u32(32)?;
            }
        }

        for btn in &mut pci.hli.btnit {
            btn.btn_coln = br.read_u32(2)? as u8;
            btn.x_start = br.read_u32(10)? as u16;
            btn.zero1 = br.read_u32(2)? as u8;
            btn.x_end = br.read_u32(10)? as u16;

            btn.auto_action_mode = br.read_u32(2)? as u8;
            btn.y_start = br.read_u32(10)? as u16;
            btn.zero2 = br.read_u32(2)? as u8;
            btn.y_end = br.read_u32(10)? as u16;

            btn.zero3 = br.read_u32(2)? as u8;
            btn.up = br.read_u32(6)? as u8;
            btn.zero4 = br.read_u32(2)? as u8;
            btn.down = br.read_u32(6)? as u8;
            btn.zero5 = br.read_u32(2)? as u8;
            btn.left = br.read_u32(6)? as u8;
            btn.zero6 = br.read_u32(2)? as u8;
            btn.right = br.read_u32(6)? as u8;

            for b in &mut btn.cmd.bytes {
                *b = br.read_u32(8)? as u8;
            }
        }

        // Trailing 189 reserved bytes of PCI_PACKED_SIZE.
        br.skip(189 * 8)?;

        Ok(pci)
    }

    /// Converts a 90 kHz DVD presentation time (`vobu_s_ptm`, `hli_s_ptm`, etc.) to a `VlcTick`.
    pub const fn ptm_to_vlc_tick(ptm: u32) -> VlcTick {
        ((ptm as i64) * CLOCK_FREQ) / DVD_PTM_CLOCK_FREQ
    }
}

fn decode_bcd(byte: u8) -> VlcResult<u8> {
    let hi = (byte >> 4) & 0x0F;
    let lo = byte & 0x0F;
    if hi > 9 || lo > 9 {
        return Err(VlcError::InvalidArg(format!("invalid BCD byte 0x{byte:02x}")));
    }
    Ok(hi * 10 + lo)
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn skip(&mut self, bits: usize) -> VlcResult<()> {
        let next = self
            .bit_pos
            .checked_add(bits)
            .ok_or_else(|| VlcError::InvalidArg("bitstream offset overflow".into()))?;
        if next > self.data.len().saturating_mul(8) {
            return Err(VlcError::Eof);
        }
        self.bit_pos = next;
        Ok(())
    }

    fn read_u32(&mut self, count: u8) -> VlcResult<u32> {
        if count > 32 {
            return Err(VlcError::InvalidArg("cannot read > 32 bits into u32".into()));
        }
        let total_bits = self.data.len().saturating_mul(8);
        if self.bit_pos + count as usize > total_bits {
            return Err(VlcError::Eof);
        }
        let mut acc: u32 = 0;
        for _ in 0..count {
            let byte = self.data[self.bit_pos / 8];
            let shift = 7 - (self.bit_pos % 8);
            let bit = ((byte >> shift) & 1) as u32;
            acc = (acc << 1) | bit;
            self.bit_pos += 1;
        }
        Ok(acc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_user_ops_round_trip() {
        assert_eq!(COMMAND_DATA_SIZE, 8);
        assert_eq!(PCI_RAW_SIZE, 1051);
        assert_eq!(HLI_BTN_COUNT, 36);

        let raw: u32 = 0x55AA_330F;
        let ops = user_ops_t::from_u32(raw);
        assert_eq!(ops.to_u32(), raw);
        assert_eq!(ops.title_or_time_play, 1);
        assert_eq!(ops.chapter_search_or_play, 1);
        assert_eq!(ops.go_up, 0);
        assert_eq!(ops.zero, (raw >> 25) as u8 & 0x7F);
    }

    #[test]
    fn dvd_time_bcd_and_tick_conversion() {
        // 01:02:03 and 12 frames at 25 fps (frame_rate_bits = 0b01 -> 0x40 | 0x12)
        let t = dvd_time_t::from_bytes([0x01, 0x02, 0x03, 0x52]);
        assert_eq!(t.frame_rate_bits(), 0b01);
        assert_eq!(t.frame_rate_fps(), Some(25.0));
        let tick = t.to_vlc_tick().expect("valid BCD time");
        // 3723 s + 12/25 s (0.48 s = 480_000 us)
        assert_eq!(tick, 3_723_480_000);

        let bad = dvd_time_t::from_bytes([0x0A, 0x00, 0x00, 0x40]);
        assert!(bad.to_vlc_tick().is_err());
    }

    #[test]
    fn pci_parse_raw_extracts_gi_hli_and_buttons() {
        let mut raw = vec![0u8; PCI_RAW_SIZE];
        // nv_pck_lbn = 0x12345678
        raw[0..4].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        // vobu_cat = 0x0001
        raw[4..6].copy_from_slice(&0x0001u16.to_be_bytes());
        // vobu_uop_ctl at offset 8..12: bit 19 (pause_on) and bit 0 (title_or_time_play)
        raw[8..12].copy_from_slice(&((1u32 << 19) | 1u32).to_be_bytes());
        // vobu_s_ptm at offset 12..16 = 90_000 (1 second)
        raw[12..16].copy_from_slice(&90_000u32.to_be_bytes());

        // hl_gi starts at offset 60 (pci_gi) + 36 (nsml_agli) = 96
        raw[96..98].copy_from_slice(&0x0001u16.to_be_bytes()); // hli_ss = Different
        raw[110] = 0x11; // btngr_ns = 1 (bits 5..4), btngr1_dsp_ty = 1 (bits 2..0)
        raw[113] = 2; // btn_ns = 2

        // btnit[0] starts at offset 96 + 22 (hl_gi) + 24 (btn_colit) = 142
        // btn_coln=2 (10b), x_start=100 (0001100100b), zero1=0, x_end=200 (0011001000b)
        // bits: 10_0001100100_00_0011001000 = 0x86_40_C8
        raw[142] = 0x86;
        raw[143] = 0x40;
        raw[144] = 0xC8;
        // auto_action_mode=1 (01b), y_start=50 (0000110010b), zero2=0, y_end=150 (0010010110b)
        // bits: 01_0000110010_00_0010010110 = 0x43_20_96
        raw[145] = 0x43;
        raw[146] = 0x20;
        raw[147] = 0x96;
        raw[148] = 1; // up = 1
        raw[149] = 2; // down = 2
        raw[150] = 3; // left = 3
        raw[151] = 4; // right = 4
        raw[152..160].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);

        let pci = pci_t::parse_raw(&raw).expect("valid raw PCI");
        assert_eq!(pci.pci_gi.nv_pck_lbn, 0x1234_5678);
        assert_eq!(pci.pci_gi.vobu_cat, 1);
        assert_eq!(pci.pci_gi.vobu_uop_ctl.pause_on, 1);
        assert_eq!(pci.pci_gi.vobu_uop_ctl.title_or_time_play, 1);
        assert_eq!(pci_t::ptm_to_vlc_tick(pci.pci_gi.vobu_s_ptm), CLOCK_FREQ);

        assert_eq!(pci.hli.hl_gi.status(), HliStatus::Different);
        assert_eq!(pci.hli.hl_gi.btngr_ns, 1);
        assert_eq!(pci.hli.hl_gi.max_buttons_per_group(), 36);
        assert_eq!(pci.hli.hl_gi.btngr1_dsp_ty, BTN_DSP_WIDE);
        assert_eq!(pci.hli.hl_gi.btn_ns, 2);

        let b0 = pci.hli.btnit[0];
        assert_eq!(b0.btn_coln, 2);
        assert_eq!(b0.x_start, 100);
        assert_eq!(b0.x_end, 200);
        assert_eq!(b0.auto_action_mode, 1);
        assert_eq!(b0.y_start, 50);
        assert_eq!(b0.y_end, 150);
        assert_eq!((b0.up, b0.down, b0.left, b0.right), (1, 2, 3, 4));
        assert!(b0.contains(150, 100));
        assert!(!b0.contains(201, 100));
        assert_eq!(b0.cmd.bytes, [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn pci_parse_raw_rejects_short_buffer() {
        let short = [0u8; PCI_RAW_SIZE - 1];
        assert!(matches!(pci_t::parse_raw(&short), Err(VlcError::InvalidArg(_))));
    }
}
