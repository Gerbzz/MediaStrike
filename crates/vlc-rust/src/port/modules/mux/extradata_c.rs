//! Pure-Rust port of `videolan/vlc` `modules/mux/extradata.c` (and `modules/mux/extradata.h`):
//! muxing extradata builder/gatherer for ISOBMFF (`av01`, `a52 `, `eac3`, `h264`, `hevc`).
//!
//! Upstream provenance:
//! - Source: `modules/mux/extradata.c` (Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

/// FourCC for AV1 (`"av01"`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
/// FourCC for AC-3 / A52 (`"a52 "`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// FourCC for Enhanced AC-3 (`"eac3"`).
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
/// FourCC for H.264 / AVC (`"h264"`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for H.265 / HEVC (`"hevc"`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Minimum AC-3 / E-AC-3 header size required by `vlc_a52_header_Parse` (`VLC_A52_MIN_HEADER_SIZE`).
pub const VLC_A52_MIN_HEADER_SIZE: usize = 8;

const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

const H264_SPS_ID_MAX: usize = 31;
const H264_PPS_ID_MAX: usize = 255;
const H264_SPSEXT_ID_MAX: usize = H264_SPS_ID_MAX;
const H264_MAX_NUM_SPS: usize = H264_SPS_ID_MAX + 1;
const H264_MAX_NUM_PPS: usize = H264_PPS_ID_MAX + 1;
const H264_MAX_NUM_SPSEXT: usize = H264_SPSEXT_ID_MAX + 1;

const H264_NAL_SPS: u8 = 7;
const H264_NAL_PPS: u8 = 8;
const H264_NAL_SPS_EXT: u8 = 13;

const HEVC_VPS_ID_MAX: usize = 15;
const HEVC_SPS_ID_MAX: usize = 15;
const HEVC_PPS_ID_MAX: usize = 63;
const HEVC_MAX_NUM_VPS: usize = HEVC_VPS_ID_MAX + 1;
const HEVC_MAX_NUM_SPS: usize = HEVC_SPS_ID_MAX + 1;
const HEVC_MAX_NUM_PPS: usize = HEVC_PPS_ID_MAX + 1;

const HEVC_NAL_VPS: u8 = 32;
const HEVC_NAL_SPS: u8 = 33;
const HEVC_NAL_PPS: u8 = 34;

const AV1_OPERATING_POINTS_COUNT: usize = 32;
const SELECT_SCREEN_CONTENT_TOOLS: u8 = 2;
const SELECT_INTEGER_MV: u8 = 2;

/// Extradata container target type (`enum mux_extradata_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MuxExtradataType {
    /// ISO Base Media File Format (`EXTRADATA_ISOBMFF`).
    Isobmff,
}

/// Alias matching upstream `enum mux_extradata_type_e`.
pub type mux_extradata_type_e = MuxExtradataType;
/// Constant matching upstream `EXTRADATA_ISOBMFF`.
pub const EXTRADATA_ISOBMFF: MuxExtradataType = MuxExtradataType::Isobmff;

/// Callback table for a codec-specific extradata builder (`struct mux_extradata_builder_cb`).
#[derive(Copy, Clone)]
pub struct MuxExtradataBuilderCb {
    pub pf_init: Option<fn(&mut MuxExtradataBuilder) -> VlcResult<()>>,
    pub pf_feed: fn(&mut MuxExtradataBuilder, &[u8]),
    pub pf_deinit: fn(&mut MuxExtradataBuilder),
}

impl fmt::Debug for MuxExtradataBuilderCb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MuxExtradataBuilderCb")
            .field("has_init", &self.pf_init.is_some())
            .finish()
    }
}

/// Muxing extradata builder/gatherer (`struct mux_extradata_builder_t`).
#[derive(Debug)]
pub struct MuxExtradataBuilder {
    cb: MuxExtradataBuilderCb,
    extra: Vec<u8>,
    fcc: VlcFourcc,
}

/// Alias matching upstream `mux_extradata_builder_t`.
pub type mux_extradata_builder_t = MuxExtradataBuilder;

impl Drop for MuxExtradataBuilder {
    fn drop(&mut self) {
        (self.cb.pf_deinit)(self);
    }
}

impl MuxExtradataBuilder {
    /// Creates a new extradata builder for the given codec FourCC and container type.
    pub fn new(fcc: VlcFourcc, extradata_type: MuxExtradataType) -> Option<Self> {
        let cb = MAPPINGS
            .iter()
            .find(|m| m.extradata_type == extradata_type && m.fcc == fcc)
            .map(|m| m.cb)?;

        let mut builder = Self {
            cb,
            extra: Vec::new(),
            fcc,
        };

        if let Some(init) = builder.cb.pf_init {
            if init(&mut builder).is_err() {
                return None;
            }
        }

        Some(builder)
    }

    /// Feeds elementary stream packet bytes into the extradata builder.
    pub fn feed(&mut self, data: &[u8]) {
        (self.cb.pf_feed)(self, data);
    }

    /// Returns the built extradata bytes (empty if not yet gathered).
    pub fn get(&self) -> &[u8] {
        &self.extra
    }

    /// Returns the target codec FourCC.
    pub fn fourcc(&self) -> VlcFourcc {
        self.fcc
    }
}

/// Creates a new extradata builder (`mux_extradata_builder_New`).
pub fn mux_extradata_builder_New(
    fcc: VlcFourcc,
    extradata_type: MuxExtradataType,
) -> Option<MuxExtradataBuilder> {
    MuxExtradataBuilder::new(fcc, extradata_type)
}

/// Destroys an extradata builder (`mux_extradata_builder_Delete`).
pub fn mux_extradata_builder_Delete(_m: MuxExtradataBuilder) {}

/// Feeds data into the extradata builder (`mux_extradata_builder_Feed`).
pub fn mux_extradata_builder_Feed(m: &mut MuxExtradataBuilder, data: &[u8]) {
    m.feed(data);
}

