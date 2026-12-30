//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_common.c`
//! (and matching declarations from `modules/packetizer/hxxx_common.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2001-2015 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), as distributed by VideoLAN.

use crate::prelude::*;

/// Intra frame flag (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Predicted frame flag (`BLOCK_FLAG_TYPE_P` / `VLC_FRAME_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// Bidirectional frame flag (`BLOCK_FLAG_TYPE_B` / `VLC_FRAME_FLAG_TYPE_B`).
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// Generic inter frame flag (`BLOCK_FLAG_TYPE_PB` / `VLC_FRAME_FLAG_TYPE_PB`).
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
/// Corrupted frame flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
/// Frame picture-type mask (`BLOCK_FLAG_TYPE_MASK` / `VLC_FRAME_FLAG_TYPE_MASK`).
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// Maximum buffered closed-caption payload size (`CC_MAX_DATA_SIZE` from `modules/codec/cc.h`).
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// 4-byte Annex-B NAL start code (`0x00 0x00 0x00 0x01`).
pub const ANNEXB_START_CODE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Minimal logger sink mirroring `struct vlc_logger` for `PacketizeXXC1`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLogger {
    pub errors: Vec<String>,
}

impl VlcLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn error(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Closed-caption channel descriptor (`decoder_cc_desc_t` from `include/vlc_codec.h`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct DecoderCcDesc {
    /// CEA-608 channels bitmap.
    pub i_608_channels: u8,
    /// CEA-708 channels bitmap.
    pub i_708_channels: u64,
    /// Reorder depth (`-1` for no reorder, `4` for reordered GA94/RAW CC).
    pub i_reorder_depth: i32,
}

pub type decoder_cc_desc_t = DecoderCcDesc;

/// Closed-caption payload container format (`enum cc_payload_type_e`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum CcPayloadType {
    #[default]
    None,
    Raw,
    Ga94,
    Dvd,
    ReplayTv,
    Scte20,
    Cdp,
}

pub type cc_payload_type_e = CcPayloadType;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
enum Cea708PktState {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
struct Cea708State {
    pktsize: u8,
    seq: u8,
    sid_bs: u8,
    state: Cea708PktState,
}

/// Closed-caption extraction buffer (`cc_data_t` from `modules/codec/cc.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcData {
    pub i_708_channels: u64,
    pub i_608_channels: u8,
    pub b_reorder: bool,
    cea708: Cea708State,
    pub i_payload_type: CcPayloadType,
    pub i_payload_other_count: i32,
    pub data: Vec<u8>,
}

impl Default for CcData {
    fn default() -> Self {
        Self::new()
    }
}

impl CcData {
    pub fn new() -> Self {
        Self {
            i_708_channels: 0,
            i_608_channels: 0,
            b_reorder: false,
            cea708: Cea708State::default(),
            i_payload_type: CcPayloadType::None,
            i_payload_other_count: 0,
            data: Vec::new(),
        }
    }

    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708.state = Cea708PktState::End;
    }

    fn probe_cea708_one_byte(&mut self, b_start: bool, cc: u8) {
        if b_start {
            let i_pkt_sequence = cc >> 6;
            if i_pkt_sequence > 0 && ((self.cea708.seq + 1) % 4) != i_pkt_sequence {
                self.cea708.pktsize = 0;
                self.cea708.seq = i_pkt_sequence;
                self.cea708.state = Cea708PktState::End;
            } else {
                self.cea708.seq = i_pkt_sequence;
                let pktsize = cc & 63;
                self.cea708.pktsize = if pktsize == 0 { 127 } else { pktsize * 2 - 1 };
                self.cea708.state = Cea708PktState::WaitBlockHeader;
            }
        } else if self.cea708.pktsize == 0 {
            self.cea708.state = Cea708PktState::End;
        } else if self.cea708.state != Cea708PktState::End {
            match self.cea708.state {
                Cea708PktState::WaitBlockHeader => {
                    let mut i_sid = cc >> 5;
                    self.cea708.sid_bs = cc & 0x1F;
                    if i_sid != 0x00 && self.cea708.sid_bs != 0 {
                        if i_sid != 0x07 {
                            i_sid -= 1;
                            let mask = 1u8 << i_sid;
                            self.i_708_channels |= u64::from(mask + (mask - 1));
                            self.cea708.state = Cea708PktState::InBlock;
                        } else if self.cea708.sid_bs < 2 {
                            self.cea708.state = Cea708PktState::End;
                        } else {
                            self.cea708.state = Cea708PktState::WaitExtBlockHeader;
                        }
                    } else {
                        self.cea708.state = Cea708PktState::End;
                    }
                }
                Cea708PktState::WaitExtBlockHeader => {
                    let mut i_extsid = cc & 0x3F;
                    if i_extsid >= 0x07 {
                        i_extsid -= 1;
                        let mask = 1u64 << i_extsid;
                        self.i_708_channels |= mask + (mask - 1);
                    }
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708PktState::WaitBlockHeader;
                    } else {
                        self.cea708.state = Cea708PktState::InBlock;
                    }
                }
                Cea708PktState::InBlock => {
                    self.cea708.sid_bs = self.cea708.sid_bs.saturating_sub(1);
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708PktState::WaitBlockHeader;
                    }
                }
                Cea708PktState::End => {}
            }

            self.cea708.pktsize = self.cea708.pktsize.saturating_sub(1);
            if self.cea708.pktsize == 0 {
                self.cea708.state = Cea708PktState::End;
            }
        }
    }

    fn probe_cea708(&mut self, i_field: u8, cc: [u8; 2]) {
        if i_field == 3 {
            self.probe_cea708_one_byte(true, cc[0]);
        } else {
            self.probe_cea708_one_byte(false, cc[0]);
        }
        self.probe_cea708_one_byte(false, cc[1]);
    }

    fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }

        let i_field = cc_preamble & 0x03;
        if i_field == 0 || i_field == 1 {
            self.i_608_channels |= 3u8 << (2 * i_field);
        } else {
            self.probe_cea708(i_field, cc);
            self.i_708_channels |= 1;
        }

        self.data.push(cc_preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }

    /// Extracts closed captions from an elementary user-data payload (`cc_Extract`).
    pub fn extract(
        &mut self,
        i_payload_type: CcPayloadType,
        _b_top_field_first: bool,
        src: &[u8],
    ) {
        if self.i_payload_type != CcPayloadType::None && self.i_payload_type != i_payload_type {
            self.i_payload_other_count += 1;
            if self.i_payload_other_count < 50 {
                return;
            }
        }
        self.i_payload_type = i_payload_type;
        self.i_payload_other_count = 0;

        match i_payload_type {
            CcPayloadType::Raw => {
                for chunk in src.chunks_exact(3) {
                    if !self.append_data(chunk[0], [chunk[1], chunk[2]]) {
                        break;
                    }
                }
                self.b_reorder = true;
            }
            CcPayloadType::Ga94 => {
                if src.is_empty() {
                    return;
                }
                let i_count_cc = usize::from(src[0] & 0x1f);
                if (src[0] & 0x40) == 0 {
                    return;
                }
                if src.len() < 2 + i_count_cc * 3 + 1 {
                    return;
                }
                if i_count_cc == 0 {
                    return;
                }
                if src[2 + i_count_cc * 3] != 0xff {
                    return;
                }
                for i in 0..i_count_cc {
                    let offset = 2 + i * 3;
                    if !self.append_data(src[offset], [src[offset + 1], src[offset + 2]]) {
                        break;
                    }
                }
                self.b_reorder = true;
            }
            CcPayloadType::None
            | CcPayloadType::Dvd
            | CcPayloadType::ReplayTv
            | CcPayloadType::Scte20
            | CcPayloadType::Cdp => {}
        }
    }
}

