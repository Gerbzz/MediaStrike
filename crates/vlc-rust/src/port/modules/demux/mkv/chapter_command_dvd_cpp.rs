//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_dvd.cpp`
//! (with associated declarations from `chapter_command_dvd.hpp`, `chapter_command.hpp`,
//! and `dvd_types.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/chapter_command_dvd.cpp`
//! - Copyright (C) 2003-2024 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Matroska DVD chapter codec level identifiers (`ChapProcessPrivate[0]`).
pub const MATROSKA_DVD_LEVEL_SS: u8 = 0x30;
pub const MATROSKA_DVD_LEVEL_LU: u8 = 0x2A;
pub const MATROSKA_DVD_LEVEL_TT: u8 = 0x28;
pub const MATROSKA_DVD_LEVEL_PGC: u8 = 0x20;
pub const MATROSKA_DVD_LEVEL_PG: u8 = 0x18;
pub const MATROSKA_DVD_LEVEL_PTT: u8 = 0x10;
pub const MATROSKA_DVD_LEVEL_CN: u8 = 0x08;

/// Fixed byte size of a single DVD VM command (`vm_cmd_t`).
pub const COMMAND_DATA_SIZE: usize = 8;

/// Minimum raw byte size of a DVD PCI packet (`PCI_RAW_SIZE`).
pub const PCI_RAW_SIZE: usize = 1051;

/// DVD command test & opcode constants (`dvd_command_interpretor_c`).
pub const CMD_DVD_TEST_VALUE: u16 = 0x80;
pub const CMD_DVD_IF_GPREG_AND: u16 = 1 << 4;
pub const CMD_DVD_IF_GPREG_EQUAL: u16 = 2 << 4;
pub const CMD_DVD_IF_GPREG_NOT_EQUAL: u16 = 3 << 4;
pub const CMD_DVD_IF_GPREG_SUP_EQUAL: u16 = 4 << 4;
pub const CMD_DVD_IF_GPREG_SUP: u16 = 5 << 4;
pub const CMD_DVD_IF_GPREG_INF_EQUAL: u16 = 6 << 4;
pub const CMD_DVD_IF_GPREG_INF: u16 = 7 << 4;

pub const CMD_DVD_NOP: u16 = 0x0000;
pub const CMD_DVD_GOTO_LINE: u16 = 0x0001;
pub const CMD_DVD_BREAK: u16 = 0x0002;
pub const CMD_DVD_NOP2: u16 = 0x2001;
pub const CMD_DVD_LINKPGCN: u16 = 0x2004;
pub const CMD_DVD_LINKPGN: u16 = 0x2006;
pub const CMD_DVD_LINKCN: u16 = 0x2007;
pub const CMD_DVD_JUMP_TT: u16 = 0x3002;
pub const CMD_DVD_JUMPVTS_TT: u16 = 0x3003;
pub const CMD_DVD_JUMPVTS_PTT: u16 = 0x3005;
pub const CMD_DVD_JUMP_SS: u16 = 0x3006;
pub const CMD_DVD_CALLSS_VTSM1: u16 = 0x3008;
pub const CMD_DVD_SET_HL_BTNN2: u16 = 0x4600;
pub const CMD_DVD_SET_HL_BTNN_LINKPGCN1: u16 = 0x4604;
pub const CMD_DVD_SET_STREAM: u16 = 0x5100;
pub const CMD_DVD_SET_GPRMMD: u16 = 0x5300;
pub const CMD_DVD_SET_HL_BTNN1: u16 = 0x5600;
pub const CMD_DVD_SET_HL_BTNN_LINKPGCN2: u16 = 0x5604;
pub const CMD_DVD_SET_HL_BTNN_LINKCN: u16 = 0x5607;
pub const CMD_DVD_MOV_SPREG_PREG: u16 = 0x6100;
pub const CMD_DVD_GPREG_MOV_VALUE: u16 = 0x7100;
pub const CMD_DVD_SUB_GPREG: u16 = 0x7400;
pub const CMD_DVD_MULT_GPREG: u16 = 0x7500;
pub const CMD_DVD_GPREG_DIV_VALUE: u16 = 0x7600;
pub const CMD_DVD_GPREG_AND_VALUE: u16 = 0x7900;

/// Matroska chapter codec identifier (`enum chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ChapterCodecId {
    Script = 0,
    Dvd = 1,
}

/// Matroska `ChapProcessTime` enumeration (`MatroskaChapterProcessTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MatroskaChapterProcessTime {
    During = 0,
    Before = 1,
    After = 2,
}

/// User navigation keys (`NavivationKey` in upstream `chapter_command.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationKey {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Menu,
    Popup,
}

/// DVD Time Information (`dvd_time_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DvdTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame_u: u8,
}

/// DVD User Operations (`user_ops_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct UserOps {
    pub video_pres_mode_change: bool,
    pub karaoke_audio_pres_mode_change: bool,
    pub angle_change: bool,
    pub subpic_stream_change: bool,
    pub audio_stream_change: bool,
    pub pause_on: bool,
    pub still_off: bool,
    pub button_select_or_activate: bool,
    pub resume: bool,
    pub chapter_menu_call: bool,
    pub angle_menu_call: bool,
    pub audio_menu_call: bool,
    pub subpic_menu_call: bool,
    pub root_menu_call: bool,
    pub title_menu_call: bool,
    pub backward_scan: bool,
    pub forward_scan: bool,
    pub next_pg_search: bool,
    pub prev_or_top_pg_search: bool,
    pub time_or_chapter_search: bool,
    pub go_up: bool,
    pub stop: bool,
    pub title_play: bool,
    pub chapter_search_or_play: bool,
    pub title_or_time_play: bool,
}

/// 8-byte DVD VM command (`vm_cmd_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VmCmd {
    pub bytes: [u8; COMMAND_DATA_SIZE],
}

/// PCI General Information (`pci_gi_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct PciGi {
    pub nv_pck_lbn: u32,
    pub vobu_cat: u16,
    pub vobu_uop_ctl: UserOps,
    pub vobu_s_ptm: u32,
    pub vobu_e_ptm: u32,
    pub vobu_se_e_ptm: u32,
    pub e_eltm: DvdTime,
    pub vobu_isrc: [u8; 32],
}

/// Non-Seamless Angle Information (`nsml_agli_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct NsmlAgli {
    pub nsml_agl_dsta: [u32; 9],
}

/// Highlight General Information (`hl_gi_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct HlGi {
    pub hli_ss: u16,
    pub hli_s_ptm: u32,
    pub hli_e_ptm: u32,
    pub btn_se_e_ptm: u32,
    pub btngr_ns: u8,
    pub btngr1_dsp_ty: u8,
    pub btngr2_dsp_ty: u8,
    pub btngr3_dsp_ty: u8,
    pub btn_ofn: u8,
    pub btn_ns: u8,
    pub nsl_btn_ns: u8,
    pub fosl_btnn: u8,
    pub foac_btnn: u8,
}