/// Retrieves the gathered extradata slice (`mux_extradata_builder_Get`).
pub fn mux_extradata_builder_Get(m: &MuxExtradataBuilder) -> &[u8] {
    m.get()
}

struct Mapping {
    extradata_type: MuxExtradataType,
    fcc: VlcFourcc,
    cb: MuxExtradataBuilderCb,
}

const AC3_CB: MuxExtradataBuilderCb = MuxExtradataBuilderCb {
    pf_init: None,
    pf_feed: ac3_extradata_builder_feed,
    pf_deinit: generic_free_extra_deinit,
};

const EAC3_CB: MuxExtradataBuilderCb = MuxExtradataBuilderCb {
    pf_init: None,
    pf_feed: eac3_extradata_builder_feed,
    pf_deinit: generic_free_extra_deinit,
};

const AV1_CB: MuxExtradataBuilderCb = MuxExtradataBuilderCb {
    pf_init: None,
    pf_feed: av1_extradata_builder_feed,
    pf_deinit: generic_free_extra_deinit,
};

const HXXX_CB: MuxExtradataBuilderCb = MuxExtradataBuilderCb {
    pf_init: None,
    pf_feed: hxxx_extradata_builder_feed,
    pf_deinit: hxxx_extradata_builder_deinit,
};

const MAPPINGS: &[Mapping] = &[
    Mapping {
        extradata_type: EXTRADATA_ISOBMFF,
        fcc: VLC_CODEC_AV1,
        cb: AV1_CB,
    },
    Mapping {
        extradata_type: EXTRADATA_ISOBMFF,
        fcc: VLC_CODEC_A52,
        cb: AC3_CB,
    },
    Mapping {
        extradata_type: EXTRADATA_ISOBMFF,
        fcc: VLC_CODEC_EAC3,
        cb: EAC3_CB,
    },
    Mapping {
        extradata_type: EXTRADATA_ISOBMFF,
        fcc: VLC_CODEC_H264,
        cb: HXXX_CB,
    },
    Mapping {
        extradata_type: EXTRADATA_ISOBMFF,
        fcc: VLC_CODEC_HEVC,
        cb: HXXX_CB,
    },
];

fn generic_free_extra_deinit(m: &mut MuxExtradataBuilder) {
    m.extra.clear();
}

fn hxxx_extradata_builder_deinit(m: &mut MuxExtradataBuilder) {
    m.extra.clear();
}

// ============================================================================
// Bitstream reader/writer (mirroring include/vlc_bits.h)
// ============================================================================

struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    bits_left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            bits_left: 0,
            error: false,
        }
    }

    fn refill(&mut self) -> bool {
        if self.bits_left > 0 {
            return true;
        }
        if self.byte_idx >= self.data.len() {
            return false;
        }
        self.bits_left = 8;
        true
    }

    fn has_error(&self) -> bool {
        self.error
    }

    fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if !self.refill() {
            self.error = true;
            return;
        }
        if count >= self.bits_left as usize {
            count -= self.bits_left as usize;
            self.bits_left = 0;
            self.byte_idx += 1;

            let bytes = count / 8;
            if bytes > 0 {
                match self.byte_idx.checked_add(bytes) {
                    Some(next) if next <= self.data.len() => self.byte_idx = next,
                    _ => {
                        self.byte_idx = self.data.len();
                        self.error = true;
                        return;
                    }
                }
            }

            let rem = (count % 8) as u8;
            if rem > 0 {
                if self.refill() {
                    self.bits_left = 8 - rem;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.bits_left -= count as u8;
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        let mut result: u32 = 0;
        while count > 0 {
            if !self.refill() {
                self.error = true;
                break;
            }
            let cur = self.data[self.byte_idx] as u32;
            if self.bits_left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.bits_left - count;
                result |= (cur >> shr) & mask;
                self.bits_left -= count;
                break;
            } else {
                let take = self.bits_left;
                let mask = (1u32 << take) - 1;
                let shl = count - take;
                if shl >= 32 {
                    result = 0;
                } else {
                    result |= (cur & mask) << shl;
                }
                count -= take;
                self.bits_left = 0;
                self.byte_idx += 1;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }

        result
    }

    fn read1(&mut self) -> u32 {
        if !self.refill() {
            self.error = true;
            return 0;
        }
        self.bits_left -= 1;
        let bit = ((self.data[self.byte_idx] >> self.bits_left) & 0x01) as u32;
        if self.bits_left == 0 {
            self.byte_idx += 1;
        }
        bit
    }

    fn align(&mut self) {
        if self.bits_left % 8 != 0 {
            self.bits_left = 0;
            self.byte_idx += 1;
        }
    }

    fn read_ue(&mut self) -> u32 {
        let mut i: u8 = 0;
        while !self.error && self.read1() == 0 && self.byte_idx < self.data.len() && i < 31 {
            i += 1;
        }
        ((1u32 << i) - 1).wrapping_add(self.read(i))
    }
}

struct BitWriter {
    buf: Vec<u8>,
    bit_pos: usize,
}

impl BitWriter {
    fn with_capacity(bytes: usize) -> Self {
        Self {
            buf: Vec::with_capacity(bytes),
            bit_pos: 0,
        }
    }

    fn write(&mut self, mut count: u8, bits: u32) {
        while count > 0 {
            count -= 1;
            let byte_idx = self.bit_pos / 8;
            let bit_in_byte = 7 - (self.bit_pos % 8);
            if byte_idx >= self.buf.len() {
                self.buf.push(0);
            }
            if ((bits >> count) & 1) != 0 {
                self.buf[byte_idx] |= 1u8 << bit_in_byte;
            }
            self.bit_pos += 1;
        }
    }

    fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

// ============================================================================
// AC-3 / E-AC-3 (mirroring modules/packetizer/a52.h + extradata.c)
// ============================================================================

#[derive(Default)]
struct A52BitstreamInfo {
    fscod: u8,
    frmsizcod: u8,
    bsid: u8,
    bsmod: u8,
    acmod: u8,
    lfeon: u8,
    eac3_strmtyp: u8,
    eac3_frmsiz: u16,
    eac3_fscod2: u8,
    eac3_numblkscod: u8,
    eac3_substreamid: u8,
}

fn vlc_a52_parse_ac3_bitstream_info(buf: &[u8]) -> Option<A52BitstreamInfo> {
    let mut s = BitReader::new(buf);
    let mut bs = A52BitstreamInfo::default();

    bs.fscod = s.read(2) as u8;
    if bs.fscod == 3 {
        return None;
    }
    bs.frmsizcod = s.read(6) as u8;
    if bs.frmsizcod >= 38 {
        return None;
    }
    bs.bsid = s.read(5) as u8;
    bs.bsmod = s.read(3) as u8;
    bs.acmod = s.read(3) as u8;
    if (bs.acmod & 0x1) != 0 && bs.acmod != 0x1 {
        s.skip(2); // i_cmixlev
    }
    if (bs.acmod & 0x4) != 0 {
        s.skip(2); // i_surmixlev
    }
    if bs.acmod == 0x2 {
        let _dsurmod = s.read(2);
    }
    bs.lfeon = s.read(1) as u8;

    if s.has_error() {
        return None;
    }
    Some(bs)
}

fn vlc_a52_parse_eac3_bitstream_info(buf: &[u8]) -> Option<A52BitstreamInfo> {
    let mut s = BitReader::new(buf);
    let mut bs = A52BitstreamInfo::default();

    bs.eac3_strmtyp = s.read(2) as u8;
    bs.eac3_substreamid = s.read(3) as u8;
    bs.eac3_frmsiz = s.read(11) as u16;
    if bs.eac3_frmsiz < 2 {
        return None;
    }

    bs.fscod = s.read(2) as u8;
    if bs.fscod == 0x03 {
        bs.eac3_fscod2 = s.read(2) as u8;
        if bs.eac3_fscod2 == 0x03 {
            return None;
        }
        bs.eac3_numblkscod = 0x03;
    } else {
        bs.eac3_numblkscod = s.read(2) as u8;
    }

    bs.acmod = s.read(3) as u8;
    bs.lfeon = s.read1() as u8;
    bs.bsid = s.read(5) as u8;

    if s.has_error() {
        return None;
    }

    if buf.len() <= VLC_A52_MIN_HEADER_SIZE {
        bs.bsmod = 0;
        return Some(bs);
    }

    s.skip(5); // dialnorm
    if s.read1() != 0 {
        s.skip(8); // compr
    }

    if bs.acmod == 0x00 {
        s.skip(5);
        if s.read1() != 0 {
            s.skip(8); // compr2
        }
    }

    if bs.eac3_strmtyp == 0x01 && s.read1() != 0 {
        s.skip(16); // chanmap
    }

    if s.read1() != 0 {
        // mixmdate
        if bs.acmod > 0x02 {
            s.skip(2); // dmixmod
            if (bs.acmod & 0x01) != 0 {
                s.skip(6); // ltrtcmixlev + lorocmixlev
            }
            if (bs.acmod & 0x04) != 0 {
                s.skip(6); // ltrtsurmixlev + lorosurmixlev
            }
        }

        if bs.lfeon != 0 && s.read1() != 0 {
            s.skip(5); // lfemixlevcode
        }

        if bs.eac3_strmtyp == 0x00 {
            if s.read1() != 0 {
                s.skip(6); // pgmscl
            }
            if bs.acmod == 0x00 && s.read1() != 0 {
                s.skip(6); // pgmscl2
            }
            if s.read1() != 0 {
                s.skip(6); // extpgmscl
            }
            let mixdef = s.read(2) as u8;
            if mixdef == 0x01 {
                s.skip(5);
            } else if mixdef == 0x02 {
                s.skip(12);
            } else if mixdef == 0x03 {
                let mixdeflen = s.read(5) as usize + 2;
                for _ in 0..mixdeflen {
                    s.skip(8);
                }
                s.align();
            }
            if bs.acmod < 0x02 {
                if s.read1() != 0 {
                    s.skip(14);
                }
                if bs.acmod == 0x00 && s.read1() != 0 {
                    s.skip(14);
                }
            }
            if s.read1() != 0 {
                const BLKS_PER_SYNC_FRAME: [usize; 4] = [1, 1, 2, 6];
                let nb = BLKS_PER_SYNC_FRAME[bs.eac3_numblkscod as usize & 0x03];
                for _ in 0..nb {
                    if bs.eac3_numblkscod == 0x00 {
                        s.skip(5);
                    }
                }
            }
        }
    }

    if s.read1() != 0 {
        bs.bsmod = s.read(3) as u8;
    } else {
        bs.bsmod = 0;
    }

    Some(bs)
}

fn ac3_extradata_builder_feed(m: &mut MuxExtradataBuilder, data: &[u8]) {
    if !m.extra.is_empty()
        || data.len() < VLC_A52_MIN_HEADER_SIZE
        || data[0] != 0x0B
        || data[1] != 0x77
    {
        return;
    }

    let Some(bsi) = vlc_a52_parse_ac3_bitstream_info(&data[4..VLC_A52_MIN_HEADER_SIZE]) else {
        return;
    };

    let mut s = BitWriter::with_capacity(3);
    s.write(2, bsi.fscod as u32);
    s.write(5, bsi.bsid as u32);
    s.write(3, bsi.bsmod as u32);
    s.write(3, bsi.acmod as u32);
    s.write(1, bsi.lfeon as u32);
    s.write(5, (bsi.frmsizcod >> 1) as u32); // bit_rate_code
    s.write(5, 0); // reserved
    m.extra = s.into_bytes();
}

fn eac3_extradata_builder_feed(m: &mut MuxExtradataBuilder, data: &[u8]) {
    if !m.extra.is_empty()
        || data.len() < VLC_A52_MIN_HEADER_SIZE
        || data[0] != 0x0B
        || data[1] != 0x77
    {
        return;
    }

    let Some(bsi) = vlc_a52_parse_eac3_bitstream_info(&data[2..]) else {
        return;
    };

    const FSCOD_SAMPLERATES: [u32; 3] = [48000, 44100, 32000];
    let Some(&fs) = FSCOD_SAMPLERATES.get(bsi.fscod as usize) else {
        return;
    };

    let mut numblks = bsi.eac3_numblkscod as u32 + 1;
    if numblks > 3 {
        numblks = 6;
    }
    let data_rate = ((bsi.eac3_frmsiz as u32 + 1) * fs) / (numblks << 4); // F.6.2.2

    let mut s = BitWriter::with_capacity(5);
    s.write(13, data_rate);
    s.write(3, 0); // num_ind_sub - 1
    s.write(2, bsi.fscod as u32);
    s.write(5, bsi.bsid as u32);
    s.write(5, bsi.bsmod as u32);
    s.write(3, bsi.acmod as u32);
    s.write(1, bsi.lfeon as u32);
    s.write(3, 0); // reserved
    s.write(4, 0); // num_dep_sub
    s.write(1, 0); // reserved
    m.extra = s.into_bytes();
}

// ============================================================================
// AV1 OBU parser & DecoderConfigurationRecord (mirroring packetizer/av1_obu.*)
// ============================================================================

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
enum Av1ObuType {
    SequenceHeader = 1,
    Other = 0,
}

fn leb128(buf: &[u8]) -> Option<(u64, usize)> {
    let mut val: u64 = 0;
    for (i, &byte) in buf.iter().take(8).enumerate() {
        val |= ((byte & 0x7F) as u64) << (i * 7);
        if (byte & 0x80) == 0 {
            return Some((val, i + 1));
        }
    }
    None
}

fn av1_obu_get_type(buf: &[u8]) -> Av1ObuType {
    match (buf[0] >> 3) & 0x0F {
        1 => Av1ObuType::SequenceHeader,
        _ => Av1ObuType::Other,
    }
}

fn av1_obu_has_size_field(buf: &[u8]) -> bool {
    (buf[0] & 0x02) != 0
}

fn av1_obu_has_extension_field(buf: &[u8]) -> bool {
    (buf[0] & 0x04) != 0
}

fn av1_obu_is_valid(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0x81) == 0
}

struct Av1ObuIterator<'a> {
    rem: &'a [u8],
}