pub type cc_data_t = CcData;

/// Closed-caption storage state for AVC/HEVC packetizers (`struct cc_storage_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcStorage {
    pub i_flags: u32,
    pub i_dts: VlcTick,
    pub i_pts: VlcTick,
    pub current: CcData,
    pub next: CcData,
}

pub type cc_storage_t = CcStorage;

impl Default for CcStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl CcStorage {
    /// Creates a new initialized `CcStorage` (`cc_storage_new`).
    pub fn new() -> Self {
        Self {
            i_flags: 0,
            i_dts: VLC_TICK_INVALID,
            i_pts: VLC_TICK_INVALID,
            current: CcData::new(),
            next: CcData::new(),
        }
    }

    /// Resets staged next-picture caption data (`cc_storage_reset`).
    pub fn reset(&mut self) {
        self.next.flush();
    }

    /// Appends GA94 closed-caption payload bytes into `next` (`cc_storage_append`).
    pub fn append(&mut self, b_top_field_first: bool, buf: &[u8]) {
        self.next
            .extract(CcPayloadType::Ga94, b_top_field_first, buf);
    }

    /// Commits staged captions and picture timestamps/flags (`cc_storage_commit`).
    pub fn commit(&mut self, pic: &VlcFrame) {
        self.i_pts = pic.pts;
        self.i_dts = pic.dts;
        self.i_flags = pic.flags;
        self.current = self.next.clone();
        self.next.flush();
    }

