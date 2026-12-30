//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_dvd.hpp`.
//!
//! Original provenance:
//! - File: `modules/demux/mkv/chapter_command_dvd.hpp`
//! - Copyright (C) 2003-2024 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Raw size of a DVD PCI navigation packet in bytes (`PCI_RAW_SIZE`).
pub const PCI_RAW_SIZE: usize = 1051;

/// Size in bytes of a single DVD VM instruction (`COMMAND_DATA_SIZE`).
pub const COMMAND_DATA_SIZE: usize = 8;

/// Matroska DVD ChapterProcessPrivate level tags (`MATROSKA_DVD_LEVEL_*`).
pub const MATROSKA_DVD_LEVEL_SS: u8 = 0x30;
pub const MATROSKA_DVD_LEVEL_LU: u8 = 0x2A;
pub const MATROSKA_DVD_LEVEL_TT: u8 = 0x28;
pub const MATROSKA_DVD_LEVEL_PGC: u8 = 0x20;
pub const MATROSKA_DVD_LEVEL_PTT: u8 = 0x10;
pub const MATROSKA_DVD_LEVEL_CN: u8 = 0x08;

/// Matroska chapter codec identifier (`enum chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    #[default]
    Unknown = 0,
    Native = 1,
    Dvd = 2,
}

pub const MATROSKA_CHAPTER_CODEC_DVD: ChapterCodecId = ChapterCodecId::Dvd;

/// Matroska chapter process execution timing (`MatroskaChapterProcessTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MatroskaChapterProcessTime {
    #[default]
    During = 0,
    Before = 1,
    After = 2,
}

pub const MATROSKA_CHAPPROCESSTIME_DURING: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::During;
pub const MATROSKA_CHAPPROCESSTIME_BEFORE: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::Before;
pub const MATROSKA_CHAPPROCESSTIME_AFTER: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::After;

/// Navigation keys handled by the DVD chapter command interpreter (`NavivationKey`).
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

/// Alias matching upstream VLC spelling (`NavivationKey`).
pub type NavivationKey = NavigationKey;

pub type ChapterUid = u64;
pub type ChapterProcess = Vec<Vec<u8>>;

/// SPU button highlight palette and bounding box (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub y_start: i32,
    pub x_end: i32,
    pub y_end: i32,
    pub palette: [[u8; 4]; 4],
}

/// DVD Time Information (`dvd_time_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DvdTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame_u: u8,
}

/// User Operations (`user_ops_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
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
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VmCmd {
    pub bytes: [u8; COMMAND_DATA_SIZE],
}

/// PCI General Information (`pci_gi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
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

impl Default for PciGi {
    fn default() -> Self {
        Self {
            nv_pck_lbn: 0,
            vobu_cat: 0,
            vobu_uop_ctl: UserOps::default(),
            vobu_s_ptm: 0,
            vobu_e_ptm: 0,
            vobu_se_e_ptm: 0,
            e_eltm: DvdTime::default(),
            vobu_isrc: [0; 32],
        }
    }
}

/// Non Seamless Angle Information (`nsml_agli_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct NsmlAgli {
    pub nsml_agl_dsta: [u32; 9],
}

/// Highlight General Information (`hl_gi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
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
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct BtnColit {
    pub btn_coli: [[u32; 2]; 3],
}

/// Button Information (`btni_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct BtnI {
    pub btn_coln: u8,
    pub x_start: u16,
    pub x_end: u16,
    pub up: u8,
    pub auto_action_mode: u8,
    pub y_start: u16,
    pub y_end: u16,
    pub down: u8,
    pub left: u8,
    pub right: u8,
    pub cmd: VmCmd,
}

/// Highlight Information (`hli_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Hli {
    pub hl_gi: HlGi,
    pub btn_colit: BtnColit,
    pub btnit: [BtnI; 36],
}

impl Default for Hli {
    fn default() -> Self {
        Self {
            hl_gi: HlGi::default(),
            btn_colit: BtnColit::default(),
            btnit: [BtnI::default(); 36],
        }
    }
}

/// PCI packet (`pci_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct Pci {
    pub pci_gi: PciGi,
    pub nsml_agli: NsmlAgli,
    pub hli: Hli,
}

/// Base storage for chapter codec command lists and private data (`chapter_codec_cmds_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ChapterCodecCmdsBase {
    pub codec_id: ChapterCodecId,
    pub private_data: Option<Vec<u8>>,
    pub enter_cmds: ChapterProcess,
    pub during_cmds: ChapterProcess,
    pub leave_cmds: ChapterProcess,
}

impl ChapterCodecCmdsBase {
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            codec_id,
            private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
        }
    }

    pub fn set_private(&mut self, private_data: Vec<u8>) {
        self.private_data = Some(private_data);
    }

    pub fn add_command(&mut self, time: MatroskaChapterProcessTime, data: Vec<u8>) {
        match time {
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(data),
            MatroskaChapterProcessTime::During => self.during_cmds.push(data),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(data),
        }
    }
}

/// Interface for Matroska chapter codecs (`chapter_codec_cmds_c`).
pub trait ChapterCodecCmds {
    fn codec_id(&self) -> ChapterCodecId;
    fn private_data(&self) -> Option<&[u8]>;
    fn get_codec_name(&self, f_for_title: bool) -> String;
    fn get_title_number(&self) -> i16;
}

impl ChapterCodecCmds for ChapterCodecCmdsBase {
    fn codec_id(&self) -> ChapterCodecId {
        self.codec_id
    }

    fn private_data(&self) -> Option<&[u8]> {
        self.private_data.as_deref()
    }

    fn get_codec_name(&self, _f_for_title: bool) -> String {
        String::new()
    }

    fn get_title_number(&self) -> i16 {
        -1
    }
}

/// Chapter codec Virtual Machine interface (`chapter_codec_vm`).
pub trait ChapterCodecVm {
    fn get_current_vsegment(&self) -> Option<usize>;
    fn get_current_vchapter(&self, segment_id: usize) -> Option<usize>;
    fn find_vchapter(&self, find_uid: ChapterUid) -> Option<(usize, usize)>;
    fn jump_to(&mut self, segment_id: usize, chapter_id: usize);
    fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
    ) -> Option<(usize, usize)>;
    fn browse_segment_codec_private(
        &self,
        segment_id: usize,
        codec_id: ChapterCodecId,
        matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
    ) -> Option<(usize, usize)>;
    fn browse_chapter_codec_private(
        &self,
        segment_id: usize,
        chapter_id: usize,
        codec_id: ChapterCodecId,
        matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
    ) -> Option<(usize, usize)>;
    fn chapter_title_number(&self, segment_id: usize, chapter_id: usize) -> i16;
    fn set_highlight(&mut self, highlight: &VlcSpuHighlight);
}