impl<'a> Av1ObuIterator<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { rem: data }
    }
}

impl<'a> Iterator for Av1ObuIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if !av1_obu_is_valid(self.rem) {
            return None;
        }
        if !av1_obu_has_size_field(self.rem) {
            let obu = self.rem;
            self.rem = &[];
            return Some(obu);
        }

        let ext = usize::from(av1_obu_has_extension_field(self.rem));
        if self.rem.len() < 1 + ext {
            return None;
        }
        let (obu_size, len_bytes) = leb128(&self.rem[1 + ext..])?;
        if obu_size > u32::MAX as u64 {
            return None;
        }
        let total_len = (obu_size as usize)
            .checked_add(len_bytes)?
            .checked_add(ext)?
            .checked_add(1)?;
        if total_len > self.rem.len() {
            return None;
        }
        let (obu, rest) = self.rem.split_at(total_len);
        self.rem = rest;
        Some(obu)
    }
}

#[derive(Copy, Clone, Default)]
struct Av1OperatingPoint {
    seq_level_idx: u8,
    seq_tier: u8,
}

#[derive(Default)]
struct Av1ColorConfig {
    high_bitdepth: u8,
    twelve_bit: u8,
    mono_chrome: u8,
    subsampling_x: u8,
    subsampling_y: u8,
    chroma_sample_position: u8,
}

#[derive(Default)]
struct Av1SequenceHeader {
    seq_profile: u8,
    operating_points: [Av1OperatingPoint; AV1_OPERATING_POINTS_COUNT],
    color_config: Av1ColorConfig,
}

fn av1_read_header(bs: &mut BitReader<'_>) -> bool {
    if bs.read1() != 0 {
        return false;
    }
    let _obu_type = bs.read(4);
    let obu_extension_flag = bs.read1();
    let obu_has_size_field = bs.read1();
    if bs.read1() != 0 {
        return false;
    }
    if obu_extension_flag != 0 {
        let _temporal_id = bs.read(3);
        let _spatial_id = bs.read(2);
        bs.skip(3);
    }
    if obu_has_size_field != 0 {
        for i in 0..8u8 {
            let v = bs.read(8) as u8;
            if (v & 0x80) == 0 {
                break;
            }
            if i == 7 {
                return false;
            }
        }
    }
    !bs.has_error()
}