    /// Retrieves and flushes committed closed captions (`cc_storage_get_current`).
    pub fn get_current(&mut self, desc: &mut DecoderCcDesc) -> Option<VlcFrame> {
        if !self.current.b_reorder && self.current.data.is_empty() {
            return None;
        }

        let mut frame = VlcFrame::new(self.current.data.clone());
        let ts = if self.current.b_reorder {
            self.i_pts
        } else {
            self.i_dts
        };
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.i_flags & BLOCK_FLAG_TYPE_MASK;

        desc.i_608_channels = self.current.i_608_channels;
        desc.i_708_channels = self.current.i_708_channels;
        desc.i_reorder_depth = if self.current.b_reorder { 4 } else { -1 };

        self.current.flush();
        Some(frame)
    }
}

/// Allocates a new `CcStorage` (`cc_storage_new`).
pub fn cc_storage_new() -> CcStorage {
    CcStorage::new()
}

/// Destroys `CcStorage` (`cc_storage_delete`).
pub fn cc_storage_delete(mut p_ccs: CcStorage) {
    p_ccs.current.flush();
    p_ccs.next.flush();
}

/// Resets `next` caption accumulator (`cc_storage_reset`).
pub fn cc_storage_reset(p_ccs: &mut CcStorage) {
    p_ccs.reset();
}

/// Appends GA94 closed-caption payload (`cc_storage_append`).
pub fn cc_storage_append(p_ccs: &mut CcStorage, b_top_field_first: bool, buf: &[u8]) {
    p_ccs.append(b_top_field_first, buf);
}

/// Commits `next` captions and metadata from `p_pic` (`cc_storage_commit`).
pub fn cc_storage_commit(p_ccs: &mut CcStorage, p_pic: &VlcFrame) {
    p_ccs.commit(p_pic);
}

/// Extracts committed captions into a `VlcFrame` and updates `p_desc` (`cc_storage_get_current`).
pub fn cc_storage_get_current(
    p_ccs: &mut CcStorage,
    p_desc: &mut DecoderCcDesc,
) -> Option<VlcFrame> {
    p_ccs.get_current(p_desc)
}

/// Callback signature matching `pf_annexb_nal_parse`.
pub type AnnexbNalParseFn<'a> = &'a mut dyn FnMut(&mut bool, VlcFrame) -> Option<VlcFrame>;

/// Callback signature matching `pf_annexb_nal_drain`.
pub type AnnexbNalDrainFn<'a> = &'a mut dyn FnMut() -> Option<VlcFrame>;