/// Bitstream reader for big-endian DVD PCI packets.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn remaining_bits(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    fn read_bits(&mut self, count: usize) -> Option<u32> {
        if count > 32 || count > self.remaining_bits() {
            return None;
        }
        let mut acc: u32 = 0;
        for _ in 0..count {
            let byte_idx = self.bit_pos >> 3;
            let bit_in_byte = 7 - (self.bit_pos & 7);
            let bit = ((self.data[byte_idx] >> bit_in_byte) & 1) as u32;
            acc = (acc << 1) | bit;
            self.bit_pos += 1;
        }
        Some(acc)
    }

    fn read_bit(&mut self) -> Option<bool> {
        self.read_bits(1).map(|v| v != 0)
    }

    fn skip(&mut self, count: usize) -> bool {
        if count > self.remaining_bits() {
            return false;
        }
        self.bit_pos += count;
        true
    }
}

/// DVD VM command interpreter (`dvd_command_interpretor_c`).
#[derive(Debug, Clone)]
pub struct DvdCommandInterpretor {
    p_prms: [u16; 256],
    pub pci_packet: Pci,
    pub log_messages: Vec<String>,
}

impl Default for DvdCommandInterpretor {
    fn default() -> Self {
        Self::new()
    }
}

impl DvdCommandInterpretor {
    // DVD command IDs

    // Tests: whether it's a comparison on the value or register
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

    // Links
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

    // Operations
    pub const CMD_DVD_MOV_SPREG_PREG: u16 = 0x6100;
    pub const CMD_DVD_GPREG_MOV_VALUE: u16 = 0x7100;
    pub const CMD_DVD_SUB_GPREG: u16 = 0x7400;
    pub const CMD_DVD_MULT_GPREG: u16 = 0x7500;
    pub const CMD_DVD_GPREG_DIV_VALUE: u16 = 0x7600;
    pub const CMD_DVD_GPREG_AND_VALUE: u16 = 0x7900;

    /// Constructs a new interpreter with default DVD SPRM initialization.
    pub fn new() -> Self {
        let mut p_prms = [0u16; 256];
        p_prms[0x80 + 1] = 15;
        p_prms[0x80 + 2] = 62;
        p_prms[0x80 + 3] = 1;
        p_prms[0x80 + 4] = 1;
        p_prms[0x80 + 7] = 1;
        p_prms[0x80 + 8] = 1;
        p_prms[0x80 + 16] = 0xFFFF;
        p_prms[0x80 + 18] = 0xFFFF;

        Self {
            p_prms,
            pci_packet: Pci::default(),
            log_messages: Vec::new(),
        }
    }

    pub fn get_prm(&self, index: usize) -> u16 {
        if index < 256 {
            self.p_prms[index]
        } else {
            0
        }
    }

    pub fn get_gprm(&self, index: usize) -> u16 {
        if index < 16 {
            self.p_prms[index]
        } else {
            0
        }
    }

    pub fn get_sprm(&self, index: usize) -> u16 {
        // 21, 22, 23 reserved for future use
        if (0x80..0x95).contains(&index) {
            self.p_prms[index]
        } else {
            0
        }
    }

    pub fn set_prm(&mut self, index: usize, value: u16) -> bool {
        if index < 16 {
            self.p_prms[index] = value;
            true
        } else {
            false
        }
    }

    pub fn set_gprm(&mut self, index: usize, value: u16) -> bool {
        if index < 16 {
            self.p_prms[index] = value;
            true
        } else {
            false
        }
    }

    pub fn set_sprm(&mut self, index: usize, value: u16) -> bool {
        if index > 0x80 && index <= 0x8D && index != 0x8C {
            self.p_prms[index] = value;
            true
        } else {
            false
        }
    }

    pub fn get_reg_type_name(&self, b_value: bool, value: u16) -> String {
        if b_value {
            format!("value ({value:05})")
        } else if value < 0x80 {
            format!("GPreg[{value:05}] ({:05})", self.get_prm(value as usize))
        } else {
            format!("SPreg[{value:05}] ({:05})", self.get_prm(value as usize))
        }
    }

    fn log_debug(&mut self, msg: String) {
        self.log_messages.push(msg);
    }