/// Button Color Information Table (`btn_colit_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct BtnColit {
    pub btn_coli: [[u32; 2]; 3],
}

/// Button Information (`btni_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Btni {
    pub btn_coln: u8,
    pub x_start: u16,
    pub x_end: u16,
    pub auto_action_mode: u8,
    pub y_start: u16,
    pub y_end: u16,
    pub up: u8,
    pub down: u8,
    pub left: u8,
    pub right: u8,
    pub cmd: VmCmd,
}

/// Highlight Information (`hli_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Hli {
    pub hl_gi: HlGi,
    pub btn_colit: BtnColit,
    pub btnit: [Btni; 36],
}

impl Default for Hli {
    fn default() -> Self {
        Self {
            hl_gi: HlGi::default(),
            btn_colit: BtnColit::default(),
            btnit: [Btni::default(); 36],
        }
    }
}

/// PCI packet (`pci_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Pci {
    pub pci_gi: PciGi,
    pub nsml_agli: NsmlAgli,
    pub hli: Hli,
}

/// Subpicture button highlight rectangle and palette (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    /// 4-entry YUVA/RGBA palette (`video_palette_t::palette[4][4]`).
    pub palette: [[u8; 4]; 4],
}

/// Host VM interface mirroring `mkv::chapter_codec_vm`.
///
/// Segment and chapter handles are represented as opaque `usize` identifiers so
/// this module remains self-contained without cyclic references or raw pointers.
pub trait ChapterCodecVm {
    /// Returns the currently active virtual segment identifier, if any.
    fn current_vsegment(&self) -> Option<usize>;

    /// Returns the current chapter identifier within `segment_id`, if any.
    fn current_chapter(&self, segment_id: usize) -> Option<usize>;

    /// Returns the DVD title number for `chapter_id` (0 if none).
    fn chapter_title_number(&self, chapter_id: usize) -> i16;

    /// Searches all segments for a chapter whose private data matches `predicate`.
    fn browse_codec_private_in_vm(
        &self,
        codec_id: ChapterCodecId,
        predicate: &dyn Fn(&[u8]) -> bool,
    ) -> Option<(usize, usize)>;

    /// Searches `segment_id` for a chapter whose private data matches `predicate`.
    fn browse_codec_private_in_segment(
        &self,
        segment_id: usize,
        codec_id: ChapterCodecId,
        predicate: &dyn Fn(&[u8]) -> bool,
    ) -> Option<usize>;

    /// Searches sub-chapters of `chapter_id` whose private data matches `predicate`.
    fn browse_codec_private_in_chapter(
        &self,
        chapter_id: usize,
        codec_id: ChapterCodecId,
        predicate: &dyn Fn(&[u8]) -> bool,
    ) -> Option<usize>;

    /// Jumps playback to `(segment_id, chapter_id)`.
    fn jump_to(&mut self, segment_id: usize, chapter_id: usize);

    /// Updates SPU button highlight state.
    fn set_highlight(&mut self, highlight: &VlcSpuHighlight);

    /// Optional diagnostic log sink mirroring `vlc_debug(l, ...)`.
    fn debug_log(&mut self, _msg: &str) {}
}

/// Minimal MSB-first bitstream reader matching VLC's `bs_t` (`vlc_bits.h`).
struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_offset: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_offset: 0,
            error: false,
        }
    }

    fn read_bit(&mut self) -> u8 {
        if self.byte_pos >= self.data.len() {
            self.error = true;
            return 0;
        }
        let bit = (self.data[self.byte_pos] >> (7 - self.bit_offset)) & 1;
        self.bit_offset += 1;
        if self.bit_offset == 8 {
            self.bit_offset = 0;
            self.byte_pos += 1;
        }
        bit
    }

    fn read_bool(&mut self) -> bool {
        self.read_bit() != 0
    }

    fn read_u32(&mut self, count: u8) -> u32 {
        let mut val = 0u32;
        for _ in 0..count {
            val = (val << 1) | (self.read_bit() as u32);
        }
        val
    }

    fn skip(&mut self, count: usize) {
        let total_bits = self.bit_offset as usize + count;
        let next_byte = self.byte_pos + (total_bits >> 3);
        let next_bit = (total_bits & 7) as u8;
        if next_byte > self.data.len() || (next_byte == self.data.len() && next_bit > 0) {
            self.error = true;
            self.byte_pos = self.data.len();
            self.bit_offset = 0;
        } else {
            self.byte_pos = next_byte;
            self.bit_offset = next_bit;
        }
    }

    fn has_error(&self) -> bool {
        self.error
    }
}

/// DVD chapter command interpreter (`dvd_command_interpretor_c`).
#[derive(Debug, Clone)]
pub struct DvdCommandInterpreter {
    prms: [u16; 256],
    pci_packet: Pci,
}

impl Default for DvdCommandInterpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl DvdCommandInterpreter {
    /// Initializes the 256-entry parameter register file (`p_PRMs`) to DVD defaults.
    pub fn new() -> Self {
        let mut prms = [0u16; 256];
        prms[0x80 + 1] = 15;
        prms[0x80 + 2] = 62;
        prms[0x80 + 3] = 1;
        prms[0x80 + 4] = 1;
        prms[0x80 + 7] = 1;
        prms[0x80 + 8] = 1;
        prms[0x80 + 16] = 0xFFFF;
        prms[0x80 + 18] = 0xFFFF;
        Self {
            prms,
            pci_packet: Pci::default(),
        }
    }

    /// Returns a read-only reference to the current parsed PCI packet.
    pub fn pci(&self) -> &Pci {
        &self.pci_packet
    }

    /// Reads any register (`0..256`). Out-of-bounds indices return `0`.
    pub fn get_prm(&self, index: usize) -> u16 {
        self.prms.get(index).copied().unwrap_or(0)
    }

    /// Reads a General Purpose Register (`0..16`).
    pub fn get_gprm(&self, index: usize) -> u16 {
        if index < 16 {
            self.prms[index]
        } else {
            0
        }
    }

    /// Reads a System Parameter Register (`0x80..0x95`).
    pub fn get_sprm(&self, index: usize) -> u16 {
        if (0x80..0x95).contains(&index) {
            self.prms[index]
        } else {
            0
        }
    }

    /// Writes a General Purpose Register (`0..16`).
    pub fn set_prm(&mut self, index: usize, value: u16) -> bool {
        if index < 16 {
            self.prms[index] = value;
            true
        } else {
            false
        }
    }

    /// Writes a General Purpose Register (`0..16`).
    pub fn set_gprm(&mut self, index: usize, value: u16) -> bool {
        self.set_prm(index, value)
    }

