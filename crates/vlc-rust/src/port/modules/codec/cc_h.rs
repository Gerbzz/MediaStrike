//! Pure-Rust port of `videolan/vlc` `modules/codec/cc.h`.
//!
//! Closed-caption (CEA-608 / CEA-708) payload probing, extraction, and
//! channel-presence tracking across RAW, GA94 (ATSC/DVB/DIRECTV), DVD,
//! ReplayTV, SCTE-20, and SMPTE ST 334-2 CDP streams.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/cc.h` (Laurent Aimar, 2007)
//! - License: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Maximum rate is 9600 bit/s; buffer holds up to `2 * 3 * 600` bytes.
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// DVD closed-caption alignment byte test (`cc[0] >> 1 == 0x7f`).
pub const CC_ALIGNMENT_TEST: u8 = 0x7f;

/// SMPTE ST 334-2 CDP header flag: time code section present.
pub const CDP_FLAG_TIME_CODE_PRESENT: u8 = 1 << 7;
/// SMPTE ST 334-2 CDP header flag: CC data section present.
pub const CDP_FLAG_CC_DATA_PRESENT: u8 = 1 << 6;
/// SMPTE ST 334-2 CDP header flag: caption service info present.
pub const CDP_FLAG_SVC_INFO_PRESENT: u8 = 1 << 5;
/// SMPTE ST 334-2 CDP header flag: service info start.
pub const CDP_FLAG_SVC_INFO_START: u8 = 1 << 4;
/// SMPTE ST 334-2 CDP header flag: service info change.
pub const CDP_FLAG_SVC_INFO_CHANGE: u8 = 1 << 3;
/// SMPTE ST 334-2 CDP header flag: service info complete.
pub const CDP_FLAG_SVC_INFO_COMPLETE: u8 = 1 << 2;
/// SMPTE ST 334-2 CDP header flag: caption service active.
pub const CDP_FLAG_CAPTION_SVC_ACTIVE: u8 = 1 << 1;

const CC_GA94_MAGIC: [u8; 4] = [0x47, 0x41, 0x39, 0x34];
const CC_DVD_MAGIC: [u8; 4] = [0x43, 0x43, 0x01, 0xf8];
const CC_REPLAYTV4A_MAGIC: [u8; 2] = [0xbb, 0x02];
const CC_REPLAYTV4B_MAGIC: [u8; 2] = [0xcc, 0x02];
const CC_REPLAYTV5A_MAGIC: [u8; 2] = [0x99, 0x02];
const CC_REPLAYTV5B_MAGIC: [u8; 2] = [0xaa, 0x02];
const CC_SCTE20_MAGIC: [u8; 2] = [0x03, 0x81];
const CC_SCTE20_OLD_MAGIC: [u8; 2] = [0x03, 0x01];

/// Constructs the first byte of a 3-byte CC packet (`0xFC | (0x03 & field)`).
#[inline]
pub const fn cc_pkt_byte0(field: u8) -> u8 {
    0xFC | (0x03 & field)
}

/// Closed-caption container payload type (`enum cc_payload_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Parser state for CEA-708 DTVCC service blocks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Cea708PktState {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

/// Sub-state for CEA-708 packet probing inside [`CcData`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Cea708State {
    pub pktsize: u8,
    pub seq: u8,
    pub sid_bs: u8,
    pub state: Cea708PktState,
}

/// Closed-caption extraction context and packet buffer (`cc_data_t`).
#[derive(Clone)]
pub struct CcData {
    /// Bitmask of detected CEA-708 service channels.
    pub i_708channels: u64,
    /// Bitmask of detected CEA-608 channels.
    pub i_608channels: u8,

    /// Whether extracted captions require temporal reordering.
    pub b_reorder: bool,
    /// CEA-708 packet probing state.
    pub cea708: Cea708State,

    /// Detected payload format.
    pub i_payload_type: CcPayloadType,
    /// Consecutive packets seen with a different payload type.
    pub i_payload_other_count: i32,