/// Converts length-prefixed AVC/HEVC (`avcC`/`hvcC`) blocks into 4-byte Annex-B NAL
/// frames (`0x00 0x00 0x00 0x01`) and feeds each NAL to `pf_nal_parser` (`PacketizeXXC1`).
///
/// Passing `pp_block = None` invokes `pf_nal_drain` (if provided) to flush queued NALs.
/// Any corrupted input block (`BLOCK_FLAG_CORRUPTED`) is discarded and returns an empty `Vec`.
pub fn packetize_xxc1(
    mut logger: Option<&mut VlcLogger>,
    i_nal_length_size: u8,
    pp_block: Option<&mut Option<VlcFrame>>,
    pf_nal_parser: AnnexbNalParseFn<'_>,
    pf_nal_drain: Option<AnnexbNalDrainFn<'_>>,
) -> Vec<VlcFrame> {
    let Some(slot) = pp_block else {
        return match pf_nal_drain {
            Some(drain) => drain().into_iter().collect(),
            None => Vec::new(),
        };
    };

    let Some(block) = slot.take() else {
        return Vec::new();
    };

    if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
        return Vec::new();
    }

    let mut ret = Vec::new();
    let nal_len_sz = usize::from(i_nal_length_size);
    let mut pos = 0usize;

    while pos < block.data.len() {
        if block.data.len() - pos < nal_len_sz {
            break;
        }

        let mut i_size: usize = 0;
        for _ in 0..nal_len_sz {
            i_size = (i_size << 8) | usize::from(block.data[pos]);
            pos += 1;
        }

        let remaining = block.data.len() - pos;
        if i_size == 0 || i_size > remaining {
            if let Some(ref mut log) = logger {
                log.error(format!("Broken frame : size {i_size} is too big"));
            }
            break;
        }

        let is_trailing = i_size == remaining;
        let mut nal_buf = Vec::with_capacity(ANNEXB_START_CODE.len() + i_size);
        nal_buf.extend_from_slice(&ANNEXB_START_CODE);
        nal_buf.extend_from_slice(&block.data[pos..pos + i_size]);
        pos += i_size;

        let mut nal = VlcFrame::new(nal_buf);
        nal.dts = block.dts;
        nal.pts = block.pts;
        if is_trailing {
            nal.flags = block.flags;
            nal.length = block.length;
            nal.nb_samples = block.nb_samples;
        }

        let mut b_dummy = false;
        if let Some(pic) = pf_nal_parser(&mut b_dummy, nal) {
            ret.push(pic);
        }

        if is_trailing {
            break;
        }
    }

    ret
}