    /// Interprets an 8-byte DVD VM instruction, returning `true` if a jump occurred.
    pub fn interpret(
        &mut self,
        vm: &mut dyn ChapterCodecVm,
        _process_time: MatroskaChapterProcessTime,
        command: &[u8],
    ) -> bool {
        if command.len() != COMMAND_DATA_SIZE {
            return false;
        }

        let mut i_command = ((command[0] as u16) << 8) | (command[1] as u16);

        // Handle register comparison tests if present
        if (i_command & 0x00F0) != 0 {
            let mut b_test_value = (i_command & Self::CMD_DVD_TEST_VALUE) != 0;
            let i_test = i_command & 0x0070;

            let (i_cr1, i_cr2): (u8, u16) = match i_command >> 12 {
                3 | 4 | 5 => {
                    b_test_value = false;
                    (command[6], command[7] as u16)
                }
                6 | 7 => {
                    if ((command[1] >> 4) & 0x07) == 0 {
                        (command[4], ((command[6] as u16) << 8) | (command[7] as u16))
                    } else {
                        (command[5], ((command[6] as u16) << 8) | (command[7] as u16))
                    }
                }
                _ => (command[3], ((command[4] as u16) << 8) | (command[5] as u16)),
            };

            let i_value = if b_test_value {
                i_cr2
            } else {
                self.get_prm(i_cr2 as usize)
            };
            let lhs = self.get_prm(i_cr1 as usize);

            let test_passed = match i_test {
                Self::CMD_DVD_IF_GPREG_EQUAL => {
                    self.log_debug(format!(
                        "IF {} EQUALS {}",
                        self.get_reg_type_name(false, i_cr1 as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs == i_value
                }
                Self::CMD_DVD_IF_GPREG_NOT_EQUAL => {
                    self.log_debug(format!(
                        "IF {} NOT EQUALS {}",
                        self.get_reg_type_name(false, i_cr1 as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs != i_value
                }
                Self::CMD_DVD_IF_GPREG_INF => {
                    self.log_debug(format!(
                        "IF {} < {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs < i_value
                }
                Self::CMD_DVD_IF_GPREG_INF_EQUAL => {
                    self.log_debug(format!(
                        "IF {} <= {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs <= i_value
                }
                Self::CMD_DVD_IF_GPREG_AND => {
                    self.log_debug(format!(
                        "IF {} & {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    (lhs & i_value) != 0
                }
                Self::CMD_DVD_IF_GPREG_SUP => {
                    self.log_debug(format!(
                        "IF {} > {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs > i_value
                }
                Self::CMD_DVD_IF_GPREG_SUP_EQUAL => {
                    self.log_debug(format!(
                        "IF {} >= {}",
                        self.get_reg_type_name(false, command[3] as u16),
                        self.get_reg_type_name(b_test_value, i_value)
                    ));
                    lhs >= i_value
                }
                _ => true,
            };

            if !test_passed {
                return false;
            }
        }

        // Strip condition bits
        i_command &= 0xFF0F;

        match i_command {
            Self::CMD_DVD_NOP | Self::CMD_DVD_NOP2 => {
                self.log_debug("NOP".to_string());
                false
            }
            Self::CMD_DVD_BREAK => {
                self.log_debug("Break".to_string());
                false
            }
            Self::CMD_DVD_GOTO_LINE => {
                let line = ((command[6] as u16) << 8) | (command[7] as u16);
                self.log_debug(format!("GotoLine ({line})"));
                false
            }
            Self::CMD_DVD_JUMP_TT => {
                let i_title = command[5];
                self.log_debug(format!("JumpTT {i_title}"));
                if let Some((seg_id, chap_id)) =
                    vm.browse_codec_private(MATROSKA_CHAPTER_CODEC_DVD, &|data| {
                        Self::match_title_number(data, i_title)
                    })
                {
                    if let Some((cell_seg, cell_chap)) = vm.browse_chapter_codec_private(
                        seg_id,
                        chap_id,
                        MATROSKA_CHAPTER_CODEC_DVD,
                        &|data| Self::match_cell_number(data, 1),
                    ) {
                        vm.jump_to(cell_seg, cell_chap);
                        return true;
                    }
                }
                false
            }
            Self::CMD_DVD_CALLSS_VTSM1 => {
                self.log_debug("CallSS".to_string());
                if ((command[6] & 0xC0) >> 6) == 0 {
                    let p_type = command[5] & 0x0F;
                    if let Some((seg_id, chap_id)) =
                        vm.browse_codec_private(MATROSKA_CHAPTER_CODEC_DVD, &|data| {
                            Self::match_pgc_type(data, p_type)
                        })
                    {
                        if let Some((cell_seg, cell_chap)) = vm.browse_chapter_codec_private(
                            seg_id,
                            chap_id,
                            MATROSKA_CHAPTER_CODEC_DVD,
                            &|data| Self::match_cell_number(data, 1),
                        ) {
                            vm.jump_to(cell_seg, cell_chap);
                            return true;
                        }
                    }
                }
                false
            }
            Self::CMD_DVD_JUMP_SS => {
                self.log_debug("JumpSS".to_string());
                match (command[5] & 0xC0) >> 6 {
                    1 => {
                        let p_type = command[5] & 0x0F;
                        if let Some((seg_id, _)) =
                            vm.browse_codec_private(MATROSKA_CHAPTER_CODEC_DVD, &|data| {
                                Self::match_is_vmg(data)
                            })
                        {
                            if let Some((target_seg, target_chap)) = vm
                                .browse_segment_codec_private(
                                    seg_id,
                                    MATROSKA_CHAPTER_CODEC_DVD,
                                    &|data| Self::match_pgc_type(data, p_type),
                                )
                            {
                                vm.jump_to(target_seg, target_chap);
                                return true;
                            }
                        }
                        false
                    }
                    2 => {
                        let p_type = command[5] & 0x0F;
                        let i_vts = command[4];
                        let i_title = command[3];
                        if let Some((seg_id, chap_id)) =
                            vm.browse_codec_private(MATROSKA_CHAPTER_CODEC_DVD, &|data| {
                                Self::match_vtsm_number(data, i_vts)
                            })
                        {
                            if vm
                                .browse_chapter_codec_private(
                                    seg_id,
                                    chap_id,
                                    MATROSKA_CHAPTER_CODEC_DVD,
                                    &|data| Self::match_title_number(data, i_title),
                                )
                                .is_some()
                            {
                                if let Some((target_seg, target_chap)) = vm
                                    .browse_segment_codec_private(
                                        seg_id,
                                        MATROSKA_CHAPTER_CODEC_DVD,
                                        &|data| Self::match_pgc_type(data, p_type),
                                    )
                                {
                                    vm.jump_to(target_seg, target_chap);
                                    return true;
                                }
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            Self::CMD_DVD_JUMPVTS_PTT => {
                let i_title = command[5];
                let i_ptt = command[3];
                self.log_debug(format!("JumpVTS Title ({i_title}) PTT ({i_ptt})"));
                if let Some(curr_seg) = vm.get_current_vsegment() {
                    if let Some((dom_seg, dom_chap)) = vm.browse_segment_codec_private(
                        curr_seg,
                        MATROSKA_CHAPTER_CODEC_DVD,
                        &|data| Self::match_is_domain(data),
                    ) {
                        let curr_title = vm.chapter_title_number(dom_seg, dom_chap);
                        if curr_title > 0 {
                            if let Some((vts_seg, vts_chap)) =
                                vm.browse_codec_private(MATROSKA_CHAPTER_CODEC_DVD, &|data| {
                                    Self::match_vts_number(data, curr_title as u16)
                                })
                            {
                                if let Some((tt_seg, tt_chap)) = vm.browse_chapter_codec_private(
                                    vts_seg,
                                    vts_chap,
                                    MATROSKA_CHAPTER_CODEC_DVD,
                                    &|data| Self::match_title_number(data, i_title),
                                ) {
                                    if let Some((ptt_seg, ptt_chap)) = vm
                                        .browse_chapter_codec_private(
                                            tt_seg,
                                            tt_chap,
                                            MATROSKA_CHAPTER_CODEC_DVD,
                                            &|data| Self::match_chapter_number(data, i_ptt),
                                        )
                                    {
                                        vm.jump_to(ptt_seg, ptt_chap);
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                }
                false
            }
            Self::CMD_DVD_SET_GPRMMD => {
                let reg = (((command[4] as usize) << 8) | (command[5] as usize)) & 0x0F;
                let val = ((command[2] as u16) << 8) | (command[3] as u16);
                self.log_debug(format!("Set GPRMMD [{reg}]={val}"));
                let _ = self.set_gprm(reg, val);
                false
            }
            Self::CMD_DVD_LINKPGCN => {
                let i_pgcn = ((command[6] as u16) << 8) | (command[7] as u16);
                self.log_debug(format!("Link PGCN({i_pgcn})"));
                if let Some(curr_seg) = vm.get_current_vsegment() {
                    if let Some((target_seg, target_chap)) = vm.browse_segment_codec_private(
                        curr_seg,
                        MATROSKA_CHAPTER_CODEC_DVD,
                        &|data| Self::match_pgc_number(data, i_pgcn),
                    ) {
                        vm.jump_to(target_seg, target_chap);
                        return true;
                    }
                }
                false
            }
            Self::CMD_DVD_LINKCN => {
                let i_cn = command[7];
                self.log_debug(format!("LinkCN (cell {i_cn})"));
                if let Some(curr_seg) = vm.get_current_vsegment() {
                    if let Some(curr_chap) = vm.get_current_vchapter(curr_seg) {
                        if let Some((target_seg, target_chap)) = vm.browse_chapter_codec_private(
                            curr_seg,
                            curr_chap,
                            MATROSKA_CHAPTER_CODEC_DVD,
                            &|data| Self::match_cell_number(data, i_cn),
                        ) {
                            vm.jump_to(target_seg, target_chap);
                            return true;
                        }
                    }
                }
                false
            }
            Self::CMD_DVD_SET_HL_BTNN1 | Self::CMD_DVD_SET_HL_BTNN2 => {
                let btn = command[4] as u16;
                self.log_debug(format!("SetHL_BTN ({btn})"));
                let _ = self.set_sprm(0x88, btn);
                false
            }
            Self::CMD_DVD_SET_HL_BTNN_LINKPGCN1 | Self::CMD_DVD_SET_HL_BTNN_LINKPGCN2 => {
                let btn = ((command[4] >> 2) & 0x3F) as u16;
                if btn != 0 {
                    let _ = self.set_sprm(0x88, btn);
                }
                let i_pgcn = ((command[6] as u16) << 8) | (command[7] as u16);
                if let Some(curr_seg) = vm.get_current_vsegment() {
                    if let Some((target_seg, target_chap)) = vm.browse_segment_codec_private(
                        curr_seg,
                        MATROSKA_CHAPTER_CODEC_DVD,
                        &|data| Self::match_pgc_number(data, i_pgcn),
                    ) {
                        vm.jump_to(target_seg, target_chap);
                        return true;
                    }
                }
                false
            }
            Self::CMD_DVD_SET_HL_BTNN_LINKCN => {
                let btn = ((command[4] >> 2) & 0x3F) as u16;
                if btn != 0 {
                    let _ = self.set_sprm(0x88, btn);
                }
                let i_cn = command[7];
                if let Some(curr_seg) = vm.get_current_vsegment() {
                    if let Some(curr_chap) = vm.get_current_vchapter(curr_seg) {
                        if let Some((target_seg, target_chap)) = vm.browse_chapter_codec_private(
                            curr_seg,
                            curr_chap,
                            MATROSKA_CHAPTER_CODEC_DVD,
                            &|data| Self::match_cell_number(data, i_cn),
                        ) {
                            vm.jump_to(target_seg, target_chap);
                            return true;
                        }
                    }
                }
                false
            }
            Self::CMD_DVD_MOV_SPREG_PREG => {
                let dst = (command[3] & 0x0F) as usize;
                let src = command[5] as usize;
                let val = self.get_prm(src);
                let _ = self.set_gprm(dst, val);
                false
            }
            Self::CMD_DVD_GPREG_MOV_VALUE => {
                let dst = (command[3] & 0x0F) as usize;
                let val = ((command[4] as u16) << 8) | (command[5] as u16);
                let _ = self.set_gprm(dst, val);
                false
            }
            Self::CMD_DVD_SUB_GPREG => {
                let dst = (command[3] & 0x0F) as usize;
                let val = ((command[4] as u16) << 8) | (command[5] as u16);
                let cur = self.get_gprm(dst);
                let _ = self.set_gprm(dst, cur.wrapping_sub(val));
                false
            }
            Self::CMD_DVD_MULT_GPREG => {
                let dst = (command[3] & 0x0F) as usize;
                let val = ((command[4] as u16) << 8) | (command[5] as u16);
                let cur = self.get_gprm(dst);
                let _ = self.set_gprm(dst, cur.wrapping_mul(val));
                false
            }
            Self::CMD_DVD_GPREG_DIV_VALUE => {
                let dst = (command[3] & 0x0F) as usize;
                let val = ((command[4] as u16) << 8) | (command[5] as u16);
                if val != 0 {
                    let cur = self.get_gprm(dst);
                    let _ = self.set_gprm(dst, cur / val);
                }
                false
            }
            Self::CMD_DVD_GPREG_AND_VALUE => {
                let dst = (command[3] & 0x0F) as usize;
                let val = ((command[4] as u16) << 8) | (command[5] as u16);
                let cur = self.get_gprm(dst);
                let _ = self.set_gprm(dst, cur & val);
                false
            }
            Self::CMD_DVD_SET_STREAM => {
                // Audio (byte 2), subpic (byte 3), angle (byte 4) when flag bit 0x80 is set
                if (command[2] & 0x80) != 0 {
                    let _ = self.set_sprm(0x81, (command[2] & 0x07) as u16);
                }
                if (command[3] & 0x80) != 0 {
                    let _ = self.set_sprm(0x82, (command[3] & 0x7F) as u16);
                }
                if (command[4] & 0x80) != 0 {
                    let _ = self.set_sprm(0x83, (command[4] & 0x0F) as u16);
                }
                false
            }
            _ => {
                self.log_debug(format!(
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
                false
            }
        }
    }

    pub fn process_nav_action(&mut self, vm: &mut dyn ChapterCodecVm, button: u16) -> bool {
        let btn_ns = self.pci_packet.hli.hl_gi.btn_ns as u16;
        let max_buttons = self.pci_packet.hli.btnit.len() as u16;

        if button == 0 || button > btn_ns || button > max_buttons {
            return false;
        }

        let _ = self.set_sprm(0x88, button);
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

    pub fn handle_key_event(&mut self, vm: &mut dyn ChapterCodecVm, key: NavigationKey) -> bool {
        let curr_button = self.get_sprm(0x88);
        let btn_ns = self.pci_packet.hli.hl_gi.btn_ns as u16;
        let max_buttons = self.pci_packet.hli.btnit.len() as u16;

        if curr_button == 0 || curr_button > btn_ns || curr_button > max_buttons {
            return false;
        }

        let button_ptr = self.pci_packet.hli.btnit[(curr_button - 1) as usize];
        match key {
            NavigationKey::Left => self.process_nav_action(vm, button_ptr.left as u16),
            NavigationKey::Right => self.process_nav_action(vm, button_ptr.right as u16),
            NavigationKey::Up => self.process_nav_action(vm, button_ptr.up as u16),
            NavigationKey::Down => self.process_nav_action(vm, button_ptr.down as u16),
            NavigationKey::Ok => {
                self.interpret(vm, MatroskaChapterProcessTime::During, &button_ptr.cmd.bytes)
            }
            NavigationKey::Menu | NavigationKey::Popup => false,
        }
    }

    pub fn handle_mouse_pressed(&mut self, vm: &mut dyn ChapterCodecVm, x: u32, y: u32) {
        let btn_count = (self.pci_packet.hli.hl_gi.btn_ns as usize)
            .min(self.pci_packet.hli.btnit.len());

        let mut best: u16 = 0;
        let mut dist: u32 = u32::MAX;

        for button in 1..=btn_count {
            let button_ptr = self.pci_packet.hli.btnit[button - 1];
            let xs = button_ptr.x_start as u32;
            let xe = button_ptr.x_end as u32;
            let ys = button_ptr.y_start as u32;
            let ye = button_ptr.y_end as u32;

            if x >= xs && x <= xe && y >= ys && y <= ye {
                let mx = ((xs + xe) / 2) as i64;
                let my = ((ys + ye) / 2) as i64;
                let dx = mx - (x as i64);
                let dy = my - (y as i64);
                let d = ((dx * dx) + (dy * dy)) as u32;
                if d < dist {
                    dist = d;
                    best = button as u16;
                }
            }
        }

        if best == 0 {
            return;
        }

        let button_ptr = self.pci_packet.hli.btnit[(best - 1) as usize];
        let curr_button = self.get_sprm(0x88);

        self.log_debug(format!("Clicked button {best}"));
        let _ = self.set_sprm(0x88, best);
        let _ = self.interpret(vm, MatroskaChapterProcessTime::During, &button_ptr.cmd.bytes);
        self.log_debug(format!("Processed button {best}"));

        if best != curr_button {
            let mut spu_hl = VlcSpuHighlight {
                x_start: button_ptr.x_start as i32,
                y_start: button_ptr.y_start as i32,
                x_end: button_ptr.x_end as i32,
                y_end: button_ptr.y_end as i32,
                palette: [[0; 4]; 4],
            };

            let palette = if button_ptr.btn_coln != 0 && (button_ptr.btn_coln as usize) <= 3 {
                self.pci_packet.hli.btn_colit.btn_coli[(button_ptr.btn_coln - 1) as usize][1]
            } else {
                0
            };

            for i in 0..4 {
                let yuv: u32 = 0xFF;
                let mut alpha = ((palette >> (i * 4)) & 0x0F) as u8;
                alpha = if alpha == 0x0F { 0xFF } else { alpha << 4 };

                spu_hl.palette[i][0] = ((yuv >> 16) & 0xFF) as u8;
                spu_hl.palette[i][1] = (yuv & 0xFF) as u8;
                spu_hl.palette[i][2] = ((yuv >> 8) & 0xFF) as u8;
                spu_hl.palette[i][3] = alpha;
            }

            vm.set_highlight(&spu_hl);
        }
    }

    /// Parses a raw 1051-byte PCI navigation packet into `self.pci_packet`.
    pub fn set_pci(&mut self, data: &[u8]) {
        if data.len() < PCI_RAW_SIZE {
            return;
        }

        let mut bs = BitReader::new(data);
        let mut pci = Pci::default();

        let Some(lbn) = bs.read_bits(32) else { return };
        let Some(cat) = bs.read_bits(16) else { return };
        pci.pci_gi.nv_pck_lbn = lbn;
        pci.pci_gi.vobu_cat = cat as u16;
        if !bs.skip(16) || !bs.skip(7) {
            return;
        }

        let Some(b0) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.video_pres_mode_change = b0;
        let Some(b1) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.karaoke_audio_pres_mode_change = b1;
        let Some(b2) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.angle_change = b2;
        let Some(b3) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.subpic_stream_change = b3;
        let Some(b4) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.audio_stream_change = b4;
        let Some(b5) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.pause_on = b5;
        let Some(b6) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.still_off = b6;
        let Some(b7) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.button_select_or_activate = b7;
        let Some(b8) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.resume = b8;

        let Some(b9) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.chapter_menu_call = b9;
        let Some(b10) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.angle_menu_call = b10;
        let Some(b11) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.audio_menu_call = b11;
        let Some(b12) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.subpic_menu_call = b12;
        let Some(b13) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.root_menu_call = b13;
        let Some(b14) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.title_menu_call = b14;
        let Some(b15) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.backward_scan = b15;
        let Some(b16) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.forward_scan = b16;

        let Some(b17) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.next_pg_search = b17;
        let Some(b18) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.prev_or_top_pg_search = b18;
        let Some(b19) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.time_or_chapter_search = b19;
        let Some(b20) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.go_up = b20;
        let Some(b21) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.stop = b21;
        let Some(b22) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.title_play = b22;
        let Some(b23) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.chapter_search_or_play = b23;
        let Some(b24) = bs.read_bit() else { return };
        pci.pci_gi.vobu_uop_ctl.title_or_time_play = b24;

        let Some(s_ptm) = bs.read_bits(32) else { return };
        let Some(e_ptm) = bs.read_bits(32) else { return };
        let Some(se_e_ptm) = bs.read_bits(32) else { return };
        pci.pci_gi.vobu_s_ptm = s_ptm;
        pci.pci_gi.vobu_e_ptm = e_ptm;
        pci.pci_gi.vobu_se_e_ptm = se_e_ptm;

        let Some(hour) = bs.read_bits(8) else { return };
        let Some(minute) = bs.read_bits(8) else { return };
        let Some(second) = bs.read_bits(8) else { return };
        let Some(frame_u) = bs.read_bits(8) else { return };
        pci.pci_gi.e_eltm = DvdTime {
            hour: hour as u8,
            minute: minute as u8,
            second: second as u8,
            frame_u: frame_u as u8,
        };

        for slot in &mut pci.pci_gi.vobu_isrc {
            let Some(byte) = bs.read_bits(8) else { return };
            *slot = byte as u8;
        }

        for slot in &mut pci.nsml_agli.nsml_agl_dsta {
            let Some(dsta) = bs.read_bits(32) else { return };
            *slot = dsta;
        }

        let Some(hli_ss) = bs.read_bits(16) else { return };
        let Some(hli_s_ptm) = bs.read_bits(32) else { return };
        let Some(hli_e_ptm) = bs.read_bits(32) else { return };
        let Some(btn_se_e_ptm) = bs.read_bits(32) else { return };
        pci.hli.hl_gi.hli_ss = hli_ss as u16;
        pci.hli.hl_gi.hli_s_ptm = hli_s_ptm;
        pci.hli.hl_gi.hli_e_ptm = hli_e_ptm;
        pci.hli.hl_gi.btn_se_e_ptm = btn_se_e_ptm;

        if !bs.skip(2) {
            return;
        }
        let Some(btngr_ns) = bs.read_bits(2) else { return };
        if !bs.skip(1) {
            return;
        }
        let Some(btngr1) = bs.read_bits(3) else { return };
        if !bs.skip(1) {
            return;
        }
        let Some(btngr2) = bs.read_bits(3) else { return };
        if !bs.skip(1) {
            return;
        }
        let Some(btngr3) = bs.read_bits(3) else { return };
        let Some(btn_ofn) = bs.read_bits(8) else { return };
        let Some(btn_ns) = bs.read_bits(8) else { return };
        let Some(nsl_btn_ns) = bs.read_bits(8) else { return };
        if !bs.skip(8) {
            return;
        }
        let Some(fosl_btnn) = bs.read_bits(8) else { return };
        let Some(foac_btnn) = bs.read_bits(8) else { return };

        pci.hli.hl_gi.btngr_ns = btngr_ns as u8;
        pci.hli.hl_gi.btngr1_dsp_ty = btngr1 as u8;
        pci.hli.hl_gi.btngr2_dsp_ty = btngr2 as u8;
        pci.hli.hl_gi.btngr3_dsp_ty = btngr3 as u8;
        pci.hli.hl_gi.btn_ofn = btn_ofn as u8;
        pci.hli.hl_gi.btn_ns = btn_ns as u8;
        pci.hli.hl_gi.nsl_btn_ns = nsl_btn_ns as u8;
        pci.hli.hl_gi.fosl_btnn = fosl_btnn as u8;
        pci.hli.hl_gi.foac_btnn = foac_btnn as u8;

        for row in &mut pci.hli.btn_colit.btn_coli {
            for col in row {
                let Some(val) = bs.read_bits(32) else { return };
                *col = val;
            }
        }

        for btn in &mut pci.hli.btnit {
            let Some(btn_coln) = bs.read_bits(2) else { return };
            let Some(x_start) = bs.read_bits(10) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(x_end) = bs.read_bits(10) else { return };
            let Some(auto_action_mode) = bs.read_bits(2) else { return };
            let Some(y_start) = bs.read_bits(10) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(y_end) = bs.read_bits(10) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(up) = bs.read_bits(6) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(down) = bs.read_bits(6) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(left) = bs.read_bits(6) else { return };
            if !bs.skip(2) {
                return;
            }
            let Some(right) = bs.read_bits(6) else { return };

            let mut cmd_bytes = [0u8; COMMAND_DATA_SIZE];
            for b in &mut cmd_bytes {
                let Some(val) = bs.read_bits(8) else { return };
                *b = val as u8;
            }

            *btn = BtnI {
                btn_coln: btn_coln as u8,
                x_start: x_start as u16,
                x_end: x_end as u16,
                up: up as u8,
                auto_action_mode: auto_action_mode as u8,
                y_start: y_start as u16,
                y_end: y_end as u16,
                down: down as u8,
                left: left as u8,
                right: right as u8,
                cmd: VmCmd { bytes: cmd_bytes },
            };
        }

        if !bs.skip(8 * 189) {
            return;
        }

        self.pci_packet = pci;
    }

    // Callbacks when browsing inside CodecPrivate

    pub fn match_is_domain(data: &dyn ChapterCodecCmds) -> bool {
        data.private_data()
            .is_some_and(|buf| !buf.is_empty() && buf[0] == MATROSKA_DVD_LEVEL_SS)
    }

    pub fn match_is_vmg(data: &dyn ChapterCodecCmds) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 2 && buf[0] == MATROSKA_DVD_LEVEL_SS && buf[1] == 0xC0
        })
    }

    pub fn match_vts_number(data: &dyn ChapterCodecCmds, i_title: u16) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 4
                && buf[0] == MATROSKA_DVD_LEVEL_SS
                && buf[1] == 0x80
                && (((buf[2] as u16) << 8) + (buf[3] as u16)) == i_title
        })
    }

    pub fn match_vtsm_number(data: &dyn ChapterCodecCmds, i_title: u8) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 4
                && buf[0] == MATROSKA_DVD_LEVEL_SS
                && buf[1] == 0x40
                && buf[3] == i_title
        })
    }

    pub fn match_title_number(data: &dyn ChapterCodecCmds, i_title: u8) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 4
                && buf[0] == MATROSKA_DVD_LEVEL_TT
                && (((buf[1] as u16) << 8) + (buf[2] as u16)) == (i_title as u16)
        })
    }

    pub fn match_pgc_type(data: &dyn ChapterCodecCmds, i_pgc: u8) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 8 && buf[0] == MATROSKA_DVD_LEVEL_PGC && (buf[3] & 0x0F) == i_pgc
        })
    }

    pub fn match_pgc_number(data: &dyn ChapterCodecCmds, i_pgc_n: u16) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 8
                && buf[0] == MATROSKA_DVD_LEVEL_PGC
                && (((buf[1] as u16) << 8) + (buf[2] as u16)) == i_pgc_n
        })
    }

    pub fn match_chapter_number(data: &dyn ChapterCodecCmds, i_ptt: u8) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 2 && buf[0] == MATROSKA_DVD_LEVEL_PTT && buf[1] == i_ptt
        })
    }

    pub fn match_cell_number(data: &dyn ChapterCodecCmds, i_cell_n: u8) -> bool {
        data.private_data().is_some_and(|buf| {
            buf.len() >= 5 && buf[0] == MATROSKA_DVD_LEVEL_CN && buf[3] == i_cell_n
        })
    }
}

/// DVD chapter codec wrapper (`dvd_chapter_codec_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvdChapterCodec {
    pub base: ChapterCodecCmdsBase,
}

impl Default for DvdChapterCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl DvdChapterCodec {
    pub fn new() -> Self {
        Self {
            base: ChapterCodecCmdsBase::new(MATROSKA_CHAPTER_CODEC_DVD),
        }
    }

    pub fn enter(
        &self,
        vm: &mut dyn ChapterCodecVm,
        interpretor: &mut DvdCommandInterpretor,
    ) -> bool {
        self.enter_leave_helper(
            "Matroska DVD enter command",
            &self.base.enter_cmds,
            MatroskaChapterProcessTime::Before,
            vm,
            interpretor,
        )
    }

    pub fn leave(
        &self,
        vm: &mut dyn ChapterCodecVm,
        interpretor: &mut DvdCommandInterpretor,
    ) -> bool {
        self.enter_leave_helper(
            "Matroska DVD leave command",
            &self.base.leave_cmds,
            MatroskaChapterProcessTime::After,
            vm,
            interpretor,
        )
    }

    pub fn enter_leave_helper(
        &self,
        str_diag: &str,
        commands: &[Vec<u8>],
        process_time: MatroskaChapterProcessTime,
        vm: &mut dyn ChapterCodecVm,
        interpretor: &mut DvdCommandInterpretor,
    ) -> bool {
        let mut f_result = false;
        for cmd_block in commands {
            if !cmd_block.is_empty() {
                let count = (cmd_block[0] as usize).min((cmd_block.len() - 1) >> 3);
                for idx in 0..count {
                    let start = 1 + idx * COMMAND_DATA_SIZE;
                    let end = start + COMMAND_DATA_SIZE;
                    interpretor.log_debug(str_diag.to_string());
                    f_result |= interpretor.interpret(vm, process_time, &cmd_block[start..end]);
                }
            }
        }
        f_result
    }
}

impl ChapterCodecCmds for DvdChapterCodec {
    fn codec_id(&self) -> ChapterCodecId {
        self.base.codec_id
    }

    fn private_data(&self) -> Option<&[u8]> {
        self.base.private_data.as_deref()
    }

    fn get_codec_name(&self, f_for_title: bool) -> String {
        let Some(p_data) = self.base.private_data.as_deref() else {
            return String::new();
        };
        if p_data.len() < 3 {
            return String::new();
        }
        if p_data[0] == MATROSKA_DVD_LEVEL_LU {
            return format!(
                "---  DVD Menu ({}{})  ---",
                p_data[1] as char, p_data[2] as char
            );
        }
        if p_data[0] == MATROSKA_DVD_LEVEL_SS && f_for_title {
            if p_data[1] == 0x00 {
                return "First Played".to_string();
            } else if p_data[1] == 0xC0 {
                return "Video Manager".to_string();
            } else if p_data[1] == 0x80 && p_data.len() > 3 {
                let i_title = ((p_data[2] as u16) << 8) + (p_data[3] as u16);
                return format!("----- Title {i_title} -----");
            }
        }
        String::new()
    }

    fn get_title_number(&self) -> i16 {
        if let Some(p_data) = self.base.private_data.as_deref() {
            if p_data.len() > 3 && p_data[0] == MATROSKA_DVD_LEVEL_SS {
                return (((p_data[2] as u16) << 8) + (p_data[3] as u16)) as i16;
            }
        }
        -1
    }
}

/// Upstream C++ symbol aliases.
pub type dvd_command_interpretor_c = DvdCommandInterpretor;
pub type dvd_chapter_codec_c = DvdChapterCodec;

#[cfg(test)]
mod tests {
    use super::*;

    struct MockChapter {
        id: usize,
        title_number: i16,
        codec: DvdChapterCodec,
    }

    struct MockVm {
        current_seg: Option<usize>,
        current_chap: Option<usize>,
        chapters: Vec<(usize, MockChapter)>,
        jumped_to: Option<(usize, usize)>,
        highlights: Vec<VlcSpuHighlight>,
    }

    impl MockVm {
        fn new() -> Self {
            Self {
                current_seg: Some(0),
                current_chap: Some(0),
                chapters: Vec::new(),
                jumped_to: None,
                highlights: Vec::new(),
            }
        }
    }

    impl ChapterCodecVm for MockVm {
        fn get_current_vsegment(&self) -> Option<usize> {
            self.current_seg
        }

        fn get_current_vchapter(&self, segment_id: usize) -> Option<usize> {
            if self.current_seg == Some(segment_id) {
                self.current_chap
            } else {
                None
            }
        }

        fn find_vchapter(&self, _find_uid: ChapterUid) -> Option<(usize, usize)> {
            None
        }

        fn jump_to(&mut self, segment_id: usize, chapter_id: usize) {
            self.jumped_to = Some((segment_id, chapter_id));
        }

        fn browse_codec_private(
            &self,
            codec_id: ChapterCodecId,
            matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
        ) -> Option<(usize, usize)> {
            self.chapters.iter().find_map(|(seg, ch)| {
                if ch.codec.codec_id() == codec_id && matcher(&ch.codec) {
                    Some((*seg, ch.id))
                } else {
                    None
                }
            })
        }

        fn browse_segment_codec_private(
            &self,
            segment_id: usize,
            codec_id: ChapterCodecId,
            matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
        ) -> Option<(usize, usize)> {
            self.chapters.iter().find_map(|(seg, ch)| {
                if *seg == segment_id && ch.codec.codec_id() == codec_id && matcher(&ch.codec) {
                    Some((*seg, ch.id))
                } else {
                    None
                }
            })
        }

        fn browse_chapter_codec_private(
            &self,
            segment_id: usize,
            chapter_id: usize,
            codec_id: ChapterCodecId,
            matcher: &dyn Fn(&dyn ChapterCodecCmds) -> bool,
        ) -> Option<(usize, usize)> {
            self.chapters.iter().find_map(|(seg, ch)| {
                if *seg == segment_id
                    && ch.id >= chapter_id
                    && ch.codec.codec_id() == codec_id
                    && matcher(&ch.codec)
                {
                    Some((*seg, ch.id))
                } else {
                    None
                }
            })
        }

        fn chapter_title_number(&self, segment_id: usize, chapter_id: usize) -> i16 {
            self.chapters
                .iter()
                .find(|(seg, ch)| *seg == segment_id && ch.id == chapter_id)
                .map(|(_, ch)| ch.title_number)
                .unwrap_or(-1)
        }

        fn set_highlight(&mut self, highlight: &VlcSpuHighlight) {
            self.highlights.push(*highlight);
        }
    }

    #[test]
    fn register_defaults_bounds_and_formatting() {
        let mut interp = DvdCommandInterpretor::new();

        assert_eq!(interp.get_sprm(0x81), 15);
        assert_eq!(interp.get_sprm(0x82), 62);
        assert_eq!(interp.get_sprm(0x83), 1);
        assert_eq!(interp.get_sprm(0x84), 1);
        assert_eq!(interp.get_sprm(0x87), 1);
        assert_eq!(interp.get_sprm(0x88), 1);
        assert_eq!(interp.get_sprm(0x90), 0xFFFF);
        assert_eq!(interp.get_sprm(0x92), 0xFFFF);
        assert_eq!(interp.get_sprm(0x95), 0);
        assert_eq!(interp.get_prm(256), 0);

        assert!(interp.set_gprm(3, 42));
        assert!(!interp.set_gprm(16, 99));
        assert_eq!(interp.get_gprm(3), 42);

        // SPRM 0x80, 0x8C, and >= 0x8E are read-only
        assert!(!interp.set_sprm(0x80, 1));
        assert!(!interp.set_sprm(0x8C, 1));
        assert!(!interp.set_sprm(0x8E, 1));
        assert!(interp.set_sprm(0x88, 5));
        assert_eq!(interp.get_sprm(0x88), 5);

        assert_eq!(interp.get_reg_type_name(true, 7), "value (00007)");
        assert_eq!(interp.get_reg_type_name(false, 3), "GPreg[00003] (00042)");
        assert_eq!(
            interp.get_reg_type_name(false, 0x88),
            "SPreg[00136] (00005)"
        );
    }

    #[test]
    fn interpret_arithmetic_and_conditional_commands() {
        let mut interp = DvdCommandInterpretor::new();
        let mut vm = MockVm::new();

        // GPRM[1] = 10
        assert!(!interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::Before,
            &[0x71, 0x00, 0x00, 0x01, 0x00, 10, 0x00, 0x00],
        ));
        assert_eq!(interp.get_gprm(1), 10);

        // GPRM[1] *= 3 => 30
        interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            &[0x75, 0x00, 0x00, 0x01, 0x00, 3, 0x00, 0x00],
        );
        assert_eq!(interp.get_gprm(1), 30);

        // GPRM[1] /= 2 => 15
        interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            &[0x76, 0x00, 0x00, 0x01, 0x00, 2, 0x00, 0x00],
        );
        assert_eq!(interp.get_gprm(1), 15);

        // GPRM[1] &= 0x0B => 11
        interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            &[0x79, 0x00, 0x00, 0x01, 0x00, 0x0B, 0x00, 0x00],
        );
        assert_eq!(interp.get_gprm(1), 11);

        // Conditional: IF GPRM[1] == 99 THEN GPRM[1] -= 1 (false -> unchanged)
        interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            &[0x74, 0xA0, 0x00, 0x01, 0x00, 0x01, 0x00, 99],
        );
        assert_eq!(interp.get_gprm(1), 11);

        // Conditional: IF GPRM[1] == 11 THEN GPRM[1] -= 1 (true -> 10)
        interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            &[0x74, 0xA0, 0x00, 0x01, 0x00, 0x01, 0x00, 11],
        );
        assert_eq!(interp.get_gprm(1), 10);
    }

    #[test]
    fn pci_parse_mouse_click_and_key_navigation() {
        let mut interp = DvdCommandInterpretor::new();
        let mut vm = MockVm::new();
        let mut raw = vec![0u8; PCI_RAW_SIZE];

        // nv_pck_lbn = 0x12345678
        raw[0..4].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        // HLI starts at byte offset 4 + 2 + 2 + 4 + 12 + 4 + 32 + 36 = 96
        // hl_gi.hli_ss = 1 (offset 96..98), btn_ns = 2 (offset 113)
        raw[96..98].copy_from_slice(&1u16.to_be_bytes());
        raw[113] = 2;

        // btn_colit: 24 bytes starting at offset 118; set col[0][1] = 0x0000_F0F0
        raw[122..126].copy_from_slice(&0x0000_F0F0u32.to_be_bytes());

        // Button 1 at offset 142 (18 bytes per button):
        // bytes 142..145 (24 bits): btn_coln(2)=1, x_start(10)=100, zero(2)=0, x_end(10)=200
        let b1_x: u32 = (1 << 22) | (100 << 12) | 200;
        raw[142] = ((b1_x >> 16) & 0xFF) as u8;
        raw[143] = ((b1_x >> 8) & 0xFF) as u8;
        raw[144] = (b1_x & 0xFF) as u8;
        // bytes 145..148 (24 bits): auto_action_mode(2)=0, y_start(10)=50, zero(2)=0, y_end(10)=90
        let b1_y: u32 = (50 << 12) | 90;
        raw[145] = ((b1_y >> 16) & 0xFF) as u8;
        raw[146] = ((b1_y >> 8) & 0xFF) as u8;
        raw[147] = (b1_y & 0xFF) as u8;
        // bytes 148..152: up, down, left, right
        raw[148] = 0; // up
        raw[149] = 0; // down
        raw[150] = 0; // left
        raw[151] = 2; // right = 2

        // Button 2 at offset 160 (18 bytes per button):
        // bytes 160..163 (24 bits): btn_coln(2)=1, x_start(10)=300, zero(2)=0, x_end(10)=400
        let b2_x: u32 = (1 << 22) | (300 << 12) | 400;
        raw[160] = ((b2_x >> 16) & 0xFF) as u8;
        raw[161] = ((b2_x >> 8) & 0xFF) as u8;
        raw[162] = (b2_x & 0xFF) as u8;
        // bytes 163..166 (24 bits): auto_action_mode(2)=0, y_start(10)=50, zero(2)=0, y_end(10)=90
        let b2_y: u32 = (50 << 12) | 90;
        raw[163] = ((b2_y >> 16) & 0xFF) as u8;
        raw[164] = ((b2_y >> 8) & 0xFF) as u8;
        raw[165] = (b2_y & 0xFF) as u8;
        // bytes 170..178: cmd for button 2: GPRM[0] = 0x0077
        raw[170..178].copy_from_slice(&[0x71, 0x00, 0x00, 0x00, 0x00, 0x77, 0x00, 0x00]);

        interp.set_pci(&raw);
        assert_eq!(interp.pci_packet.pci_gi.nv_pck_lbn, 0x1234_5678);
        assert_eq!(interp.pci_packet.hli.hl_gi.btn_ns, 2);
        assert_eq!(interp.pci_packet.hli.btnit[0].x_start, 100);
        assert_eq!(interp.pci_packet.hli.btnit[0].x_end, 200);
        assert_eq!(interp.pci_packet.hli.btnit[1].x_start, 300);

        // Press RIGHT from button 1 -> moves SPRM 0x88 to 2
        interp.handle_key_event(&mut vm, NavigationKey::Right);
        assert_eq!(interp.get_sprm(0x88), 2);

        // Press OK -> executes button 2 command (GPRM[0] = 0x77)
        interp.handle_key_event(&mut vm, NavigationKey::Ok);
        assert_eq!(interp.get_gprm(0), 0x77);

        // Click button 1 -> switches SPRM 0x88 back to 1 and emits highlight
        interp.handle_mouse_pressed(&mut vm, 150, 70);
        assert_eq!(interp.get_sprm(0x88), 1);
        assert_eq!(vm.highlights.len(), 1);
        assert_eq!(vm.highlights[0].x_start, 100);
        assert_eq!(vm.highlights[0].x_end, 200);
    }

    #[test]
    fn matchers_and_chapter_codec_enter_leave() {
        let mut domain_codec = DvdChapterCodec::new();
        domain_codec
            .base
            .set_private(vec![MATROSKA_DVD_LEVEL_SS, 0x80, 0x00, 0x03]);
        assert!(DvdCommandInterpretor::match_is_domain(&domain_codec));
        assert!(!DvdCommandInterpretor::match_is_vmg(&domain_codec));
        assert!(DvdCommandInterpretor::match_vts_number(&domain_codec, 3));
        assert_eq!(domain_codec.get_title_number(), 3);
        assert_eq!(domain_codec.get_codec_name(true), "----- Title 3 -----");

        let mut lu_codec = DvdChapterCodec::new();
        lu_codec
            .base
            .set_private(vec![MATROSKA_DVD_LEVEL_LU, b'e', b'n']);
        assert_eq!(lu_codec.get_codec_name(false), "---  DVD Menu (en)  ---");

        // Packed enter command: count=1, SetGPRM[2]=0x0055
        lu_codec.base.add_command(
            MatroskaChapterProcessTime::Before,
            vec![1, 0x71, 0x00, 0x00, 0x02, 0x00, 0x55, 0x00, 0x00],
        );
        // Packed leave command: count=1, SetGPRM[2]=0x00AA
        lu_codec.base.add_command(
            MatroskaChapterProcessTime::After,
            vec![1, 0x71, 0x00, 0x00, 0x02, 0x00, 0xAA, 0x00, 0x00],
        );

        let mut interp = DvdCommandInterpretor::new();
        let mut vm = MockVm::new();
        assert!(!lu_codec.enter(&mut vm, &mut interp));
        assert_eq!(interp.get_gprm(2), 0x0055);
        assert!(!lu_codec.leave(&mut vm, &mut interp));
        assert_eq!(interp.get_gprm(2), 0x00AA);
    }
}