    /// Number of valid bytes stored in `p_data` (multiple of 3).
    pub i_data: usize,
    /// CC data per field:
    /// - `p_data[x + 0]`: preamble / field (`0`/`1` for 608, `2`/`3` for 708)
    /// - `p_data[x + 1]`: cc data 1
    /// - `p_data[x + 2]`: cc data 2
    pub p_data: [u8; CC_MAX_DATA_SIZE],
}

impl Default for CcData {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for CcData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CcData")
            .field("i_708channels", &self.i_708channels)
            .field("i_608channels", &self.i_608channels)
            .field("b_reorder", &self.b_reorder)
            .field("cea708", &self.cea708)
            .field("i_payload_type", &self.i_payload_type)
            .field("i_payload_other_count", &self.i_payload_other_count)
            .field("i_data", &self.i_data)
            .field("p_data_active", &&self.p_data[..self.i_data.min(self.p_data.len())])
            .finish()
    }
}

impl CcData {
    /// Creates a new initialized [`CcData`] context.
    pub fn new() -> Self {
        Self {
            i_708channels: 0,
            i_608channels: 0,
            b_reorder: false,
            cea708: Cea708State::default(),
            i_payload_type: CcPayloadType::None,
            i_payload_other_count: 0,
            i_data: 0,
            p_data: [0; CC_MAX_DATA_SIZE],
        }
    }

    /// Returns the active slice `&self.p_data[..self.i_data]`.
    #[inline]
    pub fn data(&self) -> &[u8] {
        let len = self.i_data.min(self.p_data.len());
        &self.p_data[..len]
    }

    /// Resets the context (`cc_Init`).
    #[inline]
    pub fn init(&mut self) {
        cc_init(self);
    }

    /// Releases any context resources (`cc_Exit`, no-op).
    #[inline]
    pub fn exit(&mut self) {
        cc_exit(self);
    }

    /// Clears buffered CC bytes and resets CEA-708 packet state (`cc_Flush`).
    #[inline]
    pub fn flush(&mut self) {
        cc_flush(self);
    }

    /// Feeds one byte to the CEA-708 service-block probe (`cc_ProbeCEA708OneByte`).
    #[inline]
    pub fn probe_cea708_one_byte(&mut self, b_start: bool, cc: u8) {
        cc_probe_cea708_one_byte(self, b_start, cc);
    }

    /// Probes a 2-byte CEA-708 data pair (`cc_ProbeCEA708`).
    #[inline]
    pub fn probe_cea708(&mut self, i_field: u8, cc: [u8; 2]) {
        cc_probe_cea708(self, i_field, cc);
    }

    /// Appends one 3-byte CC triplet (`cc_AppendData`).
    #[inline]
    pub fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        cc_append_data(self, cc_preamble, cc)
    }

    /// Extracts CC triplets for a known payload type (`cc_Extract`).
    #[inline]
    pub fn extract(&mut self, i_payload_type: CcPayloadType, b_top_field_first: bool, p_src: &[u8]) {
        cc_extract(self, i_payload_type, b_top_field_first, p_src);
    }

    /// Probes the payload header and extracts CC triplets (`cc_ProbeAndExtract`).
    #[inline]
    pub fn probe_and_extract(&mut self, b_top_field_first: bool, p_src: &[u8]) {
        cc_probe_and_extract(self, b_top_field_first, p_src);
    }
}

/// Initializes a [`CcData`] context (`cc_Init`).
#[inline]
pub fn cc_init(c: &mut CcData) {
    c.i_608channels = 0;
    c.i_708channels = 0;
    c.i_data = 0;
    c.b_reorder = false;
    c.cea708.pktsize = 0;
    c.cea708.seq = 0;
    c.cea708.sid_bs = 0;
    c.cea708.state = Cea708PktState::End;
    c.i_payload_type = CcPayloadType::None;
    c.i_payload_other_count = 0;
}

/// Deinitializes a [`CcData`] context (`cc_Exit`).
#[inline]
pub fn cc_exit(_c: &mut CcData) {}

/// Flushes buffered CC data and resets CEA-708 packet state (`cc_Flush`).
#[inline]
pub fn cc_flush(c: &mut CcData) {
    c.i_data = 0;
    c.cea708.state = Cea708PktState::End;
}