fn av1_parse_color_config(bs: &mut BitReader<'_>, seq_profile: u8) -> Av1ColorConfig {
    let mut cc = Av1ColorConfig {
        high_bitdepth: bs.read1() as u8,
        ..Av1ColorConfig::default()
    };
    if seq_profile == 2 && cc.high_bitdepth != 0 {
        cc.twelve_bit = bs.read1() as u8;
    }
    if seq_profile != 1 {
        cc.mono_chrome = bs.read1() as u8;
    }
    let bit_depth = if cc.twelve_bit != 0 {
        12
    } else if cc.high_bitdepth != 0 {
        10
    } else {
        8
    };

    let color_description_present_flag = bs.read1();
    let (color_primaries, transfer_characteristics, matrix_coefficients) =
        if color_description_present_flag != 0 {
            (bs.read(8) as u8, bs.read(8) as u8, bs.read(8) as u8)
        } else {
            (2, 2, 2)
        };

    if cc.mono_chrome != 0 {
        let _color_range = bs.read1();
        cc.subsampling_x = 1;
        cc.subsampling_y = 1;
    } else if color_primaries == 1 && transfer_characteristics == 13 && matrix_coefficients == 0 {
        cc.subsampling_x = 0;
        cc.subsampling_y = 0;
    } else {
        let _color_range = bs.read1();
        if seq_profile > 1 {
            if bit_depth == 12 {
                cc.subsampling_x = bs.read1() as u8;
                cc.subsampling_y = if cc.subsampling_x != 0 {
                    bs.read1() as u8
                } else {
                    0
                };
            } else {
                cc.subsampling_x = 1;
                cc.subsampling_y = 0;
            }
        } else if seq_profile == 1 {
            cc.subsampling_x = 0;
            cc.subsampling_y = 0;
        } else {
            cc.subsampling_x = 1;
            cc.subsampling_y = 1;
        }

        if cc.subsampling_x != 0 && cc.subsampling_y != 0 {
            cc.chroma_sample_position = bs.read(2) as u8;
        }
    }

    let _separate_uv_delta_q = bs.read1();
    cc
}

fn av1_obu_parse_sequence_header(data: &[u8]) -> Option<Av1SequenceHeader> {
    let mut bs = BitReader::new(data);
    if !av1_read_header(&mut bs) {
        return None;
    }

    let mut seq = Av1SequenceHeader {
        seq_profile: bs.read(3) as u8,
        operating_points: [Av1OperatingPoint::default(); AV1_OPERATING_POINTS_COUNT],
        color_config: Av1ColorConfig::default(),
    };

    let _still_picture = bs.read1();
    let reduced_still_picture_header = bs.read1();
    if reduced_still_picture_header != 0 {
        seq.operating_points[0].seq_level_idx = bs.read(5) as u8;
    } else {
        let timing_info_present_flag = bs.read1();
        let mut decoder_model_info_present_flag = 0;
        let mut buffer_delay_length_minus_1 = 0u8;
        if timing_info_present_flag != 0 {
            bs.skip(32); // num_units_in_display_tick
            bs.skip(32); // time_scale
            if bs.read1() != 0 {
                let _ = bs.read_ue(); // num_ticks_per_picture_minus_1
            }
            decoder_model_info_present_flag = bs.read1();
            if decoder_model_info_present_flag != 0 {
                buffer_delay_length_minus_1 = bs.read(5) as u8;
                bs.skip(32 + 5 + 5);
            }
        }

        let initial_display_delay_present_flag = bs.read1();
        let operating_points_cnt_minus_1 = bs.read(5) as usize;
        for i in 0..=operating_points_cnt_minus_1 {
            let _idc = bs.read(12);
            let seq_level_idx = bs.read(5) as u8;
            let seq_tier = if seq_level_idx > 7 {
                bs.read1() as u8
            } else {
                0
            };
            if i < AV1_OPERATING_POINTS_COUNT {
                seq.operating_points[i].seq_level_idx = seq_level_idx;
                seq.operating_points[i].seq_tier = seq_tier;
            }
            if decoder_model_info_present_flag != 0 && bs.read1() != 0 {
                let delay_bits = 1usize + buffer_delay_length_minus_1 as usize;
                bs.skip(delay_bits * 2 + 1);
            }
            if initial_display_delay_present_flag != 0 && bs.read1() != 0 {
                bs.skip(4);
            }
        }
    }

    let frame_width_bits_minus_1 = bs.read(4) as u8;
    let frame_height_bits_minus_1 = bs.read(4) as u8;
    let _max_frame_width_minus_1 = bs.read(1 + frame_width_bits_minus_1);
    let _max_frame_height_minus_1 = bs.read(1 + frame_height_bits_minus_1);

    if reduced_still_picture_header == 0 {
        let frame_id_numbers_present_flag = bs.read1();
        if frame_id_numbers_present_flag != 0 {
            bs.skip(4 + 3);
        }
    }

    bs.skip(3); // use_128x128_superblock, enable_filter_intra, enable_intra_edge_filter
    if reduced_still_picture_header == 0 {
        bs.skip(4); // interintra, masked, warped, dual_filter
        let enable_order_hint = bs.read1();
        if enable_order_hint != 0 {
            bs.skip(2); // jnt_comp, ref_frame_mvs
        }
        let seq_choose_screen_content_tools = bs.read1();
        let seq_force_screen_content_tools = if seq_choose_screen_content_tools == 0 {
            bs.read1() as u8
        } else {
            SELECT_SCREEN_CONTENT_TOOLS
        };
        if seq_force_screen_content_tools != 0 {
            let seq_choose_integer_mv = bs.read1();
            if seq_choose_integer_mv == 0 {
                let _ = SELECT_INTEGER_MV;
                bs.skip(1);
            }
        }
        if enable_order_hint != 0 {
            bs.skip(3); // order_hint_bits_minus_1
        }
    }

    bs.skip(3); // enable_superres, enable_cdef, enable_restoration
    seq.color_config = av1_parse_color_config(&mut bs, seq.seq_profile);
    if bs.has_error() {
        return None;
    }
    let _film_grain_params_present = bs.read1();
    Some(seq)
}

fn av1_create_decoder_configuration_record(seq: &Av1SequenceHeader, obu: &[u8]) -> Vec<u8> {
    let mut w = BitWriter::with_capacity(4 + obu.len());
    w.write(1, 1); // marker = 1
    w.write(7, 1); // version = 1
    w.write(3, seq.seq_profile as u32);
    w.write(5, seq.operating_points[0].seq_level_idx as u32);

    w.write(1, seq.operating_points[0].seq_tier as u32);
    w.write(1, seq.color_config.high_bitdepth as u32);
    w.write(1, seq.color_config.twelve_bit as u32);
    w.write(1, seq.color_config.mono_chrome as u32);
    w.write(1, seq.color_config.subsampling_x as u32);
    w.write(1, seq.color_config.subsampling_y as u32);
    w.write(2, seq.color_config.chroma_sample_position as u32);

    w.write(3, 0); // reserved = 0
    w.write(1, 0); // initial_presentation_delay_present = 0
    w.write(4, 0); // reserved = 0

    let mut out = w.into_bytes();
    out.extend_from_slice(obu);
    out
}