    /// Writes a writable System Parameter Register (`0x81..=0x8D` excluding `0x8C`).
    pub fn set_sprm(&mut self, index: usize, value: u16) -> bool {
        if index > 0x80 && index <= 0x8D && index != 0x8C {
            self.prms[index] = value;
            true
        } else {
            false
        }
    }

    /// Formats a register or immediate value for debug output (`GetRegTypeName`).
    pub fn get_reg_type_name(&self, is_value: bool, value: u16) -> String {
        if is_value {
            format!("value ({value:05})")
        } else if value < 0x80 {
            let reg_val = self.get_prm(value as usize);
            format!("GPreg[{value:05}] ({reg_val:05})")
        } else {
            let reg_val = self.get_prm(value as usize);
            format!("SPreg[{value:05}] ({reg_val:05})")
        }
    }

    /// Interprets an 8-byte DVD VM command (`dvd_command_interpretor_c::Interpret`).
    ///
    /// Returns `true` when execution resulted in a VM jump.
    pub fn interpret(
        &mut self,
        vm: &mut dyn ChapterCodecVm,
        _process_time: MatroskaChapterProcessTime,
        command: &[u8],
    ) -> bool {
        if command.len() != COMMAND_DATA_SIZE {
            return false;
        }

        let mut f_result = false;
        let mut i_command: u16 = ((command[0] as u16) << 8) + (command[1] as u16);

        // Handle conditional register tests if any test bits are set.
        if (i_command & 0xF0) != 0 {
            let mut b_test_positive = true;
            let mut b_test_value = (i_command & CMD_DVD_TEST_VALUE) != 0;
            let i_test = i_command & 0x70;

            let (i_cr1, i_cr2): (u8, u16) = match i_command >> 12 {
                3..=5 => {
                    b_test_value = false;
                    (command[6], command[7] as u16)
                }
                6 | 7 => {
                    if ((command[1] >> 4) & 0x7) == 0 {
                        (command[4], ((command[6] as u16) << 8) + (command[7] as u16))
                    } else {
                        (command[5], ((command[6] as u16) << 8) + (command[7] as u16))
                    }
                }
                _ => (command[3], ((command[4] as u16) << 8) + (command[5] as u16)),
            };

            let i_value = if b_test_value {
                i_cr2
            } else {
                self.get_prm(i_cr2 as usize)
            };

            let reg_val = self.get_prm(i_cr1 as usize);
            match i_test {
                CMD_DVD_IF_GPREG_EQUAL => {
                    vm.debug_log(&format!(
                        "IF {} EQUALS {}",
                        self.get_reg_type_name(false, i_cr1 as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val != i_value {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_NOT_EQUAL => {
                    vm.debug_log(&format!(
                        "IF {} NOT EQUALS {}",
                        self.get_reg_type_name(false, i_cr1 as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val == i_value {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_INF => {
                    vm.debug_log(&format!(
                        "IF {} < {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val >= i_value {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_INF_EQUAL => {
                    vm.debug_log(&format!(
                        "IF {} < {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val > i_value {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_AND => {
                    vm.debug_log(&format!(
                        "IF {} & {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if (reg_val & i_value) == 0 {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_SUP => {
                    vm.debug_log(&format!(
                        "IF {} >= {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val <= i_value {
                        b_test_positive = false;
                    }
                }
                CMD_DVD_IF_GPREG_SUP_EQUAL => {
                    vm.debug_log(&format!(
                        "IF {} >= {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    if reg_val < i_value {
                        b_test_positive = false;
                    }
                }
                _ => {}
            }

            if !b_test_positive {
                return false;
            }
        }

        // Strip test condition nibble.
        i_command &= 0xFF0F;

        match i_command {
            CMD_DVD_NOP | CMD_DVD_NOP2 => {
                vm.debug_log("NOP");
            }
            CMD_DVD_BREAK => {
                vm.debug_log("Break");
            }
            CMD_DVD_JUMP_TT => {
                let i_title = command[5];
                vm.debug_log(&format!("JumpTT {i_title}"));

                if let Some((vseg, vchap)) =
                    vm.browse_codec_private_in_vm(ChapterCodecId::Dvd, &|data| {
                        Self::match_title_number(data, i_title)
                    })
                    && let Some(cell_chap) =
                        vm.browse_codec_private_in_chapter(vchap, ChapterCodecId::Dvd, &|data| {
                            Self::match_cell_number(data, 1)
                        })
                {
                    vm.jump_to(vseg, cell_chap);
                    f_result = true;
                }
            }
            CMD_DVD_CALLSS_VTSM1 => {
                vm.debug_log("CallSS");
                match (command[6] & 0xC0) >> 6 {
                    0 => {
                        let p_type = command[5] & 0x0F;
                        let label = match p_type {
                            0x00 => "CallSS PGC",
                            0x02 => "CallSS Title Entry",
                            0x03 => "CallSS Root Menu",
                            0x04 => "CallSS Subpicture Menu",
                            0x05 => "CallSS Audio Menu",
                            0x06 => "CallSS Angle Menu",
                            0x07 => "CallSS Chapter Menu",
                            _ => "CallSS <unknown>",
                        };
                        vm.debug_log(&format!("{label} (rsm_cell {:x})", command[4]));

                        if let Some((vseg, vchap)) =
                            vm.browse_codec_private_in_vm(ChapterCodecId::Dvd, &|data| {
                                Self::match_pgc_type(data, p_type)
                            })
                            && let Some(cell_chap) = vm.browse_codec_private_in_chapter(
                                vchap,
                                ChapterCodecId::Dvd,
                                &|data| Self::match_cell_number(data, 1),
                            )
                        {
                            vm.jump_to(vseg, cell_chap);
                            f_result = true;
                        }
                    }
                    1 => {
                        vm.debug_log(&format!(
                            "CallSS VMGM (menu {}, rsm_cell {:x})",
                            command[5] & 0x0F,
                            command[4]
                        ));
                    }
                    2 => {
                        vm.debug_log(&format!(
                            "CallSS VTSM (menu {}, rsm_cell {:x})",
                            command[5] & 0x0F,
                            command[4]
                        ));
                    }
                    3 => {
                        vm.debug_log(&format!(
                            "CallSS VMGM (pgc {}, rsm_cell {:x})",
                            ((command[2] as u16) << 8) + (command[3] as u16),
                            command[4]
                        ));
                    }
                    _ => {}
                }
            }
            CMD_DVD_JUMP_SS => {
                vm.debug_log("JumpSS");
                match (command[5] & 0xC0) >> 6 {
                    0 => {
                        vm.debug_log("JumpSS FP");
                    }
                    1 => {
                        let p_type = command[5] & 0x0F;
                        let label = match p_type {
                            0x02 => "JumpSS VMGM Title Entry",
                            0x03 => "JumpSS VMGM Root Menu",
                            0x04 => "JumpSS VMGM Subpicture Menu",
                            0x05 => "JumpSS VMGM Audio Menu",
                            0x06 => "JumpSS VMGM Angle Menu",
                            0x07 => "JumpSS VMGM Chapter Menu",
                            _ => "JumpSS <unknown>",
                        };
                        vm.debug_log(label);

                        if let Some((vseg, _)) =
                            vm.browse_codec_private_in_vm(ChapterCodecId::Dvd, &|data| {
                                Self::match_is_vmg(data)
                            })
                            && let Some(vchap) = vm.browse_codec_private_in_segment(
                                vseg,
                                ChapterCodecId::Dvd,
                                &|data| Self::match_pgc_type(data, p_type),
                            )
                        {
                            vm.jump_to(vseg, vchap);
                            f_result = true;
                        }
                    }
                    2 => {
                        let p_type = command[5] & 0x0F;
                        let menu_name = match p_type {
                            0x02 => "Title Entry",
                            0x03 => "Root Menu",
                            0x04 => "Subpicture Menu",
                            0x05 => "Audio Menu",
                            0x06 => "Angle Menu",
                            0x07 => "Chapter Menu",
                            _ => "<unknown>",
                        };
                        vm.debug_log(&format!(
                            "JumpSS VTSM (vts {}, ttn {}) {menu_name}",
                            command[4], command[3]
                        ));

                        let i_vts = command[4];
                        if let Some((vseg, vchap)) =
                            vm.browse_codec_private_in_vm(ChapterCodecId::Dvd, &|data| {
                                Self::match_vtsm_number(data, i_vts)
                            })
                        {
                            let i_title = command[3];
                            if vm
                                .browse_codec_private_in_chapter(
                                    vchap,
                                    ChapterCodecId::Dvd,
                                    &|data| Self::match_title_number(data, i_title),
                                )
                                .is_some()
                            {
                                if let Some(menu_chap) = vm.browse_codec_private_in_segment(
                                    vseg,
                                    ChapterCodecId::Dvd,
                                    &|data| Self::match_pgc_type(data, p_type),
                                ) {
                                    vm.jump_to(vseg, menu_chap);
                                    f_result = true;
                                }
                            } else {
                                vm.debug_log(&format!(
                                    "Title ({i_title}) does not exist in this VTS"
                                ));
                            }
                        } else {
                            vm.debug_log(&format!("DVD Domain VTS ({i_vts}) not found"));
                        }
                    }
                    3 => {
                        vm.debug_log(&format!(
                            "JumpSS VMGM (pgc {})",
                            ((command[2] as u16) << 8) + (command[3] as u16)
                        ));
                    }
                    _ => {}
                }
            }
            CMD_DVD_JUMPVTS_PTT => {
                let i_title = command[5];
                let i_ptt = command[3];
                vm.debug_log(&format!("JumpVTS Title ({i_title}) PTT ({i_ptt})"));

                if let Some(curr_seg) = vm.current_vsegment() {
                    if let Some(domain_chap) = vm.browse_codec_private_in_segment(
                        curr_seg,
                        ChapterCodecId::Dvd,
                        &|data| Self::match_is_domain(data),
                    ) {
                        let i_curr_title = vm.chapter_title_number(domain_chap);
                        if i_curr_title > 0 {
                            if let Some((vseg, vts_chap)) =
                                vm.browse_codec_private_in_vm(ChapterCodecId::Dvd, &|data| {
                                    Self::match_vts_number(data, i_curr_title as u16)
                                })
                            {
                                if let Some(tt_chap) = vm.browse_codec_private_in_chapter(
                                    vts_chap,
                                    ChapterCodecId::Dvd,
                                    &|data| Self::match_title_number(data, i_title),
                                ) {
                                    if let Some(ptt_chap) = vm.browse_codec_private_in_chapter(
                                        tt_chap,
                                        ChapterCodecId::Dvd,
                                        &|data| Self::match_chapter_number(data, i_ptt),
                                    ) {
                                        vm.jump_to(vseg, ptt_chap);
                                        f_result = true;
                                    }
                                } else {
                                    vm.debug_log(&format!(
                                        "Title ({i_title}) does not exist in this VTS"
                                    ));
                                }
                            } else {
                                vm.debug_log(&format!("DVD Domain VTS ({i_curr_title}) not found"));
                            }
                        } else {
                            vm.debug_log("JumpVTS_PTT command found but not in a VTS(M)");
                        }
                    } else {
                        vm.debug_log("JumpVTS_PTT command but the DVD domain wasn't found");
                    }
                }
            }
            CMD_DVD_SET_GPRMMD => {
                let reg = ((command[4] as usize) << 8) + (command[5] as usize);
                let val = ((command[2] as u16) << 8) + (command[3] as u16);
                vm.debug_log(&format!("Set GPRMMD [{reg}]={val}"));

                if !self.set_gprm(reg, val) {
                    vm.debug_log("Set GPRMMD failed");
                }
            }
            CMD_DVD_LINKPGCN => {
                let i_pgcn = ((command[6] as u16) << 8) + (command[7] as u16);
                vm.debug_log(&format!("Link PGCN({i_pgcn})"));

                if let Some(curr_seg) = vm.current_vsegment()
                    && let Some(vchap) = vm.browse_codec_private_in_segment(
                        curr_seg,
                        ChapterCodecId::Dvd,
                        &|data| Self::match_pgc_number(data, i_pgcn),
                    )
                {
                    vm.jump_to(curr_seg, vchap);
                    f_result = true;
                }
            }
            CMD_DVD_LINKCN => {
                let i_cn = command[7];
                vm.debug_log(&format!("LinkCN (cell {i_cn})"));

                if let Some(curr_seg) = vm.current_vsegment()
                    && let Some(curr_chap) = vm.current_chapter(curr_seg)
                    && let Some(vchap) = vm.browse_codec_private_in_chapter(
                        curr_chap,
                        ChapterCodecId::Dvd,
                        &|data| Self::match_cell_number(data, i_cn),
                    )
                {
                    vm.jump_to(curr_seg, vchap);
                    f_result = true;
                }
            }
            CMD_DVD_GOTO_LINE => {
                vm.debug_log(&format!(
                    "GotoLine ({})",
                    ((command[6] as u16) << 8) + (command[7] as u16)
                ));
            }
            CMD_DVD_SET_HL_BTNN1 => {
                vm.debug_log(&format!("SetHL_BTN ({})", command[4]));
                self.set_sprm(0x88, command[4] as u16);
            }
            _ => {
                vm.debug_log(&format!(
                    "unsupported command : {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X} {:02X}",
                    command[0],
                    command[1],
                    command[2],
                    command[3],
                    command[4],
                    command[5],
                    command[6],
                    command[7]
                ));
            }
        }

        f_result
    }

    /// Selects a 1-based button and executes its auto-action command if enabled.
    pub fn process_nav_action(&mut self, vm: &mut dyn ChapterCodecVm, button: u16) -> bool {
        let btn_ns = self.pci_packet.hli.hl_gi.btn_ns as u16;
        let max_buttons = self.pci_packet.hli.btnit.len() as u16;
        if button == 0 || button > btn_ns || button > max_buttons {
            return false;
        }

        self.set_sprm(0x88, button);
        let button_ptr = self.pci_packet.hli.btnit[(button - 1) as usize];
        if button_ptr.auto_action_mode != 0 {
            return self.interpret(
                vm,
                MatroskaChapterProcessTime::During,
                &button_ptr.cmd.bytes,
            );
        }
        false
    }

    /// Handles a DVD menu navigation key event (`HandleKeyEvent`).
    pub fn handle_key_event(&mut self, vm: &mut dyn ChapterCodecVm, key: NavigationKey) -> bool {
        let i_curr_button = self.get_sprm(0x88);
        let btn_ns = self.pci_packet.hli.hl_gi.btn_ns as u16;
        let max_buttons = self.pci_packet.hli.btnit.len() as u16;

        if i_curr_button == 0 || i_curr_button > btn_ns || i_curr_button > max_buttons {
            return false;
        }

        let button_ptr = self.pci_packet.hli.btnit[(i_curr_button - 1) as usize];
        match key {
            NavigationKey::Left => self.process_nav_action(vm, button_ptr.left as u16),
            NavigationKey::Right => self.process_nav_action(vm, button_ptr.right as u16),
            NavigationKey::Up => self.process_nav_action(vm, button_ptr.up as u16),
            NavigationKey::Down => self.process_nav_action(vm, button_ptr.down as u16),
            NavigationKey::Ok => self.interpret(
                vm,
                MatroskaChapterProcessTime::During,
                &button_ptr.cmd.bytes,
            ),
            NavigationKey::Menu | NavigationKey::Popup => false,
        }
    }

    /// Handles mouse click hit-testing against PCI buttons (`HandleMousePressed`).
    pub fn handle_mouse_pressed(&mut self, vm: &mut dyn ChapterCodecVm, x: u32, y: u32) {
        let count = usize::min(
            self.pci_packet.hli.hl_gi.btn_ns as usize,
            self.pci_packet.hli.btnit.len(),
        );

        let mut best: u16 = 0;
        let mut dist: u64 = u64::MAX;

        for idx in 0..count {
            let button = (idx + 1) as u16;
            let button_ptr = self.pci_packet.hli.btnit[idx];
            if x >= button_ptr.x_start as u32
                && x <= button_ptr.x_end as u32
                && y >= button_ptr.y_start as u32
                && y <= button_ptr.y_end as u32
            {
                let mx = ((button_ptr.x_start as i64) + (button_ptr.x_end as i64)) / 2;
                let my = ((button_ptr.y_start as i64) + (button_ptr.y_end as i64)) / 2;
                let dx = mx - (x as i64);
                let dy = my - (y as i64);
                let d = ((dx * dx) + (dy * dy)) as u64;
                if d < dist {
                    dist = d;
                    best = button;
                }
            }
        }

        if best == 0 {
            return;
        }

        let button_ptr = self.pci_packet.hli.btnit[(best - 1) as usize];
        let i_curr_button = self.get_sprm(0x88);

        vm.debug_log(&format!("Clicked button {best}"));

        self.set_sprm(0x88, best);
        self.interpret(
            vm,
            MatroskaChapterProcessTime::During,
            &button_ptr.cmd.bytes,
        );

        vm.debug_log(&format!("Processed button {best}"));

        if best != i_curr_button {
            let mut spu_hl = VlcSpuHighlight {
                x_start: button_ptr.x_start as i32,
                x_end: button_ptr.x_end as i32,
                y_start: button_ptr.y_start as i32,
                y_end: button_ptr.y_end as i32,
                palette: [[0; 4]; 4],
            };

            let i_palette = if button_ptr.btn_coln != 0 {
                let col_idx = (button_ptr.btn_coln as usize).saturating_sub(1);
                if col_idx < 3 {
                    self.pci_packet.hli.btn_colit.btn_coli[col_idx][1]
                } else {
                    0
                }
            } else {
                0
            };

            for i in 0..4usize {
                let i_yuv: u32 = 0xFF;
                let mut i_alpha = ((i_palette >> (i * 4)) & 0x0F) as u8;
                i_alpha = if i_alpha == 0xF { 0xFF } else { i_alpha << 4 };

                spu_hl.palette[i][0] = ((i_yuv >> 16) & 0xFF) as u8;
                spu_hl.palette[i][1] = (i_yuv & 0xFF) as u8;
                spu_hl.palette[i][2] = ((i_yuv >> 8) & 0xFF) as u8;
                spu_hl.palette[i][3] = i_alpha;
            }

            vm.set_highlight(&spu_hl);
        }
    }

    /// Parses a raw DVD PCI packet (`SetPci`). Ignores buffers smaller than `PCI_RAW_SIZE`.
    pub fn set_pci(&mut self, data: &[u8]) {
        let _ = self.try_set_pci(data);
    }

    /// Checked variant of `set_pci` returning a `VlcResult<()>` on invalid input size or truncated bitstream.
    pub fn try_set_pci(&mut self, data: &[u8]) -> VlcResult<()> {
        if data.len() < PCI_RAW_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "PCI packet too small: {} < {}",
                data.len(),
                PCI_RAW_SIZE
            )));
        }

        let mut bs = BitReader::new(data);

        self.pci_packet.pci_gi.nv_pck_lbn = bs.read_u32(32);
        self.pci_packet.pci_gi.vobu_cat = bs.read_u32(16) as u16;
        bs.skip(16);

        bs.skip(7);
        self.pci_packet.pci_gi.vobu_uop_ctl.video_pres_mode_change = bs.read_bool();

        self.pci_packet
            .pci_gi
            .vobu_uop_ctl
            .karaoke_audio_pres_mode_change = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.angle_change = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.subpic_stream_change = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.audio_stream_change = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.pause_on = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.still_off = bs.read_bool();
        self.pci_packet
            .pci_gi
            .vobu_uop_ctl
            .button_select_or_activate = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.resume = bs.read_bool();

        self.pci_packet.pci_gi.vobu_uop_ctl.chapter_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.angle_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.audio_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.subpic_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.root_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.title_menu_call = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.backward_scan = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.forward_scan = bs.read_bool();

        self.pci_packet.pci_gi.vobu_uop_ctl.next_pg_search = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.prev_or_top_pg_search = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.time_or_chapter_search = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.go_up = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.stop = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.title_play = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.chapter_search_or_play = bs.read_bool();
        self.pci_packet.pci_gi.vobu_uop_ctl.title_or_time_play = bs.read_bool();

        self.pci_packet.pci_gi.vobu_s_ptm = bs.read_u32(32);
        self.pci_packet.pci_gi.vobu_e_ptm = bs.read_u32(32);
        self.pci_packet.pci_gi.vobu_se_e_ptm = bs.read_u32(32);

        self.pci_packet.pci_gi.e_eltm.hour = bs.read_u32(8) as u8;
        self.pci_packet.pci_gi.e_eltm.minute = bs.read_u32(8) as u8;
        self.pci_packet.pci_gi.e_eltm.second = bs.read_u32(8) as u8;
        self.pci_packet.pci_gi.e_eltm.frame_u = bs.read_u32(8) as u8;

        for slot in &mut self.pci_packet.pci_gi.vobu_isrc {
            *slot = bs.read_u32(8) as u8;
        }

        for slot in &mut self.pci_packet.nsml_agli.nsml_agl_dsta {
            *slot = bs.read_u32(32);
        }

        self.pci_packet.hli.hl_gi.hli_ss = bs.read_u32(16) as u16;
        self.pci_packet.hli.hl_gi.hli_s_ptm = bs.read_u32(32);
        self.pci_packet.hli.hl_gi.hli_e_ptm = bs.read_u32(32);
        self.pci_packet.hli.hl_gi.btn_se_e_ptm = bs.read_u32(32);
        bs.skip(2);
        self.pci_packet.hli.hl_gi.btngr_ns = bs.read_u32(2) as u8;
        bs.skip(1);
        self.pci_packet.hli.hl_gi.btngr1_dsp_ty = bs.read_u32(3) as u8;
        bs.skip(1);
        self.pci_packet.hli.hl_gi.btngr2_dsp_ty = bs.read_u32(3) as u8;
        bs.skip(1);
        self.pci_packet.hli.hl_gi.btngr3_dsp_ty = bs.read_u32(3) as u8;
        self.pci_packet.hli.hl_gi.btn_ofn = bs.read_u32(8) as u8;
        self.pci_packet.hli.hl_gi.btn_ns = bs.read_u32(8) as u8;
        self.pci_packet.hli.hl_gi.nsl_btn_ns = bs.read_u32(8) as u8;
        bs.skip(8);
        self.pci_packet.hli.hl_gi.fosl_btnn = bs.read_u32(8) as u8;
        self.pci_packet.hli.hl_gi.foac_btnn = bs.read_u32(8) as u8;

        for row in &mut self.pci_packet.hli.btn_colit.btn_coli {
            for entry in row {
                *entry = bs.read_u32(32);
            }
        }

        for btn in &mut self.pci_packet.hli.btnit {
            btn.btn_coln = bs.read_u32(2) as u8;
            btn.x_start = bs.read_u32(10) as u16;
            bs.skip(2);
            btn.x_end = bs.read_u32(10) as u16;

            btn.auto_action_mode = bs.read_u32(2) as u8;
            btn.y_start = bs.read_u32(10) as u16;
            bs.skip(2);
            btn.y_end = bs.read_u32(10) as u16;

            bs.skip(2);
            btn.up = bs.read_u32(6) as u8;

            bs.skip(2);
            btn.down = bs.read_u32(6) as u8;
            bs.skip(2);
            btn.left = bs.read_u32(6) as u8;
            bs.skip(2);
            btn.right = bs.read_u32(6) as u8;

            for byte in &mut btn.cmd.bytes {
                *byte = bs.read_u32(8) as u8;
            }
        }

        bs.skip(8 * 189);
        if bs.has_error() {
            return Err(VlcError::Generic("PCI bitstream read error".to_string()));
        }
        Ok(())
    }

    pub fn match_is_domain(data: &[u8]) -> bool {
        !data.is_empty() && data[0] == MATROSKA_DVD_LEVEL_SS
    }

    pub fn match_is_vmg(data: &[u8]) -> bool {
        data.len() >= 2 && data[0] == MATROSKA_DVD_LEVEL_SS && data[1] == 0xC0
    }

    pub fn match_vts_number(data: &[u8], title: u16) -> bool {
        if data.len() < 4 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_SS || data[1] != 0x80 {
            return false;
        }
        let i_gtitle = ((data[2] as u16) << 8) + (data[3] as u16);
        i_gtitle == title
    }

    pub fn match_vtsm_number(data: &[u8], title: u8) -> bool {
        if data.len() < 4 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_SS || data[1] != 0x40 {
            return false;
        }
        data[3] == title
    }

    pub fn match_title_number(data: &[u8], title: u8) -> bool {
        if data.len() < 4 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_TT {
            return false;
        }
        let i_gtitle = ((data[1] as u16) << 8) + (data[2] as u16);
        i_gtitle == (title as u16)
    }

    pub fn match_pgc_type(data: &[u8], pgc: u8) -> bool {
        if data.len() < 8 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_PGC {
            return false;
        }
        (data[3] & 0x0F) == pgc
    }

    pub fn match_pgc_number(data: &[u8], pgc_n: u16) -> bool {
        if data.len() < 8 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_PGC {
            return false;
        }
        let i_pgc_num = ((data[1] as u16) << 8) + (data[2] as u16);
        i_pgc_num == pgc_n
    }

    pub fn match_chapter_number(data: &[u8], ptt: u8) -> bool {
        if data.len() < 2 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_PTT {
            return false;
        }
        data[1] == ptt
    }

    pub fn match_cell_number(data: &[u8], cell_n: u8) -> bool {
        if data.len() < 5 {
            return false;
        }
        if data[0] != MATROSKA_DVD_LEVEL_CN {
            return false;
        }
        data[3] == cell_n
    }
}

/// DVD chapter codec (`dvd_chapter_codec_c`).
#[derive(Debug, Clone, Default)]
pub struct DvdChapterCodec {
    pub private_data: Option<Vec<u8>>,
    pub enter_cmds: Vec<Vec<u8>>,
    pub during_cmds: Vec<Vec<u8>>,
    pub leave_cmds: Vec<Vec<u8>>,
}

impl DvdChapterCodec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_private(&mut self, private_data: Vec<u8>) {
        self.private_data = Some(private_data);
    }

    pub fn add_command(&mut self, process_time: MatroskaChapterProcessTime, data: Vec<u8>) {
        match process_time {
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(data),
            MatroskaChapterProcessTime::During => self.during_cmds.push(data),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(data),
        }
    }

    /// Returns the DVD title number encoded in `ChapProcessPrivate`, or `-1`.
    pub fn get_title_number(&self) -> i16 {
        if let Some(data) = &self.private_data
            && data.len() > 3
            && data[0] == MATROSKA_DVD_LEVEL_SS
        {
            return (((data[2] as u16) << 8) + (data[3] as u16)) as i16;
        }
        -1
    }

    /// Executes chapter entry DVD commands (`dvd_chapter_codec_c::Enter`).
    pub fn enter(
        &self,
        interpreter: &mut DvdCommandInterpreter,
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        Self::enter_leave_helper(
            "Matroska DVD enter command",
            &self.enter_cmds,
            MatroskaChapterProcessTime::Before,
            interpreter,
            vm,
        )
    }

    /// Executes chapter exit DVD commands (`dvd_chapter_codec_c::Leave`).
    pub fn leave(
        &self,
        interpreter: &mut DvdCommandInterpreter,
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        Self::enter_leave_helper(
            "Matroska DVD leave command",
            &self.leave_cmds,
            MatroskaChapterProcessTime::After,
            interpreter,
            vm,
        )
    }

    fn enter_leave_helper(
        diag: &str,
        cmds: &[Vec<u8>],
        process_time: MatroskaChapterProcessTime,
        interpreter: &mut DvdCommandInterpreter,
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        let mut f_result = false;
        for cmd_blob in cmds {
            if !cmd_blob.is_empty() {
                let count = usize::min(cmd_blob[0] as usize, (cmd_blob.len() - 1) >> 3);
                let payload = &cmd_blob[1..];
                for i in 0..count {
                    vm.debug_log(diag);
                    let start = i * COMMAND_DATA_SIZE;
                    let chunk = &payload[start..start + COMMAND_DATA_SIZE];
                    f_result |= interpreter.interpret(vm, process_time, chunk);
                }
            }
        }
        f_result
    }

    /// Returns a human-readable chapter codec label (`dvd_chapter_codec_c::GetCodecName`).
    pub fn get_codec_name(&self, for_title: bool) -> String {
        let Some(data) = &self.private_data else {
            return String::new();
        };
        if data.len() < 3 {
            return String::new();
        }

        if data[0] == MATROSKA_DVD_LEVEL_LU {
            format!("---  DVD Menu ({}{})  ---", data[1] as char, data[2] as char)
        } else if data[0] == MATROSKA_DVD_LEVEL_SS && for_title {
            if data[1] == 0x00 {
                "First Played".to_string()
            } else if data[1] == 0xC0 {
                "Video Manager".to_string()
            } else if data[1] == 0x80 && data.len() > 3 {
                let i_title = ((data[2] as u16) << 8) + (data[3] as u16);
                format!("----- Title {i_title} -----")
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockChapter {
        segment_id: usize,
        chapter_id: usize,
        parent_chapter: Option<usize>,
        title_number: i16,
        private_data: Vec<u8>,
    }

    #[derive(Default)]
    struct MockVm {
        chapters: Vec<MockChapter>,
        current_segment: Option<usize>,
        current_chap: Option<usize>,
        jumps: Vec<(usize, usize)>,
        highlights: Vec<VlcSpuHighlight>,
    }

    impl ChapterCodecVm for MockVm {
        fn current_vsegment(&self) -> Option<usize> {
            self.current_segment
        }

        fn current_chapter(&self, _segment_id: usize) -> Option<usize> {
            self.current_chap
        }

        fn chapter_title_number(&self, chapter_id: usize) -> i16 {
            self.chapters
                .iter()
                .find(|c| c.chapter_id == chapter_id)
                .map(|c| c.title_number)
                .unwrap_or(0)
        }

        fn browse_codec_private_in_vm(
            &self,
            codec_id: ChapterCodecId,
            predicate: &dyn Fn(&[u8]) -> bool,
        ) -> Option<(usize, usize)> {
            if codec_id != ChapterCodecId::Dvd {
                return None;
            }
            self.chapters
                .iter()
                .find(|c| predicate(&c.private_data))
                .map(|c| (c.segment_id, c.chapter_id))
        }

        fn browse_codec_private_in_segment(
            &self,
            segment_id: usize,
            codec_id: ChapterCodecId,
            predicate: &dyn Fn(&[u8]) -> bool,
        ) -> Option<usize> {
            if codec_id != ChapterCodecId::Dvd {
                return None;
            }
            self.chapters
                .iter()
                .find(|c| c.segment_id == segment_id && predicate(&c.private_data))
                .map(|c| c.chapter_id)
        }

        fn browse_codec_private_in_chapter(
            &self,
            chapter_id: usize,
            codec_id: ChapterCodecId,
            predicate: &dyn Fn(&[u8]) -> bool,
        ) -> Option<usize> {
            if codec_id != ChapterCodecId::Dvd {
                return None;
            }
            self.chapters
                .iter()
                .find(|c| c.parent_chapter == Some(chapter_id) && predicate(&c.private_data))
                .map(|c| c.chapter_id)
        }

        fn jump_to(&mut self, segment_id: usize, chapter_id: usize) {
            self.jumps.push((segment_id, chapter_id));
        }

        fn set_highlight(&mut self, highlight: &VlcSpuHighlight) {
            self.highlights.push(*highlight);
        }
    }

    #[test]
    fn codec_name_and_title_number() {
        let mut codec = DvdChapterCodec::new();
        assert_eq!(codec.get_title_number(), -1);

        codec.set_private(vec![MATROSKA_DVD_LEVEL_LU, b'e', b'n']);
        assert_eq!(codec.get_codec_name(false), "---  DVD Menu (en)  ---");
        assert_eq!(codec.get_title_number(), -1);

        codec.set_private(vec![MATROSKA_DVD_LEVEL_SS, 0x00, 0x00, 0x00]);
        assert_eq!(codec.get_codec_name(true), "First Played");

        codec.set_private(vec![MATROSKA_DVD_LEVEL_SS, 0xC0, 0x00, 0x00]);
        assert_eq!(codec.get_codec_name(true), "Video Manager");

        codec.set_private(vec![MATROSKA_DVD_LEVEL_SS, 0x80, 0x00, 0x07]);
        assert_eq!(codec.get_title_number(), 7);
        assert_eq!(codec.get_codec_name(true), "----- Title 7 -----");
        assert_eq!(codec.get_codec_name(false), "");
    }

    #[test]
    fn conditional_set_gprmm_and_jump_tt() {
        let mut interp = DvdCommandInterpreter::new();
        let mut vm = MockVm {
            chapters: vec![
                MockChapter {
                    segment_id: 1,
                    chapter_id: 10,
                    parent_chapter: None,
                    title_number: 2,
                    private_data: vec![MATROSKA_DVD_LEVEL_TT, 0x00, 0x02, 0x00],
                },
                MockChapter {
                    segment_id: 1,
                    chapter_id: 11,
                    parent_chapter: Some(10),
                    title_number: 2,
                    private_data: vec![MATROSKA_DVD_LEVEL_CN, 0x00, 0x00, 0x01, 0x00],
                },
            ],
            ..Default::default()
        };

        // SetGPRMMD: GPRM[3] = 42
        let set_cmd = [0x53, 0x00, 0x00, 42, 0x00, 0x03, 0x00, 0x00];
        assert!(!interp.interpret(&mut vm, MatroskaChapterProcessTime::Before, &set_cmd));
        assert_eq!(interp.get_gprm(3), 42);

        // Conditional JumpTT (opcode 0x3002 | IF_GPREG_EQUAL 0x20, GPRM[3] == GPRM[4]): false (42 != 0)
        let jump_false = [0x30, 0x22, 0x00, 0x00, 0x00, 0x02, 0x03, 0x04];
        assert!(!interp.interpret(&mut vm, MatroskaChapterProcessTime::Before, &jump_false));
        assert!(vm.jumps.is_empty());

        // Set GPRM[4] = 42, then re-run conditional JumpTT -> jumps to cell 1 (chapter 11)
        assert!(interp.set_gprm(4, 42));
        assert!(interp.interpret(&mut vm, MatroskaChapterProcessTime::Before, &jump_false));
        assert_eq!(vm.jumps, vec![(1, 11)]);
    }

    #[test]
    fn enter_leave_blob_iteration_and_matchers() {
        let mut interp = DvdCommandInterpreter::new();
        let mut vm = MockVm::default();
        let mut codec = DvdChapterCodec::new();

        // Count byte = 2, followed by two 8-byte commands (SetHL_BTN=3 and SetGPRMMD[1]=99).
        let mut blob = vec![2u8];
        blob.extend_from_slice(&[0x56, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00]);
        blob.extend_from_slice(&[0x53, 0x00, 0x00, 99, 0x00, 0x01, 0x00, 0x00]);
        codec.add_command(MatroskaChapterProcessTime::Before, blob);

        assert!(!codec.enter(&mut interp, &mut vm));
        assert_eq!(interp.get_sprm(0x88), 3);
        assert_eq!(interp.get_gprm(1), 99);

        assert!(DvdCommandInterpreter::match_is_domain(&[MATROSKA_DVD_LEVEL_SS]));
        assert!(DvdCommandInterpreter::match_is_vmg(&[MATROSKA_DVD_LEVEL_SS, 0xC0]));
        assert!(DvdCommandInterpreter::match_pgc_number(
            &[MATROSKA_DVD_LEVEL_PGC, 0x00, 0x0C, 0x02, 0, 0, 0, 0],
            12
        ));
        assert!(DvdCommandInterpreter::match_pgc_type(
            &[MATROSKA_DVD_LEVEL_PGC, 0x00, 0x0C, 0x83, 0, 0, 0, 0],
            0x03
        ));
        assert!(DvdCommandInterpreter::match_chapter_number(
            &[MATROSKA_DVD_LEVEL_PTT, 0x05],
            5
        ));
    }

    #[test]
    fn pci_parse_key_nav_and_mouse_highlight() {
        let mut interp = DvdCommandInterpreter::new();
        let mut vm = MockVm::default();

        // Short packet rejected by try_set_pci.
        assert!(interp.try_set_pci(&[0u8; 100]).is_err());

        let mut raw_pci = vec![0u8; PCI_RAW_SIZE];
        // nv_pck_lbn = 0x12345678
        raw_pci[0..4].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        // hl_gi.btn_ns at offset 113 (60 + 36 + 17) -> set 2 buttons
        raw_pci[113] = 2;
        // btn_colit[0][1] (action palette for btn_coln = 1) at offset 122 (118 + 4)
        raw_pci[122..126].copy_from_slice(&0x0000_00F1u32.to_be_bytes());

        // Button 1 starts at offset 142 (18 bytes):
        // btn_coln=1 (top 2 bits), x_start=10 (10 bits), zero=0 (2 bits), x_end=110 (10 bits)
        let b1_w0: u32 = (1 << 22) | (10 << 12) | 110;
        raw_pci[142..145].copy_from_slice(&b1_w0.to_be_bytes()[1..4]);
        // auto_action_mode=0 (2 bits), y_start=20 (10 bits), zero=0 (2 bits), y_end=60 (10 bits)
        let b1_w1: u32 = (20 << 12) | 60;
        raw_pci[145..148].copy_from_slice(&b1_w1.to_be_bytes()[1..4]);
        // up=1, down=2, left=1, right=2
        raw_pci[148] = 1;
        raw_pci[149] = 2;
        raw_pci[150] = 1;
        raw_pci[151] = 2;
        // Button 1 cmd: SetGPRMMD [0] = 11
        raw_pci[152..160].copy_from_slice(&[0x53, 0x00, 0x00, 11, 0x00, 0x00, 0x00, 0x00]);

        // Button 2 starts at offset 160: x=[200..300], y=[20..60], auto_action=1, cmd: SetGPRMMD [0] = 22
        let b2_w0: u32 = (1 << 22) | (200 << 12) | 300;
        raw_pci[160..163].copy_from_slice(&b2_w0.to_be_bytes()[1..4]);
        let b2_w1: u32 = (1 << 22) | (20 << 12) | 60;
        raw_pci[163..166].copy_from_slice(&b2_w1.to_be_bytes()[1..4]);
        raw_pci[166] = 2;
        raw_pci[167] = 2;
        raw_pci[168] = 1;
        raw_pci[169] = 2;
        raw_pci[170..178].copy_from_slice(&[0x53, 0x00, 0x00, 22, 0x00, 0x00, 0x00, 0x00]);

        assert!(interp.try_set_pci(&raw_pci).is_ok());
        assert_eq!(interp.pci().pci_gi.nv_pck_lbn, 0x1234_5678);
        assert_eq!(interp.pci().hli.hl_gi.btn_ns, 2);
        assert_eq!(interp.pci().hli.btnit[0].x_start, 10);
        assert_eq!(interp.pci().hli.btnit[0].x_end, 110);

        // Initial SPRM 0x88 is 1 -> press OK activates button 1 -> GPRM[0] = 11
        assert!(!interp.handle_key_event(&mut vm, NavigationKey::Ok));
        assert_eq!(interp.get_gprm(0), 11);

        // Press RIGHT -> moves to button 2 (auto_action_mode = 1 -> sets GPRM[0] = 22)
        assert!(!interp.handle_key_event(&mut vm, NavigationKey::Right));
        assert_eq!(interp.get_sprm(0x88), 2);
        assert_eq!(interp.get_gprm(0), 22);

        // Mouse press inside button 1 triggers cmd + updates highlight (since curr button was 2 != 1)
        interp.handle_mouse_pressed(&mut vm, 50, 40);
        assert_eq!(interp.get_sprm(0x88), 1);
        assert_eq!(interp.get_gprm(0), 11);
        assert_eq!(vm.highlights.len(), 1);
        assert_eq!(vm.highlights[0].x_start, 10);
        assert_eq!(vm.highlights[0].x_end, 110);
        assert_eq!(vm.highlights[0].palette[0][3], 0x10);
        assert_eq!(vm.highlights[0].palette[1][3], 0xFF);
    }
}