/// Probes one byte of a CEA-708 DTVCC packet (`cc_ProbeCEA708OneByte`).
#[inline]
pub fn cc_probe_cea708_one_byte(c: &mut CcData, b_start: bool, cc: u8) {
    if b_start {
        let i_pkt_sequence = cc >> 6;
        if i_pkt_sequence > 0 && ((c.cea708.seq + 1) % 4) != i_pkt_sequence {
            c.cea708.pktsize = 0;
            c.cea708.seq = i_pkt_sequence;
            c.cea708.state = Cea708PktState::End;
        } else {
            c.cea708.seq = i_pkt_sequence;
            c.cea708.pktsize = cc & 63;
            if c.cea708.pktsize == 0 {
                c.cea708.pktsize = 127;
            } else {
                c.cea708.pktsize = c.cea708.pktsize * 2 - 1;
            }
            c.cea708.state = Cea708PktState::WaitBlockHeader;
        }
    } else if c.cea708.pktsize == 0 {
        /* empty pkt reading service blocks */
        c.cea708.state = Cea708PktState::End;
    } else if c.cea708.state != Cea708PktState::End {
        match c.cea708.state {
            Cea708PktState::WaitBlockHeader => {
                let mut i_sid = cc >> 5;
                c.cea708.sid_bs = cc & 0x1F;
                if i_sid != 0x00 && c.cea708.sid_bs != 0 {
                    if i_sid != 0x07 {
                        i_sid -= 1;
                        let mask = 1u8 << i_sid;
                        c.i_708channels |= u64::from(mask + (mask - 1));
                        c.cea708.state = Cea708PktState::InBlock;
                    } else if c.cea708.sid_bs < 2 {
                        c.cea708.state = Cea708PktState::End;
                    } else {
                        /* need to look up next byte in next pkt */
                        c.cea708.state = Cea708PktState::WaitExtBlockHeader;
                    }
                } else {
                    c.cea708.state = Cea708PktState::End;
                }
            }
            Cea708PktState::WaitExtBlockHeader => {
                let mut i_extsid = cc & 0x3F;
                if i_extsid >= 0x07 {
                    i_extsid -= 1;
                    let mask = 1u64 << i_extsid;
                    c.i_708channels |= mask + (mask - 1);
                }
                if c.cea708.sid_bs == 0 {
                    c.cea708.state = Cea708PktState::WaitBlockHeader;
                } else {
                    c.cea708.state = Cea708PktState::InBlock;
                }
            }
            Cea708PktState::InBlock => {
                c.cea708.sid_bs = c.cea708.sid_bs.saturating_sub(1);
                if c.cea708.sid_bs == 0 {
                    c.cea708.state = Cea708PktState::WaitBlockHeader;
                }
            }
            Cea708PktState::End => unreachable!(),
        }
        c.cea708.pktsize -= 1;

        if c.cea708.pktsize == 0 {
            c.cea708.state = Cea708PktState::End;
        }
    }
}

/// Probes a CEA-708 CC pair (`cc_ProbeCEA708`).
#[inline]
pub fn cc_probe_cea708(c: &mut CcData, i_field: u8, cc: [u8; 2]) {
    if i_field == 3 {
        /* DTVCC_PACKET_START */
        cc_probe_cea708_one_byte(c, true, cc[0]);
    } else {
        /* DTVCC_PACKET_DATA */
        cc_probe_cea708_one_byte(c, false, cc[0]);
    }
    cc_probe_cea708_one_byte(c, false, cc[1]);
}

/// Appends a 3-byte CC triplet and updates channel bitmasks (`cc_AppendData`).
#[inline]
pub fn cc_append_data(c: &mut CcData, cc_preamble: u8, cc: [u8; 2]) -> bool {
    if c.i_data + 3 > c.p_data.len() {
        return false;
    }

    let i_field = cc_preamble & 0x03;
    if i_field == 0 || i_field == 1 {
        /* NTSC_CC_FIELD_1 / NTSC_CC_FIELD_2 */
        c.i_608channels |= 3u8 << (2 * i_field);
    } else {
        cc_probe_cea708(c, i_field, cc);
        /* By default enable at least channel 1 */
        c.i_708channels |= 1;
    }

    c.p_data[c.i_data] = cc_preamble;
    c.p_data[c.i_data + 1] = cc[0];
    c.p_data[c.i_data + 2] = cc[1];
    c.i_data += 3;
    true
}