fn av1_extradata_builder_feed(m: &mut MuxExtradataBuilder, data: &[u8]) {
    if !m.extra.is_empty() {
        return;
    }

    for obu in Av1ObuIterator::new(data) {
        if av1_obu_get_type(obu) != Av1ObuType::SequenceHeader {
            continue;
        }
        if let Some(sh) = av1_obu_parse_sequence_header(obu) {
            m.extra = av1_create_decoder_configuration_record(&sh, obu);
        }
        break;
    }
}

// ============================================================================
// H.264 / HEVC Annex B extradata builder (mirroring hxxx_helper + hxxx_nal)
// ============================================================================

fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    if data.len() < 3 {
        return None;
    }
    (0..=data.len() - 3).find(|&i| data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1)
}

fn hxxx_strip_annexb_startcode(mut data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    while !data.is_empty() && data[0] <= 1 {
        bitflow = (bitflow << 1) | u32::from(data[0] == 0);
        data = &data[1..];
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(data);
            }
            return None;
        }
    }
    None
}

struct HxxxAnnexBIterator<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> HxxxAnnexBIterator<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }
}

impl<'a> Iterator for HxxxAnnexBIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        let start_rel = startcode_find_annexb(&self.data[self.offset..])?;
        let start = self.offset + start_rel;
        let search_from = (start + 3).min(self.data.len());
        let mut end = match startcode_find_annexb(&self.data[search_from..]) {
            Some(rel) => search_from + rel,
            None => self.data.len(),
        };
        while end > start && self.data[end - 1] == 0 {
            end -= 1;
        }
        self.offset = end;
        hxxx_strip_annexb_startcode(&self.data[start..end])
    }
}

fn h264_get_xps_id(nal: &[u8]) -> Option<usize> {
    if nal.len() < 2 {
        return None;
    }
    let (offset, max_id) = match nal[0] & 0x1F {
        H264_NAL_SPS => (4usize, H264_SPS_ID_MAX),
        H264_NAL_PPS => (1usize, H264_PPS_ID_MAX),
        H264_NAL_SPS_EXT => (1usize, H264_SPSEXT_ID_MAX),
        _ => return None,
    };
    if nal.len() <= offset {
        return None;
    }
    let mut bs = BitReader::new(&nal[offset..]);
    let id = bs.read_ue() as usize;
    if bs.has_error() || id > max_id {
        return None;
    }
    Some(id)
}

fn hevc_get_nal_layer(nal: &[u8]) -> u8 {
    ((nal[0] & 0x01) << 6) | (nal[1] >> 3)
}

fn hevc_get_nal_type(nal: &[u8]) -> u8 {
    (nal[0] & 0x7E) >> 1
}

fn hevc_get_xps_id(nal: &[u8]) -> Option<usize> {
    if nal.len() < 3 {
        return None;
    }
    let nal_type = hevc_get_nal_type(nal);
    let mut bs = BitReader::new(&nal[2..]);
    if nal_type == HEVC_NAL_PPS {
        let id = bs.read_ue() as usize;
        if bs.has_error() || id > HEVC_PPS_ID_MAX {
            return None;
        }
        Some(id)
    } else {
        let id = bs.read(4) as usize;
        let max_id = if nal_type == HEVC_NAL_SPS {
            HEVC_SPS_ID_MAX
        } else {
            HEVC_VPS_ID_MAX
        };
        if bs.has_error() || id > max_id {
            return None;
        }
        Some(id)
    }
}

fn insert_nal_slot(slots: &mut [Option<Vec<u8>>], count: &mut usize, id: usize, nal: &[u8]) {
    if slots.iter().flatten().any(|existing| existing.as_slice() == nal) {
        return;
    }
    if slots[id].is_none() {
        *count += 1;
    }
    slots[id] = Some(nal.to_vec());
}

fn append_annexb_nals(out: &mut Vec<u8>, slots: &[Option<Vec<u8>>]) {
    for nal in slots.iter().flatten() {
        out.extend_from_slice(&ANNEXB_STARTCODE4);
        out.extend_from_slice(nal);
    }
}

struct HxxxHelper {
    codec: VlcFourcc,
    h264_sps: Vec<Option<Vec<u8>>>,
    h264_pps: Vec<Option<Vec<u8>>>,
    h264_spsext: Vec<Option<Vec<u8>>>,
    h264_sps_count: usize,
    h264_pps_count: usize,
    hevc_vps: Vec<Option<Vec<u8>>>,
    hevc_sps: Vec<Option<Vec<u8>>>,
    hevc_pps: Vec<Option<Vec<u8>>>,
    hevc_vps_count: usize,
    hevc_sps_count: usize,
    hevc_pps_count: usize,
}

impl HxxxHelper {
    fn new(codec: VlcFourcc) -> Self {
        Self {
            codec,
            h264_sps: vec![None; H264_MAX_NUM_SPS],
            h264_pps: vec![None; H264_MAX_NUM_PPS],
            h264_spsext: vec![None; H264_MAX_NUM_SPSEXT],
            h264_sps_count: 0,
            h264_pps_count: 0,
            hevc_vps: vec![None; HEVC_MAX_NUM_VPS],
            hevc_sps: vec![None; HEVC_MAX_NUM_SPS],
            hevc_pps: vec![None; HEVC_MAX_NUM_PPS],
            hevc_vps_count: 0,
            hevc_sps_count: 0,
            hevc_pps_count: 0,
        }
    }

