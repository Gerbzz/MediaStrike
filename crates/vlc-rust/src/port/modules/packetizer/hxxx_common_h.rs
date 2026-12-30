//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_common.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/hxxx_common.h` (AVC/HEVC packetizers shared code)
//! - Copyright (C) 2001-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides closed-caption (`cc_storage_t`) buffering/reordering state across
//! packetized AVC/HEVC frames and length-prefixed-to-Annex-B NAL unit conversion
//! (`PacketizeXXC1`).

use crate::prelude::*;

/// Frame flag indicating a corrupted packet (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const VLC_FRAME_FLAG_CORRUPTED: u32 = 0x0400;
/// Frame flag for an Intra frame (`VLC_FRAME_FLAG_TYPE_I`).
pub const VLC_FRAME_FLAG_TYPE_I: u32 = 0x0002;
/// Frame flag for a Predicted frame (`VLC_FRAME_FLAG_TYPE_P`).
pub const VLC_FRAME_FLAG_TYPE_P: u32 = 0x0004;
/// Frame flag for a Bi-predictive frame (`VLC_FRAME_FLAG_TYPE_B`).
pub const VLC_FRAME_FLAG_TYPE_B: u32 = 0x0008;
/// Frame flag for an inter frame of unknown type (`VLC_FRAME_FLAG_TYPE_PB`).
pub const VLC_FRAME_FLAG_TYPE_PB: u32 = 0x0010;
/// Mask covering frame picture-type flags (`VLC_FRAME_FLAG_TYPE_MASK` / `BLOCK_FLAG_TYPE_MASK`).
pub const VLC_FRAME_FLAG_TYPE_MASK: u32 =
    VLC_FRAME_FLAG_TYPE_I | VLC_FRAME_FLAG_TYPE_P | VLC_FRAME_FLAG_TYPE_B | VLC_FRAME_FLAG_TYPE_PB;