/// Minimal MSB-first bitstream reader mirroring `vlc_bits.h` (`bs_t`).
struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    bit_pos: u8, // remaining bits in current byte: 8 down to 1
}

impl<'a> BitReader<'a> {
    #[inline]
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            bit_pos: 8,
        }
    }

    #[inline]
    fn read(&mut self, mut count: u8) -> u32 {
        let mut result = 0u32;
        while count > 0 {
            if self.byte_idx >= self.data.len() {
                result <<= count;
                break;
            }
            let take = count.min(self.bit_pos);
            let shift = self.bit_pos - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (self.data[self.byte_idx] >> shift) & mask;
            result = (result << take) | u32::from(bits);
            count -= take;
            self.bit_pos -= take;
            if self.bit_pos == 0 {
                self.byte_idx += 1;
                self.bit_pos = 8;
            }
        }
        result
    }

    #[inline]
    fn skip(&mut self, count: usize) {
        let total_bits = (8usize - usize::from(self.bit_pos)) + count;
        self.byte_idx = self.byte_idx.saturating_add(total_bits / 8);
        self.bit_pos = 8 - (total_bits % 8) as u8;
    }
}

/// Extracts closed-caption data from a payload of known type (`cc_Extract`).
pub fn cc_extract(
    c: &mut CcData,
    i_payload_type: CcPayloadType,
    b_top_field_first: bool,
    p_src: &[u8],
) {
    if c.i_payload_type != CcPayloadType::None && c.i_payload_type != i_payload_type {
        c.i_payload_other_count += 1;
        if c.i_payload_other_count < 50 {
            return;
        }
    }
    c.i_payload_type = i_payload_type;
    c.i_payload_other_count = 0;

    match i_payload_type {
        CcPayloadType::None => {}
        CcPayloadType::Raw => {
            for cc in p_src.chunks_exact(3) {
                if !cc_append_data(c, cc[0], [cc[1], cc[2]]) {
                    break;
                }
            }
            c.b_reorder = true;
        }
        CcPayloadType::Ga94 => {
            if p_src.is_empty() {
                return;
            }
            let i_count_cc = (p_src[0] & 0x1f) as usize;

            if (p_src[0] & 0x40) == 0 {
                // process_cc_data_flag
                return;
            }
            if p_src.len() < 1 + 1 + i_count_cc * 3 + 1 {
                // broken packet
                return;
            }
            if i_count_cc == 0 {
                // no cc present
                return;
            }
            if p_src[2 + i_count_cc * 3] != 0xff {
                // marker absent
                return;
            }

            let cc = &p_src[2..2 + i_count_cc * 3];
            for triplet in cc.chunks_exact(3) {
                if !cc_append_data(c, triplet[0], [triplet[1], triplet[2]]) {
                    break;
                }
            }
            c.b_reorder = true;
        }
        CcPayloadType::Dvd => {
            if p_src.len() < 6 {
                return;
            }
            let b_truncate = (p_src[4] & 0x01) as usize;
            let i_count_cc2 = ((p_src[4] >> 1) & 0x1f) as usize;
            let total = 2 * i_count_cc2 + b_truncate;
            let mut cc = &p_src[5..];

            for _ in 0..total {
                if cc.len() < 3 {
                    break;
                }
                if (cc[0] >> 1) == CC_ALIGNMENT_TEST {
                    let even_field = u8::from((cc[0] & 0x01) == 0);
                    if !cc_append_data(c, cc_pkt_byte0(even_field), [cc[1], cc[2]]) {
                        break;
                    }
                }
                cc = &cc[3..];
            }
            c.b_reorder = false;
        }
        CcPayloadType::ReplayTv => {
            if p_src.is_empty() {
                return;
            }
            for cc in p_src.chunks_exact(4) {
                let i_field = (cc[0] & 0x02) >> 1;
                if !cc_append_data(c, cc_pkt_byte0(i_field), [cc[2], cc[3]]) {
                    return;
                }
            }
            c.b_reorder = false;
        }
        CcPayloadType::Scte20 => {
            if p_src.len() < 2 {
                return;
            }
            let mut s = BitReader::new(&p_src[2..]);
            let i_cc_count = s.read(5);
            for _ in 0..i_cc_count {
                s.skip(2);
                let i_field_idx = s.read(2);
                s.skip(5);
                let mut cc = [0u8; 2];
                for byte in &mut cc {
                    for k in 0..8 {
                        *byte |= (s.read(1) as u8) << k;
                    }
                }
                s.skip(1);

                if i_field_idx == 0 {
                    continue;
                }

                /* 1,2,3 -> 0,1,0. I.E. repeated field 3 is merged with field 1 */
                let mut i_field = ((i_field_idx - 1) & 1) as u8;
                if !b_top_field_first {
                    i_field ^= 1;
                }

                if !cc_append_data(c, cc_pkt_byte0(i_field), cc) {
                    continue;
                }
            }
            c.b_reorder = true;
        }
        CcPayloadType::Cdp => {
            if p_src.len() < 7 {
                return;
            }

            /* ST334-2 5.2 cdp_header() */
            let cdp_length = p_src[2] as usize;
            if cdp_length < 8 || cdp_length > p_src.len() {
                return;
            }
            let cdp_flags = p_src[4];

            /* skip header */
            let mut rest = &p_src[7..];

            /* 5.3 time_code_section() */
            if (cdp_flags & CDP_FLAG_TIME_CODE_PRESENT) != 0 {
                if rest.len() < 5 {
                    return;
                }
                rest = &rest[5..];
            }

            /* 5.4 ccdata_section */
            if (cdp_flags & CDP_FLAG_CC_DATA_PRESENT) != 0 {
                if rest.len() < 2 || rest[0] != 0x72 {
                    return;
                }
                let i_count_cc = (rest[1] & 0x1f) as usize;
                if rest.len() - 2 < i_count_cc * 3 {
                    return;
                }
                let cc = &rest[2..2 + i_count_cc * 3];
                for triplet in cc.chunks_exact(3) {
                    if !cc_append_data(c, triplet[0], [triplet[1], triplet[2]]) {
                        break;
                    }
                }
            }
            /* remaining data */
            c.b_reorder = false;
        }
    }
}