    fn process_buffer(&mut self, data: &[u8]) {
        for nal in HxxxAnnexBIterator::new(data) {
            if nal.len() < 2 {
                break;
            }
            if self.codec == VLC_CODEC_H264 {
                let nal_type = nal[0] & 0x1F;
                match nal_type {
                    H264_NAL_SPS => {
                        let Some(id) = h264_get_xps_id(nal) else {
                            break;
                        };
                        insert_nal_slot(&mut self.h264_sps, &mut self.h264_sps_count, id, nal);
                    }
                    H264_NAL_PPS => {
                        let Some(id) = h264_get_xps_id(nal) else {
                            break;
                        };
                        insert_nal_slot(&mut self.h264_pps, &mut self.h264_pps_count, id, nal);
                    }
                    H264_NAL_SPS_EXT => {
                        let Some(id) = h264_get_xps_id(nal) else {
                            break;
                        };
                        let mut dummy = 0usize;
                        insert_nal_slot(&mut self.h264_spsext, &mut dummy, id, nal);
                    }
                    _ => {}
                }
            } else if self.codec == VLC_CODEC_HEVC {
                if hevc_get_nal_layer(nal) > 0 {
                    continue;
                }
                match hevc_get_nal_type(nal) {
                    HEVC_NAL_VPS => {
                        let Some(id) = hevc_get_xps_id(nal) else {
                            break;
                        };
                        insert_nal_slot(&mut self.hevc_vps, &mut self.hevc_vps_count, id, nal);
                    }
                    HEVC_NAL_SPS => {
                        let Some(id) = hevc_get_xps_id(nal) else {
                            break;
                        };
                        insert_nal_slot(&mut self.hevc_sps, &mut self.hevc_sps_count, id, nal);
                    }
                    HEVC_NAL_PPS => {
                        let Some(id) = hevc_get_xps_id(nal) else {
                            break;
                        };
                        insert_nal_slot(&mut self.hevc_pps, &mut self.hevc_pps_count, id, nal);
                    }
                    _ => {}
                }
            }
        }
    }

    fn has_config(&self) -> bool {
        if self.codec == VLC_CODEC_H264 {
            self.h264_sps_count > 0 && self.h264_pps_count > 0
        } else {
            self.hevc_vps_count > 0 && self.hevc_sps_count > 0 && self.hevc_pps_count > 0
        }
    }

    fn get_annexb_extradata(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.codec == VLC_CODEC_H264 {
            append_annexb_nals(&mut out, &self.h264_sps);
            append_annexb_nals(&mut out, &self.h264_pps);
            append_annexb_nals(&mut out, &self.h264_spsext);
        } else {
            append_annexb_nals(&mut out, &self.hevc_vps);
            append_annexb_nals(&mut out, &self.hevc_sps);
            append_annexb_nals(&mut out, &self.hevc_pps);
        }
        out
    }
}