/// Maximum buffered closed-caption payload bytes (`CC_MAX_DATA_SIZE`, 9600 bps).
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// Annex B 4-byte start code prefix prepended by `PacketizeXXC1`.
pub const ANNEXB_START_CODE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Closed-caption stream descriptor populated by `cc_storage_get_current` (`decoder_cc_desc_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecoderCcDesc {
    /// Bitmask of detected CEA-608 channels.
    pub i_608_channels: u8,
    /// Bitmask of detected CEA-708 services.
    pub i_708_channels: u64,
    /// Picture reorder depth (`4` when reordered, `-1` otherwise).
    pub i_reorder_depth: i32,
}

/// Closed-caption payload container format (`enum cc_payload_type_e`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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

/// CEA-708 DTVCC service-block parser state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cea708PktState {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

/// CEA-708 DTVCC packet parsing cursor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cea708State {
    pub pktsize: u8,
    pub seq: u8,
    pub sid_bs: u8,
    pub state: Cea708PktState,
}

/// Extracted closed-caption buffer and channel metadata (`cc_data_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcData {
    pub i_708channels: u64,
    pub i_608channels: u8,
    pub b_reorder: bool,
    pub cea708: Cea708State,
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
    /// Initializes an empty `CcData` buffer (`cc_Init`).
    pub fn new() -> Self {
        Self {
            i_708channels: 0,
            i_608channels: 0,
            b_reorder: false,
            cea708: Cea708State::default(),
            i_payload_type: CcPayloadType::None,
            i_payload_other_count: 0,
            data: Vec::new(),
        }
    }

    /// Flushes accumulated caption bytes and resets the CEA-708 packet state (`cc_Flush`).
    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708.state = Cea708PktState::End;
    }

    fn probe_cea708_one_byte(&mut self, start: bool, cc: u8) {
        if start {
            let pkt_sequence = cc >> 6;
            if pkt_sequence > 0 && ((self.cea708.seq + 1) % 4) != pkt_sequence {
                self.cea708.pktsize = 0;
                self.cea708.seq = pkt_sequence;
                self.cea708.state = Cea708PktState::End;
            } else {
                self.cea708.seq = pkt_sequence;
                let raw_size = cc & 63;
                self.cea708.pktsize = if raw_size == 0 { 127 } else { raw_size * 2 - 1 };
                self.cea708.state = Cea708PktState::WaitBlockHeader;
            }
        } else if self.cea708.pktsize == 0 {
            self.cea708.state = Cea708PktState::End;
        } else if self.cea708.state != Cea708PktState::End {
            match self.cea708.state {
                Cea708PktState::WaitBlockHeader => {
                    let sid = cc >> 5;
                    self.cea708.sid_bs = cc & 0x1F;
                    if sid != 0x00 && self.cea708.sid_bs != 0 {
                        if sid != 0x07 {
                            let mask = 1u64 << (sid - 1);
                            self.i_708channels |= mask + (mask - 1);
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
                    let extsid = cc & 0x3F;
                    if extsid >= 0x07 {
                        let mask = 1u64 << (extsid - 1);
                        self.i_708channels |= mask + (mask - 1);
                    }
                    self.cea708.state = if self.cea708.sid_bs == 0 {
                        Cea708PktState::WaitBlockHeader
                    } else {
                        Cea708PktState::InBlock
                    };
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

    fn probe_cea708(&mut self, field: u8, cc: [u8; 2]) {
        self.probe_cea708_one_byte(field == 3, cc[0]);
        self.probe_cea708_one_byte(false, cc[1]);
    }

    fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }
        let field = cc_preamble & 0x03;
        if field == 0 || field == 1 {
            self.i_608channels |= 3 << (2 * field);
        } else {
            self.probe_cea708(field, cc);
            self.i_708channels |= 1;
        }
        self.data.push(cc_preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }

    /// Extracts GA94 (`ATSC A/53` / SEI user_data) closed captions (`cc_Extract` for `CC_PAYLOAD_GA94`).
    pub fn extract_ga94(&mut self, _top_field_first: bool, src: &[u8]) {
        if self.i_payload_type != CcPayloadType::None && self.i_payload_type != CcPayloadType::Ga94
        {
            self.i_payload_other_count += 1;
            if self.i_payload_other_count < 50 {
                return;
            }
        }
        self.i_payload_type = CcPayloadType::Ga94;
        self.i_payload_other_count = 0;

        if src.is_empty() {
            return;
        }
        let count_cc = (src[0] & 0x1F) as usize;
        if (src[0] & 0x40) == 0 {
            return;
        }
        if src.len() < 2 + count_cc * 3 + 1 {
            return;
        }
        if count_cc == 0 {
            return;
        }
        if src[2 + count_cc * 3] != 0xFF {
            return;
        }

        for i in 0..count_cc {
            let base = 2 + i * 3;
            if !self.append_data(src[base], [src[base + 1], src[base + 2]]) {
                break;
            }
        }
        self.b_reorder = true;
    }
}

/// Closed-caption storage across packetized H.264/HEVC pictures (`cc_storage_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcStorage {
    flags: u32,
    dts: VlcTick,
    pts: VlcTick,
    current: CcData,
    next: CcData,
}

impl Default for CcStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl CcStorage {
    /// Creates a new `CcStorage` instance (`cc_storage_new`).
    pub fn new() -> Self {
        Self {
            flags: 0,
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
            current: CcData::new(),
            next: CcData::new(),
        }
    }

    /// Resets any pending (uncommitted) closed captions (`cc_storage_reset`).
    pub fn reset(&mut self) {
        self.next.flush();
    }

    /// Appends GA94 SEI closed-caption bytes to the pending buffer (`cc_storage_append`).
    pub fn append(&mut self, top_field_first: bool, buf: &[u8]) {
        self.next.extract_ga94(top_field_first, buf);
    }

    /// Commits pending captions alongside the associated picture frame timing/flags (`cc_storage_commit`).
    pub fn commit(&mut self, pic: &VlcFrame) {
        self.pts = pic.pts;
        self.dts = pic.dts;
        self.flags = pic.flags;
        self.current = self.next.clone();
        self.next.flush();
    }

    /// Extracts the committed closed-caption block and populates `desc` (`cc_storage_get_current`).
    pub fn get_current(&mut self, desc: &mut DecoderCcDesc) -> Option<VlcFrame> {
        if !self.current.b_reorder && self.current.data.is_empty() {
            return None;
        }

        let mut frame = VlcFrame::new(self.current.data.clone());
        let ts = if self.current.b_reorder {
            self.pts
        } else {
            self.dts
        };
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.flags & VLC_FRAME_FLAG_TYPE_MASK;

        desc.i_608_channels = self.current.i_608channels;
        desc.i_708_channels = self.current.i_708channels;
        desc.i_reorder_depth = if self.current.b_reorder { 4 } else { -1 };

        self.current.flush();
        Some(frame)
    }
}

/// Allocates a new `CcStorage` (`cc_storage_new`).
pub fn cc_storage_new() -> CcStorage {
    CcStorage::new()
}

/// Consumes and drops a `CcStorage` instance (`cc_storage_delete`).
pub fn cc_storage_delete(_ccs: CcStorage) {}

/// Resets pending closed-caption state (`cc_storage_reset`).
pub fn cc_storage_reset(ccs: &mut CcStorage) {
    ccs.reset();
}

/// Appends GA94 closed-caption payload data to `ccs` (`cc_storage_append`).
pub fn cc_storage_append(ccs: &mut CcStorage, top_field_first: bool, buf: &[u8]) {
    ccs.append(top_field_first, buf);
}

/// Commits pending captions with frame timestamps and picture flags (`cc_storage_commit`).
pub fn cc_storage_commit(ccs: &mut CcStorage, pic: &VlcFrame) {
    ccs.commit(pic);
}

/// Retrieves committed closed-caption frame and descriptor (`cc_storage_get_current`).
pub fn cc_storage_get_current(
    ccs: &mut CcStorage,
    desc: &mut DecoderCcDesc,
) -> Option<VlcFrame> {
    ccs.get_current(desc)
}

/// Minimal logger sink mirroring `struct vlc_logger *` error reporting in `PacketizeXXC1`.
pub trait VlcLogger {
    fn error(&mut self, msg: &str);
}

impl VlcLogger for () {
    fn error(&mut self, _msg: &str) {}
}

impl VlcLogger for Vec<String> {
    fn error(&mut self, msg: &str) {
        self.push(msg.to_owned());
    }
}

/// Callback type for parsing a single Annex B NAL unit (`pf_annexb_nal_parse`).
pub type PfAnnexbNalParse<T> = fn(&mut T, &mut bool, VlcFrame) -> Vec<VlcFrame>;

/// Callback type for draining buffered NAL units at EOS/flush (`pf_annexb_nal_drain`).
pub type PfAnnexbNalDrain<T> = fn(&mut T) -> Vec<VlcFrame>;

/// Trait abstraction for stateful Annex B NAL parsers/drainers used with `packetize_xxc1_with`.
pub trait AnnexbNalHandler {
    fn parse_nal(&mut self, dummy: &mut bool, nal: VlcFrame) -> Vec<VlcFrame>;
    fn drain(&mut self) -> Vec<VlcFrame> {
        Vec::new()
    }
}

struct FnHandler<'a, T> {
    ctx: &'a mut T,
    parse: PfAnnexbNalParse<T>,
    drain: Option<PfAnnexbNalDrain<T>>,
}

impl<T> AnnexbNalHandler for FnHandler<'_, T> {
    fn parse_nal(&mut self, dummy: &mut bool, nal: VlcFrame) -> Vec<VlcFrame> {
        (self.parse)(self.ctx, dummy, nal)
    }

    fn drain(&mut self) -> Vec<VlcFrame> {
        match self.drain {
            Some(drain_fn) => drain_fn(self.ctx),
            None => Vec::new(),
        }
    }
}

/// Converts length-prefixed AVC/HEVC (`avcC`/`hvcC`) blocks into 4-byte Annex B
/// NAL units and feeds them to `handler` (`PacketizeXXC1`).
pub fn packetize_xxc1_with<H: AnnexbNalHandler, L: VlcLogger>(
    handler: &mut H,
    mut logger: Option<&mut L>,
    nal_length_size: u8,
    block: Option<&mut Option<VlcFrame>>,
) -> Vec<VlcFrame> {
    let Some(slot) = block else {
        return handler.drain();
    };
    let Some(frame) = slot.take() else {
        return Vec::new();
    };
    if (frame.flags & VLC_FRAME_FLAG_CORRUPTED) != 0 {
        return Vec::new();
    }

    let len_bytes = nal_length_size as usize;
    let data = &frame.data;
    let mut offset = 0usize;
    let mut out = Vec::new();

    while offset < data.len() {
        if data.len() - offset < len_bytes {
            break;
        }

        let mut nal_size: usize = 0;
        let mut overflow = false;
        for &b in &data[offset..offset + len_bytes] {
            match nal_size.checked_shl(8) {
                Some(shifted) => nal_size = shifted | (b as usize),
                None => {
                    overflow = true;
                    break;
                }
            }
        }
        offset += len_bytes;

        if overflow || nal_size == 0 || nal_size > data.len() - offset {
            if let Some(log) = logger.as_deref_mut() {
                log.error(&format!("Broken frame : size {nal_size} is too big"));
            }
            break;
        }

        let is_trailing = offset + nal_size == data.len();
        let mut nal_data = Vec::with_capacity(ANNEXB_START_CODE.len() + nal_size);
        nal_data.extend_from_slice(&ANNEXB_START_CODE);
        nal_data.extend_from_slice(&data[offset..offset + nal_size]);
        offset += nal_size;

        let mut nal = VlcFrame::new(nal_data);
        nal.dts = frame.dts;
        nal.pts = frame.pts;
        if is_trailing {
            nal.flags = frame.flags;
            nal.length = frame.length;
            nal.nb_samples = frame.nb_samples;
        }

        let mut dummy = false;
        let parsed = handler.parse_nal(&mut dummy, nal);
        out.extend(parsed);

        if is_trailing {
            break;
        }
    }

    out
}

/// Converts length-prefixed AVC/HEVC blocks into Annex B NAL units using explicit
/// function-pointer callbacks matching C `PacketizeXXC1`.
pub fn packetize_xxc1<T, L: VlcLogger>(
    ctx: &mut T,
    logger: Option<&mut L>,
    nal_length_size: u8,
    block: Option<&mut Option<VlcFrame>>,
    nal_parser: PfAnnexbNalParse<T>,
    nal_drain: Option<PfAnnexbNalDrain<T>>,
) -> Vec<VlcFrame> {
    let mut handler = FnHandler {
        ctx,
        parse: nal_parser,
        drain: nal_drain,
    };
    packetize_xxc1_with(&mut handler, logger, nal_length_size, block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cc_storage_lifecycle_and_ga94_commit() {
        let mut ccs = cc_storage_new();
        let mut desc = DecoderCcDesc::default();

        // Empty before any commit.
        assert!(cc_storage_get_current(&mut ccs, &mut desc).is_none());

        // GA94 payload: process_cc_data_flag (0x40) | count=2 -> 0x42, reserved 0xFF,
        // entry 0: field 1 (preamble 0xFC, 'H', 'i'),
        // entry 1: DTVCC start (preamble 0xFF, seq=0/size=1 -> 0x01, hdr sid=1/bs=1 -> 0x21),
        // trailing marker 0xFF.
        let ga94 = [0x42, 0xFF, 0xFC, b'H', b'i', 0xFF, 0x01, 0x21, 0xFF];
        cc_storage_append(&mut ccs, true, &ga94);

        let mut pic = VlcFrame::new(vec![1, 2, 3]);
        pic.pts = 200_000;
        pic.dts = 100_000;
        pic.flags = VLC_FRAME_FLAG_TYPE_I | VLC_FRAME_FLAG_CORRUPTED;
        cc_storage_commit(&mut ccs, &pic);

        let out = cc_storage_get_current(&mut ccs, &mut desc)
            .expect("committed GA94 captions should produce a CC frame");
        assert_eq!(out.data, vec![0xFC, b'H', b'i', 0xFF, 0x01, 0x21]);
        assert_eq!(out.pts, 200_000);
        assert_eq!(out.dts, 200_000);
        assert_eq!(out.flags, VLC_FRAME_FLAG_TYPE_I);
        assert_eq!(desc.i_608_channels, 0x03);
        assert_ne!(desc.i_708_channels & 1, 0);
        assert_eq!(desc.i_reorder_depth, 4);

        // Consuming current flushes it; next call yields empty 0-byte reorder frame or none after reset.
        let empty = cc_storage_get_current(&mut ccs, &mut desc)
            .expect("b_reorder stays true across flush");
        assert!(empty.data.is_empty());

        cc_storage_delete(ccs);
    }

    #[test]
    fn cc_storage_reset_discards_pending_next() {
        let mut ccs = cc_storage_new();
        let ga94 = [0x41, 0xFF, 0xFC, b'A', b'B', 0xFF];
        cc_storage_append(&mut ccs, false, &ga94);
        cc_storage_reset(&mut ccs);

        let pic = VlcFrame::new(Vec::new());
        cc_storage_commit(&mut ccs, &pic);

        let mut desc = DecoderCcDesc::default();
        let out = cc_storage_get_current(&mut ccs, &mut desc).expect("b_reorder was enabled");
        assert!(out.data.is_empty());
    }

    #[test]
    fn packetize_xxc1_splits_multiple_nals_with_startcodes() {
        fn parse_collect(state: &mut Vec<VlcFrame>, _dummy: &mut bool, nal: VlcFrame) -> Vec<VlcFrame> {
            state.push(nal.clone());
            vec![nal]
        }

        let mut collected = Vec::new();
        let mut logs = Vec::<String>::new();

        // 2-byte length prefix: NAL1 = [0x67, 0x42], NAL2 = [0x65, 0x88, 0x84]
        let mut input = VlcFrame::new(vec![
            0x00, 0x02, 0x67, 0x42,
            0x00, 0x03, 0x65, 0x88, 0x84,
        ]);
        input.pts = 90_000;
        input.dts = 80_000;
        input.flags = VLC_FRAME_FLAG_TYPE_I;

        let mut block = Some(input);
        let out = packetize_xxc1(
            &mut collected,
            Some(&mut logs),
            2,
            Some(&mut block),
            parse_collect,
            None,
        );

        assert!(block.is_none());
        assert!(logs.is_empty());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, vec![0, 0, 0, 1, 0x67, 0x42]);
        assert_eq!(out[0].pts, 90_000);
        assert_eq!(out[0].dts, 80_000);
        assert_eq!(out[1].data, vec![0, 0, 0, 1, 0x65, 0x88, 0x84]);
        assert_eq!(out[1].flags, VLC_FRAME_FLAG_TYPE_I);
        assert_eq!(collected.len(), 2);
    }

    #[test]
    fn packetize_xxc1_handles_drain_corrupted_and_broken_frames() {
        fn parse_passthrough(_: &mut u32, _: &mut bool, nal: VlcFrame) -> Vec<VlcFrame> {
            vec![nal]
        }
        fn drain_marker(count: &mut u32) -> Vec<VlcFrame> {
            *count += 1;
            vec![VlcFrame::new(vec![0, 0, 0, 1, 0x09])]
        }

        let mut drain_calls = 0u32;
        let mut logs = Vec::<String>::new();

        // Drain when block is None.
        let drained = packetize_xxc1(
            &mut drain_calls,
            Some(&mut logs),
            4,
            None,
            parse_passthrough,
            Some(drain_marker),
        );
        assert_eq!(drain_calls, 1);
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].data, vec![0, 0, 0, 1, 0x09]);

        // Corrupted frame is dropped without calling parser.
        let mut corrupted = VlcFrame::new(vec![0, 0, 0, 1, 0x65]);
        corrupted.flags = VLC_FRAME_FLAG_CORRUPTED;
        let mut slot = Some(corrupted);
        let out = packetize_xxc1(
            &mut drain_calls,
            Some(&mut logs),
            4,
            Some(&mut slot),
            parse_passthrough,
            None,
        );
        assert!(slot.is_none());
        assert!(out.is_empty());
        assert!(logs.is_empty());

        // Oversized length prefix logs error and aborts cleanly.
        let broken = VlcFrame::new(vec![0x00, 0x00, 0x00, 0xFF, 0x41]);
        let mut slot = Some(broken);
        let out = packetize_xxc1(
            &mut drain_calls,
            Some(&mut logs),
            4,
            Some(&mut slot),
            parse_passthrough,
            None,
        );
        assert!(out.is_empty());
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("255"));
    }
}