/// Exact C-name wrapper for [`packetize_xxc1`] (`PacketizeXXC1`).
#[allow(non_snake_case)]
pub fn PacketizeXXC1(
    logger: Option<&mut VlcLogger>,
    i_nal_length_size: u8,
    pp_block: Option<&mut Option<VlcFrame>>,
    pf_nal_parser: AnnexbNalParseFn<'_>,
    pf_nal_drain: Option<AnnexbNalDrainFn<'_>>,
) -> Vec<VlcFrame> {
    packetize_xxc1(
        logger,
        i_nal_length_size,
        pp_block,
        pf_nal_parser,
        pf_nal_drain,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cc_storage_ga94_commit_and_get_current() {
        let mut ccs = cc_storage_new();

        // GA94 header: process=1 (0x40), cc_count=2 (0x02) -> 0x42, reserved 0xFF,
        // 2x 3-byte triplets (field 1 + DTVCC start packet), trailing marker 0xFF.
        let ga94 = [
            0x42, 0xFF, // header + reserved
            0xFC, 0x94, 0x20, // field 0 (CEA-608 CC1/CC2)
            0xFF, 0x03, 0x21, // field 3 (DTVCC start, seq=0, pktsize=3 -> 5 bytes, svc 1 len 1)
            0xFF, // marker
        ];
        cc_storage_append(&mut ccs, true, &ga94);

        let mut pic = VlcFrame::new(vec![0xAA]);
        pic.pts = 2_000_000;
        pic.dts = 1_000_000;
        pic.flags = BLOCK_FLAG_TYPE_I | BLOCK_FLAG_CORRUPTED;

        cc_storage_commit(&mut ccs, &pic);

        let mut desc = DecoderCcDesc::default();
        let out = cc_storage_get_current(&mut ccs, &mut desc).expect("expected CC frame");

        assert_eq!(out.data, &[0xFC, 0x94, 0x20, 0xFF, 0x03, 0x21]);
        assert_eq!(out.pts, 2_000_000);
        assert_eq!(out.dts, 2_000_000);
        assert_eq!(out.flags, BLOCK_FLAG_TYPE_I);
        assert_eq!(desc.i_608_channels, 0x03);
        assert_ne!(desc.i_708_channels & 1, 0);
        assert_eq!(desc.i_reorder_depth, 4);
    }

    #[test]
    fn cc_storage_reset_discards_pending_before_commit() {
        let mut ccs = cc_storage_new();
        let ga94 = [0x41, 0xFF, 0xFD, 0x80, 0x80, 0xFF];
        cc_storage_append(&mut ccs, false, &ga94);
        cc_storage_reset(&mut ccs);

        let pic = VlcFrame::new(Vec::new());
        cc_storage_commit(&mut ccs, &pic);

        let mut desc = DecoderCcDesc::default();
        // GA94 sets b_reorder = true and cc_Flush preserves b_reorder while clearing data,
        // so upstream cc_storage_get_current emits an empty reorder placeholder frame.
        let out = cc_storage_get_current(&mut ccs, &mut desc)
            .expect("reordered storage emits empty placeholder frame after reset");
        assert!(out.data.is_empty());
        assert_eq!(desc.i_reorder_depth, 4);

        // Fresh storage without reordered CC returns None.
        let mut empty_ccs = cc_storage_new();
        assert!(cc_storage_get_current(&mut empty_ccs, &mut desc).is_none());
    }

    #[test]
    fn packetize_xxc1_converts_multi_nal_frame_to_annexb() {
        // Two 4-byte length-prefixed NALs: [0x67, 0x42] and [0x65, 0x88, 0x84]
        let raw = vec![
            0x00, 0x00, 0x00, 0x02, 0x67, 0x42, // NAL 1
            0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84, // NAL 2
        ];
        let mut input = VlcFrame::new(raw);
        input.pts = 90_000;
        input.dts = 80_000;
        input.flags = BLOCK_FLAG_TYPE_I;
        let mut opt_block = Some(input);

        let mut logger = VlcLogger::new();
        let mut parser = |_dummy: &mut bool, nal: VlcFrame| Some(nal);

        let out = PacketizeXXC1(
            Some(&mut logger),
            4,
            Some(&mut opt_block),
            &mut parser,
            None,
        );

        assert!(opt_block.is_none());
        assert!(logger.errors.is_empty());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42]);
        assert_eq!(out[0].pts, 90_000);
        assert_eq!(out[0].dts, 80_000);
        assert_eq!(out[1].data, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84]);
        assert_eq!(out[1].flags, BLOCK_FLAG_TYPE_I);
    }

    #[test]
    fn packetize_xxc1_handles_corrupted_oversized_and_drain() {
        let mut logger = VlcLogger::new();
        let mut parser = |_dummy: &mut bool, nal: VlcFrame| Some(nal);

        // Corrupted frame is dropped silently.
        let mut corrupted = VlcFrame::new(vec![0x00, 0x01, 0x65]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        let mut opt_corrupted = Some(corrupted);
        let out_corrupted = packetize_xxc1(
            Some(&mut logger),
            2,
            Some(&mut opt_corrupted),
            &mut parser,
            None,
        );
        assert!(opt_corrupted.is_none());
        assert!(out_corrupted.is_empty());
        assert!(logger.errors.is_empty());

        // Oversized length logs an error and stops parsing.
        let mut opt_bad = Some(VlcFrame::new(vec![0x00, 0x10, 0x65, 0x01]));
        let out_bad = packetize_xxc1(
            Some(&mut logger),
            2,
            Some(&mut opt_bad),
            &mut parser,
            None,
        );
        assert!(out_bad.is_empty());
        assert_eq!(logger.errors, vec!["Broken frame : size 16 is too big"]);

        // Drain path when pp_block is None.
        let mut drain = || Some(VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x09]));
        let drained = packetize_xxc1(None, 4, None, &mut parser, Some(&mut drain));
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].data, vec![0x00, 0x00, 0x00, 0x01, 0x09]);
    }
}