fn hxxx_extradata_builder_feed(m: &mut MuxExtradataBuilder, data: &[u8]) {
    if !m.extra.is_empty() {
        return;
    }

    let mut hh = HxxxHelper::new(m.fcc);
    hh.process_buffer(data);
    if hh.has_config() && m.extra.is_empty() {
        m.extra = hh.get_annexb_extradata();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_codec_returns_none() {
        let unknown = VlcFourcc::from_bytes(*b"mp4a");
        assert!(mux_extradata_builder_New(unknown, EXTRADATA_ISOBMFF).is_none());
    }

    #[test]
    fn ac3_extradata_builds_dac3_bytes() {
        let mut builder =
            mux_extradata_builder_New(VLC_CODEC_A52, EXTRADATA_ISOBMFF).expect("ac3 builder");

        // Syncword 0x0B77, CRC 0x0000, then BSI:
        // fscod=0 (2b), frmsizcod=36 (6b -> 100100),
        // bsid=8 (5b -> 01000), bsmod=0 (3b),
        // acmod=7 (3b -> 111, 3F+2R => cmixlev 2b + surmixlev 2b skipped),
        // lfeon=1 (1b)
        // Byte 4: 00_100100 = 0x24
        // Byte 5: 01000_000 = 0x40
        // Byte 6: 111_00_00_1 = 0xE1
        // Byte 7: 0x00
        let ac3_frame = [0x0B, 0x77, 0x00, 0x00, 0x24, 0x40, 0xE1, 0x00];
        mux_extradata_builder_Feed(&mut builder, &ac3_frame);

        let extra = mux_extradata_builder_Get(&builder);
        assert_eq!(extra.len(), 3);
        // dac3 bits: fscod(00) bsid(01000) bsmod(000) acmod(111) lfeon(1) bit_rate_code(18=10010) reserved(00000)
        // 00010000 00111110 01000000 = [0x10, 0x3E, 0x40]
        assert_eq!(extra, &[0x10, 0x3E, 0x40]);

        // Subsequent feeds must not overwrite already-gathered extradata.
        mux_extradata_builder_Feed(&mut builder, &[0x0B, 0x77, 0, 0, 0x40, 0x40, 0x00, 0x00]);
        assert_eq!(mux_extradata_builder_Get(&builder), &[0x10, 0x3E, 0x40]);
        mux_extradata_builder_Delete(builder);
    }

    #[test]
    fn eac3_extradata_builds_dec3_bytes() {
        let mut builder =
            mux_extradata_builder_New(VLC_CODEC_EAC3, EXTRADATA_ISOBMFF).expect("eac3 builder");

        // Syncword 0x0B77, followed by E-AC-3 BSI (len > VLC_A52_MIN_HEADER_SIZE):
        // strmtyp=0 (2b), substreamid=0 (3b), frmsiz=191 (11b -> 00010111111) => 0x00, 0xBF
        // fscod=0 (2b), numblkscod=3 (2b -> 6 blocks), acmod=7 (3b), lfeon=1 (1b) => 0b00_11_111_1 = 0x3F
        // bsid=16 (5b -> 10000), dialnorm=0 (5b), compre=0 (1b), ... => 0x80, 0x00, 0x00, 0x00
        let eac3_frame = [0x0B, 0x77, 0x00, 0xBF, 0x3F, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00];
        builder.feed(&eac3_frame);

        let extra = builder.get();
        assert_eq!(extra.len(), 5);
        // data_rate = (191 + 1) * 48000 / (6 << 4) = 192 * 48000 / 96 = 96000? Wait:
        // Wait: 13-bit data_rate wraps/truncates in 13 bits as in upstream bs_write(13, data_rate):
        // Let's verify exact upstream formula: ((191+1)*48000)/(6*16) = 96000 -> masked to 13 bits = 96000 & 0x1FFF = 5888 (0x1700),
        // or for frmsiz=15: (15+1)*48000/96 = 8000, wait: 96000 is 0x17700 -> low 13 bits 0x1700.
        // Header bits:
        // data_rate(13) = 0x1700 -> 1_0111_0000_0000, num_ind_sub_m1(3)=000 => bytes 0..1 = 0xB8, 0x00
        // fscod(2)=00, bsid(5)=10000, bsmod(5)=00000, acmod(3)=111, lfeon(1)=1, res(3)=0, dep(4)=0, res(1)=0
        // byte 2: 00_10000_0 = 0x20
        // byte 3: 0000_111_1 = 0x0F
        // byte 4: 0x00
        assert_eq!(extra, &[0xB8, 0x00, 0x20, 0x0F, 0x00]);
    }

    #[test]
    fn av1_extradata_extracts_sequence_header_into_av1c() {
        let mut builder =
            MuxExtradataBuilder::new(VLC_CODEC_AV1, EXTRADATA_ISOBMFF).expect("av1 builder");

        // Temporal delimiter OBU (type=2, has_size=1, size=0): 0x12, 0x00
        // Sequence header OBU (type=1, has_size=1): 0x0A, size=4, payload:
        //   seq_profile=0 (3b), still_picture=0 (1b), reduced_still_picture_header=1 (1b),
        //   seq_level_idx=8 (5b -> 01000),
        //   frame_width_bits_minus_1=0 (4b), frame_height_bits_minus_1=0 (4b),
        //   max_w=0 (1b), max_h=0 (1b),
        //   use_128x128=0, filter_intra=0, intra_edge=0 (3b),
        //   enable_superres=0, enable_cdef=0, enable_restoration=0 (3b),
        //   color_config: high_bitdepth=0, mono=0, color_desc=0, color_range=0, chroma_sample_pos=0 (2b), sep_uv=0,
        //   film_grain=0
        // Total payload bits = 3+1+1+5 + 4+4+1+1 + 3 + 3 + (1+1+1+1+2+1) + 1 = 34 bits -> 5 bytes!
        // Let's pack 5 bytes cleanly:
        // bits: 000_0_1_010 00_0000_00 00_0_0_000_0 00_0_0_0_0_00 0_0...
        // byte0 = 0b0000_1010 = 0x0A
        // byte1 = 0x00
        // byte2 = 0x00
        // byte3 = 0x00
        // byte4 = 0x00
        let seq_obu = [0x0A, 0x05, 0x0A, 0x00, 0x00, 0x00, 0x00];
        let mut bitstream = vec![0x12, 0x00];
        bitstream.extend_from_slice(&seq_obu);

        builder.feed(&bitstream);
        let extra = builder.get();
        assert_eq!(extra.len(), 4 + seq_obu.len());
        // marker=1, version=1 -> 0x81
        // seq_profile=0, seq_level_idx=8 -> 0x08
        // tier=0, high_bitdepth=0, twelve_bit=0, mono=0, subx=1, suby=1, csp=0 -> 0b0000_1100 = 0x0C
        // reserved=0 -> 0x00
        assert_eq!(&extra[..4], &[0x81, 0x08, 0x0C, 0x00]);
        assert_eq!(&extra[4..], &seq_obu);
    }

    #[test]
    fn h264_and_hevc_extradata_gather_annexb_parameter_sets() {
        // H.264: AnnexB SPS (id=0) + PPS (id=0) + slice
        let mut h264 =
            MuxExtradataBuilder::new(VLC_CODEC_H264, EXTRADATA_ISOBMFF).expect("h264 builder");
        let h264_stream = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1E, 0x80, // SPS (id=0)
            0x00, 0x00, 0x01, 0x68, 0xCE, 0x3C, 0x80, // PPS (id=0)
            0x00, 0x00, 0x01, 0x65, 0x88, 0x84, // IDR slice
        ];
        h264.feed(&h264_stream);
        assert_eq!(
            h264.get(),
            &[
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1E, 0x80,
                0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, 0x3C, 0x80,
            ]
        );

        // HEVC: AnnexB VPS (id=0) + SPS (id=0) + PPS (id=0)
        let mut hevc =
            MuxExtradataBuilder::new(VLC_CODEC_HEVC, EXTRADATA_ISOBMFF).expect("hevc builder");
        let hevc_stream = [
            0x00, 0x00, 0x00, 0x01, 0x40, 0x01, 0x0C, // VPS (type 32, id=0)
            0x00, 0x00, 0x00, 0x01, 0x42, 0x01, 0x01, // SPS (type 33, id=0)
            0x00, 0x00, 0x01, 0x44, 0x01, 0xC0, // PPS (type 34, id=0)
        ];
        hevc.feed(&hevc_stream);
        assert_eq!(
            hevc.get(),
            &[
                0x00, 0x00, 0x00, 0x01, 0x40, 0x01, 0x0C,
                0x00, 0x00, 0x00, 0x01, 0x42, 0x01, 0x01,
                0x00, 0x00, 0x00, 0x01, 0x44, 0x01, 0xC0,
            ]
        );
    }
}