/// Probes user-data header bytes to determine payload format and extracts CC data (`cc_ProbeAndExtract`).
pub fn cc_probe_and_extract(c: &mut CcData, b_top_field_first: bool, p_src: &[u8]) {
    let i_src = p_src.len();
    if i_src < 4 {
        return;
    }

    let (i_payload_type, payload) =
        if p_src[..4] == CC_GA94_MAGIC && i_src >= 5 + 1 + 1 + 1 && p_src[4] == 0x03 {
            /* CC from DVB/ATSC TS */
            (CcPayloadType::Ga94, &p_src[5..])
        } else if p_src[..4] == CC_DVD_MAGIC && i_src > 4 + 1 {
            (CcPayloadType::Dvd, p_src)
        } else if i_src >= 2 + 2 + 2 + 2
            && ((p_src[0..2] == CC_REPLAYTV4A_MAGIC && p_src[4..6] == CC_REPLAYTV4B_MAGIC)
                || (p_src[0..2] == CC_REPLAYTV5A_MAGIC && p_src[4..6] == CC_REPLAYTV5B_MAGIC))
        {
            (CcPayloadType::ReplayTv, p_src)
        } else if (p_src[0..2] == CC_SCTE20_MAGIC || p_src[0..2] == CC_SCTE20_OLD_MAGIC)
            && i_src > 2
        {
            (CcPayloadType::Scte20, p_src)
        } else if p_src[0] == 0x03 && usize::from(p_src[1]) == i_src - 2 {
            /* DIRECTV */
            (CcPayloadType::Ga94, &p_src[2..])
        } else if p_src[0] == 0x96 && p_src[1] == 0x69 {
            /* CDP */
            (CcPayloadType::Cdp, p_src)
        } else {
            return;
        };

    cc_extract(c, i_payload_type, b_top_field_first, payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_append_flush_and_bounds() {
        assert_eq!(cc_pkt_byte0(0), 0xFC);
        assert_eq!(cc_pkt_byte0(1), 0xFD);
        assert_eq!(cc_pkt_byte0(0x07), 0xFF);

        let mut c = CcData::default();
        assert_eq!(c.i_payload_type, CcPayloadType::None);
        assert_eq!(c.cea708.state, Cea708PktState::End);

        // Field 0 and Field 1 update 608 channel masks
        assert!(cc_append_data(&mut c, cc_pkt_byte0(0), [0x94, 0x20]));
        assert_eq!(c.i_608channels, 0x03);
        assert!(cc_append_data(&mut c, cc_pkt_byte0(1), [0x15, 0x20]));
        assert_eq!(c.i_608channels, 0x0F);
        assert_eq!(c.data(), &[0xFC, 0x94, 0x20, 0xFD, 0x15, 0x20]);

        cc_flush(&mut c);
        assert_eq!(c.i_data, 0);
        assert_eq!(c.cea708.state, Cea708PktState::End);

        // Capacity bound check
        c.i_data = CC_MAX_DATA_SIZE - 2;
        assert!(!cc_append_data(&mut c, cc_pkt_byte0(0), [0x00, 0x00]));
        assert_eq!(c.i_data, CC_MAX_DATA_SIZE - 2);
    }

    #[test]
    fn test_cea708_probe_standard_and_extended_services() {
        let mut c = CcData::new();

        // Start DTVCC packet: seq=0, size_code=2 -> pktsize = 2*2 - 1 = 3 bytes remaining
        // Second byte is service block header: sid=2 (0b010), block_size=1 => 0x41
        cc_probe_cea708(&mut c, 3, [0x02, 0x41]);
        assert_eq!(c.cea708.seq, 0);
        assert_eq!(c.cea708.pktsize, 2);
        assert_eq!(c.cea708.state, Cea708PktState::InBlock);
        // sid=2 => mask=(1<<1)=2 => mask+(mask-1)=3 (channels 1 & 2)
        assert_eq!(c.i_708channels, 0x03);

        // Next 2 bytes: 1 byte block payload, then extended header (sid=7 -> 0xE2, sid_bs=2)
        cc_probe_cea708(&mut c, 2, [0xAA, 0xE2]);
        assert_eq!(c.cea708.pktsize, 0);
        assert_eq!(c.cea708.state, Cea708PktState::End);

        // Start next packet: seq=1 (0b01 << 6 = 0x40), size_code=2 -> 0x42
        // Followed by extended sid=7, sid_bs=2 -> 0xE2
        cc_probe_cea708(&mut c, 3, [0x42, 0xE2]);
        assert_eq!(c.cea708.state, Cea708PktState::WaitExtBlockHeader);

        // Extended service ID = 8 (0x08), then 1 byte payload
        cc_probe_cea708(&mut c, 2, [0x08, 0x55]);
        // extsid=8 => 1<<7 = 128 => 128+127 = 0xFF
        assert_eq!(c.i_708channels, 0xFF);
        assert_eq!(c.cea708.state, Cea708PktState::End);

        // Discontinuous sequence (seq=3 after seq=1) resets to End
        cc_probe_cea708(&mut c, 3, [0xC2, 0x41]);
        assert_eq!(c.cea708.seq, 3);
        assert_eq!(c.cea708.pktsize, 0);
        assert_eq!(c.cea708.state, Cea708PktState::End);
    }

    #[test]
    fn test_probe_and_extract_ga94_directv_dvd_cdp() {
        // 1) ATSC GA94
        let mut c = CcData::new();
        let ga94 = [
            0x47, 0x41, 0x39, 0x34, 0x03, // GA94 + 0x03
            0x41, // process=1, count=1
            0xFF, // reserved
            0xFC, 0x20, 0x21, // field 0
            0xFF, // marker
        ];
        cc_probe_and_extract(&mut c, true, &ga94);
        assert_eq!(c.i_payload_type, CcPayloadType::Ga94);
        assert!(c.b_reorder);
        assert_eq!(c.data(), &[0xFC, 0x20, 0x21]);

        // 2) DIRECTV GA94
        let mut c_dtv = CcData::new();
        let directv = [0x03, 0x06, 0x41, 0xFF, 0xFD, 0x41, 0x42, 0xFF];
        cc_probe_and_extract(&mut c_dtv, true, &directv);
        assert_eq!(c_dtv.i_payload_type, CcPayloadType::Ga94);
        assert_eq!(c_dtv.data(), &[0xFD, 0x41, 0x42]);

        // 3) DVD
        let mut c_dvd = CcData::new();
        // cc_block_count=1 (2 entries), truncate=0 => p_src[4] = 0x02
        let dvd = [
            0x43, 0x43, 0x01, 0xF8, 0x02, // header + count
            0xFE, 0x11, 0x22, // alignment=0x7F, odd=0 => even_field=1
            0xFF, 0x33, 0x44, // alignment=0x7F, odd=1 => even_field=0
        ];
        cc_probe_and_extract(&mut c_dvd, true, &dvd);
        assert_eq!(c_dvd.i_payload_type, CcPayloadType::Dvd);
        assert!(!c_dvd.b_reorder);
        assert_eq!(c_dvd.data(), &[0xFD, 0x11, 0x22, 0xFC, 0x33, 0x44]);

        // 4) SMPTE ST 334-2 CDP with timecode + cc_data
        let mut c_cdp = CcData::new();
        let cdp = [
            0x96, 0x69, 17, 0x00, // magic, length=17, rate
            CDP_FLAG_TIME_CODE_PRESENT | CDP_FLAG_CC_DATA_PRESENT,
            0x00, 0x00, // hdr seq
            0x71, 0x00, 0x00, 0x00, 0x00, // 5-byte timecode section
            0x72, 0xE1, // ccdata_section marker 0x72, count=1
            0xFC, 0x55, 0x66,
        ];
        cc_probe_and_extract(&mut c_cdp, true, &cdp);
        assert_eq!(c_cdp.i_payload_type, CcPayloadType::Cdp);
        assert!(!c_cdp.b_reorder);
        assert_eq!(c_cdp.data(), &[0xFC, 0x55, 0x66]);
    }

    #[test]
    fn test_scte20_replaytv_and_payload_hysteresis() {
        // SCTE-20: header 0x03 0x81, cc_count=1, field_idx=1, cc=[0x41, 0x42]
        let scte20 = [0x03, 0x81, 0x08, 0x82, 0x09, 0x0A];

        let mut c_tff = CcData::new();
        cc_probe_and_extract(&mut c_tff, true, &scte20);
        assert_eq!(c_tff.i_payload_type, CcPayloadType::Scte20);
        assert!(c_tff.b_reorder);
        assert_eq!(c_tff.data(), &[0xFC, 0x41, 0x42]);

        let mut c_bff = CcData::new();
        cc_probe_and_extract(&mut c_bff, false, &scte20);
        assert_eq!(c_bff.data(), &[0xFD, 0x41, 0x42]);

        // Hysteresis: 49 other-type packets are ignored; 50th switches payload type
        let replaytv = [0xBB, 0x02, 0x10, 0x20, 0xCC, 0x02, 0x30, 0x40];
        c_tff.flush();
        for _ in 0..49 {
            cc_probe_and_extract(&mut c_tff, true, &replaytv);
            assert_eq!(c_tff.i_payload_type, CcPayloadType::Scte20);
            assert_eq!(c_tff.i_data, 0);
        }
        cc_probe_and_extract(&mut c_tff, true, &replaytv);
        assert_eq!(c_tff.i_payload_type, CcPayloadType::ReplayTv);
        assert!(!c_tff.b_reorder);
        // Byte 0 of chunk 0 = 0xBB -> (0xBB & 0x02) >> 1 = 1; chunk 1 = 0xCC -> 0
        assert_eq!(c_tff.data(), &[0xFD, 0x10, 0x20, 0xFC, 0x30, 0x40]);
    }
}
