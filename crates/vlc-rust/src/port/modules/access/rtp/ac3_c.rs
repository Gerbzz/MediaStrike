//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/ac3.c`
//! (RTP AC-3 and E-AC-3 payload format parser, RFC 4184 / RFC 4598).
//!
//! Upstream provenance:
//! - `modules/access/rtp/ac3.c` (Copyright © 2021 Rémi Denis-Courmont)
//! - `modules/packetizer/a52.h` (`vlc_a52_header_Parse` helper declarations)
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use crate::prelude::*;

/// FourCC for standard AC-3 (`a52 `), matching `VLC_CODEC_A52`.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");

/// FourCC for Enhanced AC-3 (`eac3`), matching `VLC_CODEC_EAC3`.
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");

/// Frame flag indicating corrupted or incomplete data (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const VLC_FRAME_FLAG_CORRUPTED: u32 = 0x0400;

/// Minimum AC-3 / E-AC-3 header size required by `parse_a52_header` (`VLC_A52_MIN_HEADER_SIZE`).
pub const VLC_A52_MIN_HEADER_SIZE: usize = 8;

/// RTP AC-3 / E-AC-3 payload header length in bytes (RFC 4184 §4.1.1 / RFC 4598 §4.1).
pub const AC3_PAYLOAD_HEADER_LEN: usize = 2;

/// Default channel count for AC-3 when SDP omits `channel_count`.
pub const AC3_DEFAULT_CHANNELS: u8 = 6;

// Audio channel bitmask constants from `include/vlc_es.h` and `modules/packetizer/a52.h`.
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;

pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x4;

/// E-AC-3 stream type (`strmtyp` field from `vlc_a52_bitstream_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Eac3StreamType {
    Independent = 0,
    Dependent = 1,
    Ac3Convert = 2,
    Reserved = 3,
}

impl Eac3StreamType {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::Independent,
            1 => Self::Dependent,
            2 => Self::Ac3Convert,
            _ => Self::Reserved,
        }
    }
}

/// Codec-specific sub-header details inside [`A52BitstreamInfo`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum A52BitstreamVariant {
    Ac3 {
        dsurmod: u8,
    },
    Eac3 {
        strmtyp: Eac3StreamType,
        frmsiz: u16,
        fscod2: u8,
        numblkscod: u8,
        substreamid: u8,
    },
}

/// Parsed AC-3 / E-AC-3 bitstream sync info (`struct vlc_a52_bitstream_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct A52BitstreamInfo {
    pub fscod: u8,
    pub frmsizcod: u8,
    pub bsid: u8,
    pub bsmod: u8,
    pub acmod: u8,
    pub lfeon: u8,
    pub variant: A52BitstreamVariant,
}

/// Parsed AC-3 / E-AC-3 frame header (`vlc_a52_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct A52Header {
    pub b_eac3: bool,
    pub channels: u32,
    pub channels_conf: u16,
    pub chan_mode: u16,
    pub rate: u32,
    pub bitrate: u32,
    pub size: usize,
    pub samples: u32,
    pub bs: A52BitstreamInfo,
    pub blocks_per_sync_frame: u8,
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_offset: usize,
}

impl<'a> BitReader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, bit_offset: 0 }
    }

    fn read(&mut self, n: u8) -> VlcResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        if n > 32 || self.bit_offset + (n as usize) > self.data.len() * 8 {
            return Err(VlcError::Generic("unexpected end of A/52 bitstream".into()));
        }
        let mut val = 0u32;
        for _ in 0..n {
            let byte = self.data[self.bit_offset >> 3];
            let shift = 7 - (self.bit_offset & 7);
            val = (val << 1) | (((byte >> shift) & 1) as u32);
            self.bit_offset += 1;
        }
        Ok(val)
    }

    fn skip(&mut self, n: u8) -> VlcResult<()> {
        if self.bit_offset + (n as usize) > self.data.len() * 8 {
            return Err(VlcError::Generic("unexpected end of A/52 bitstream".into()));
        }
        self.bit_offset += n as usize;
        Ok(())
    }
}

const ACMOD_CHANNELS: [u16; 8] = [
    AOUT_CHANS_2_0,
    AOUT_CHAN_CENTER,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_3_0_BACK,
    AOUT_CHANS_4_0_BACK,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
];

const FSCOD_SAMPLERATES: [u32; 3] = [48_000, 44_100, 32_000];

/// Table 5.18 Frame Size Code Table (in 16-bit words): `[32K, 44.1K, 48K]`.
const FRMSIZCOD_FSCOD_SIZES: [[u16; 3]; 38] = [
    [96, 69, 64],
    [96, 70, 64],
    [120, 87, 80],
    [120, 88, 80],
    [144, 104, 96],
    [144, 105, 96],
    [168, 121, 112],
    [168, 122, 112],
    [192, 139, 128],
    [192, 140, 128],
    [240, 174, 160],
    [240, 175, 160],
    [288, 208, 192],
    [288, 209, 192],
    [336, 243, 224],
    [336, 244, 224],
    [384, 278, 256],
    [384, 279, 256],
    [480, 348, 320],
    [480, 349, 320],
    [576, 417, 384],
    [576, 418, 384],
    [672, 487, 448],
    [672, 488, 448],
    [768, 557, 512],
    [768, 558, 512],
    [960, 696, 640],
    [960, 697, 640],
    [1152, 835, 768],
    [1152, 836, 768],
    [1344, 975, 896],
    [1344, 976, 896],
    [1536, 1114, 1024],
    [1536, 1115, 1024],
    [1728, 1253, 1152],
    [1728, 1254, 1152],
    [1920, 1393, 1280],
    [1920, 1394, 1280],
];

const FRMSIZCOD_BITRATES: [u32; 19] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
];

fn parse_ac3_header(buf: &[u8]) -> VlcResult<A52Header> {
    let mut s = BitReader::new(&buf[4..VLC_A52_MIN_HEADER_SIZE]);

    let fscod = s.read(2)? as u8;
    if fscod == 3 {
        return Err(VlcError::Generic("invalid AC-3 fscod".into()));
    }
    let frmsizcod = s.read(6)? as u8;
    if frmsizcod >= 38 {
        return Err(VlcError::Generic("invalid AC-3 frmsizcod".into()));
    }
    let bsid = s.read(5)? as u8;
    let bsmod = s.read(3)? as u8;
    let acmod = s.read(3)? as u8;
    if (acmod & 0x1) != 0 && acmod != 0x1 {
        s.skip(2)?; // cmixlev
    }
    if (acmod & 0x4) != 0 {
        s.skip(2)?; // surmixlev
    }
    let dsurmod = if acmod == 0x2 { s.read(2)? as u8 } else { 0 };
    let lfeon = s.read(1)? as u8;

    let mut channels_conf = ACMOD_CHANNELS[acmod as usize];
    let mut chan_mode = 0u16;
    if dsurmod == 2 {
        chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
    }
    if acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if bsmod == 7 && acmod >= 3 {
        chan_mode |= AOUT_CHANMODE_KARAOKE;
    }
    if lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }

    let channels = channels_conf.count_ones();
    let rate_shift = bsid.clamp(8, 11) - 8;
    let bitrate = (FRMSIZCOD_BITRATES[(frmsizcod >> 1) as usize] * 1000) >> rate_shift;
    let rate = FSCOD_SAMPLERATES[fscod as usize] >> rate_shift;
    let size = (FRMSIZCOD_FSCOD_SIZES[frmsizcod as usize][(2 - fscod) as usize] as usize) * 2;
    let blocks_per_sync_frame = 6u8;
    let samples = (blocks_per_sync_frame as u32) * 256;

    Ok(A52Header {
        b_eac3: false,
        channels,
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples,
        bs: A52BitstreamInfo {
            fscod,
            frmsizcod,
            bsid,
            bsmod,
            acmod,
            lfeon,
            variant: A52BitstreamVariant::Ac3 { dsurmod },
        },
        blocks_per_sync_frame,
    })
}

fn parse_eac3_header(buf: &[u8]) -> VlcResult<A52Header> {
    let mut s = BitReader::new(&buf[2..VLC_A52_MIN_HEADER_SIZE]);

    let strmtyp = Eac3StreamType::from_bits(s.read(2)? as u8);
    let substreamid = s.read(3)? as u8;
    let frmsiz = s.read(11)? as u16;
    if frmsiz < 2 {
        return Err(VlcError::Generic("invalid E-AC-3 frmsiz".into()));
    }

    let fscod = s.read(2)? as u8;
    let (fscod2, numblkscod) = if fscod == 0x03 {
        let f2 = s.read(2)? as u8;
        if f2 == 0x03 {
            return Err(VlcError::Generic("invalid E-AC-3 fscod2".into()));
        }
        (f2, 0x03u8)
    } else {
        (0u8, s.read(2)? as u8)
    };

    let acmod = s.read(3)? as u8;
    let lfeon = s.read(1)? as u8;
    let bsid = s.read(5)? as u8;

    let size = 2 * ((frmsiz as usize) + 1);
    let (rate, blocks_per_sync_frame) = if fscod == 0x03 {
        (FSCOD_SAMPLERATES[fscod2 as usize] / 2, 6u8)
    } else {
        const NUMBLKSCOD: [u8; 4] = [1, 2, 3, 6];
        (
            FSCOD_SAMPLERATES[fscod as usize],
            NUMBLKSCOD[numblkscod as usize],
        )
    };

    let mut channels_conf = ACMOD_CHANNELS[acmod as usize];
    let mut chan_mode = 0u16;
    if acmod == 0 {
        chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if lfeon != 0 {
        channels_conf |= AOUT_CHAN_LFE;
    }
    let channels = channels_conf.count_ones();
    let samples = (blocks_per_sync_frame as u32) * 256;
    let bitrate = ((8 * size as u64 * rate as u64) / samples as u64) as u32;

    Ok(A52Header {
        b_eac3: true,
        channels,
        channels_conf,
        chan_mode,
        rate,
        bitrate,
        size,
        samples,
        bs: A52BitstreamInfo {
            fscod,
            frmsizcod: 0,
            bsid,
            bsmod: 0,
            acmod,
            lfeon,
            variant: A52BitstreamVariant::Eac3 {
                strmtyp,
                frmsiz,
                fscod2,
                numblkscod,
                substreamid,
            },
        },
        blocks_per_sync_frame,
    })
}

/// Parses a big-endian AC-3 or E-AC-3 sync frame header (`vlc_a52_header_Parse`).
pub fn parse_a52_header(buf: &[u8]) -> VlcResult<A52Header> {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("A/52 header too short".into()));
    }
    if buf[0] != 0x0b || buf[1] != 0x77 {
        return Err(VlcError::Generic("missing A/52 syncword 0x0b77".into()));
    }

    let bsid = buf[5] >> 3;
    if bsid <= 10 {
        parse_ac3_header(buf)
    } else if bsid <= 16 {
        parse_eac3_header(buf)
    } else {
        Err(VlcError::Generic(format!("unsupported A/52 bsid {bsid}")))
    }
}

/// SDP payload type description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpSdpPt<'a> {
    pub name: &'a str,
    pub clock_rate: u32,
    pub channel_count: u8,
    pub parameters: Option<&'a str>,
}

/// RTP payload type configuration (`struct vlc_rtp_pt` metadata).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpPtConfig {
    pub frequency: u32,
    pub number: u8,
    pub channel_count: u8,
}

/// RTP packet header metadata (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtpPktInfo {
    /// Marker (`M`) bit from the RTP header.
    pub m: bool,
}

/// Audio elementary stream descriptor passed to `vlc_rtp_pt_request_es`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
}

/// Output sink abstraction mirroring `struct vlc_rtp_es`.
pub trait RtpEsSink {
    fn send(&mut self, frame: VlcFrame);
    fn destroy(&mut self) {}
}

/// Warning/diagnostic logger abstraction mirroring `struct vlc_logger`.
pub trait RtpLogger {
    fn warn(&mut self, msg: &str);
}

/// No-op logger implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopLogger;

impl RtpLogger for NoopLogger {
    fn warn(&mut self, _msg: &str) {}
}

/// Collecting logger implementation for diagnostics and unit tests.
#[derive(Debug, Default, Clone)]
pub struct VecLogger {
    pub warnings: Vec<String>,
}

impl RtpLogger for VecLogger {
    fn warn(&mut self, msg: &str) {
        self.warnings.push(msg.to_owned());
    }
}

/// RTP AC-3 / E-AC-3 payload parser (`struct rtp_ac3`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpAc3 {
    enhanced: bool,
}

impl RtpAc3 {
    /// Instantiates the RTP AC-3 / E-AC-3 parser from an SDP payload type (`rtp_ac3_open`).
    pub fn open(desc: &RtpSdpPt<'_>) -> VlcResult<Self> {
        let enhanced = if desc.name.eq_ignore_ascii_case("ac3") {
            false
        } else if desc.name.eq_ignore_ascii_case("eac3") {
            true
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported RTP AC-3 MIME subtype: {}",
                desc.name
            )));
        };

        Ok(Self { enhanced })
    }

    /// Returns `true` when configured for Enhanced AC-3 (RFC 4598), `false` for AC-3 (RFC 4184).
    pub const fn is_enhanced(&self) -> bool {
        self.enhanced
    }

    /// Binds a new RTP source and requests its elementary stream (`rtp_ac3_begin`).
    pub fn begin<S: RtpEsSink>(
        &self,
        pt: &RtpPtConfig,
        request_es: impl FnOnce(&AudioEsFormat) -> S,
    ) -> RtpAc3Source<S> {
        let codec = if self.enhanced {
            VLC_CODEC_EAC3
        } else {
            VLC_CODEC_A52
        };
        let channels = if !self.enhanced {
            if pt.channel_count != 0 {
                pt.channel_count
            } else {
                AC3_DEFAULT_CHANNELS
            }
        } else {
            0
        };

        let fmt = AudioEsFormat {
            category: EsCategory::Audio,
            codec,
            rate: pt.frequency,
            channels,
        };
        let es = request_es(&fmt);

        RtpAc3Source {
            frags: Vec::new(),
            missing: 0,
            es,
        }
    }
}

/// Per-SSRC RTP AC-3 / E-AC-3 reassembly and decoding state (`struct rtp_ac3_source`).
#[derive(Debug)]
pub struct RtpAc3Source<S: RtpEsSink> {
    frags: Vec<VlcFrame>,
    missing: u8,
    es: S,
}

impl<S: RtpEsSink> RtpAc3Source<S> {
    /// Returns the number of currently buffered fragments awaiting reassembly.
    pub fn pending_fragments(&self) -> usize {
        self.frags.len()
    }

    /// Returns the remaining fragment count expected to complete the current frame.
    pub const fn missing_fragments(&self) -> u8 {
        self.missing
    }

    /// Borrows the underlying elementary stream sink.
    pub const fn es(&self) -> &S {
        &self.es
    }

    /// Mutably borrows the underlying elementary stream sink.
    pub fn es_mut(&mut self) -> &mut S {
        &mut self.es
    }

    /// Releases source resources (`rtp_ac3_end`).
    pub fn end(mut self) {
        self.es.destroy();
        self.frags.clear();
    }

    /// Gathers buffered fragments into a single `VlcFrame` and sends it (`rtp_ac3_send`).
    fn send_frags(&mut self) {
        if self.frags.is_empty() {
            return;
        }
        if self.frags.len() == 1 {
            let frame = self.frags.remove(0);
            self.es.send(frame);
            return;
        }

        let total_len: usize = self.frags.iter().map(|f| f.data.len()).sum();
        let mut total_length: VlcTick = 0;
        let mut gathered_data = Vec::with_capacity(total_len);

        let first_flags = self.frags[0].flags;
        let first_pts = self.frags[0].pts;
        let first_dts = self.frags[0].dts;

        for frag in self.frags.drain(..) {
            total_length = total_length.saturating_add(frag.length);
            gathered_data.extend_from_slice(&frag.data);
        }

        let mut frame = VlcFrame::new(gathered_data);
        frame.flags = first_flags;
        frame.pts = first_pts;
        frame.dts = first_dts;
        frame.length = total_length;
        self.es.send(frame);
    }

    /// Splits a compound packet (`frametype == 0`) into individual sync frames (`rtp_ac3_decode_compound`).
    fn decode_compound(
        &mut self,
        enhanced: bool,
        mut block: VlcFrame,
        mut frames: u8,
        logger: &mut impl RtpLogger,
    ) {
        if frames == 0 {
            return;
        }

        let mut offset = 0usize;
        while frames > 1 {
            let remaining = &block.data[offset..];
            let hdr = match parse_a52_header(remaining) {
                Ok(h) if (!h.b_eac3 || enhanced) && h.size <= remaining.len() => h,
                _ => {
                    logger.warn(&format!(
                        "corrupt packet: {frames} frames, {} bytes remaining",
                        remaining.len()
                    ));
                    return;
                }
            };

            let mut frame = VlcFrame::new(remaining[..hdr.size].to_vec());
            frame.pts = block.pts;
            self.es.send(frame);

            offset += hdr.size;
            block.pts = VLC_TICK_INVALID;
            frames -= 1;
        }

        if offset > 0 {
            block.data.drain(..offset);
        }
        self.es.send(block);
    }

    /// Processes a single RTP packet payload (`rtp_ac3_decode`).
    pub fn decode(
        &mut self,
        enhanced: bool,
        mut block: VlcFrame,
        info: &RtpPktInfo,
        logger: &mut impl RtpLogger,
    ) {
        if block.data.len() < AC3_PAYLOAD_HEADER_LEN {
            logger.warn(&format!("corrupt packet ({} bytes)", block.data.len()));
            return;
        }

        // Payload header: 2 bytes, AC-3 (RFC4184 §4.1.1), E-AC-3 (RFC4598 §4.1)
        let ftmask: u8 = if enhanced { 1 } else { 3 };
        let frametype = block.data[0] & ftmask;
        let framenum = block.data[1];

        block.data.drain(..AC3_PAYLOAD_HEADER_LEN);

        if !self.frags.is_empty() && (frametype != ftmask || self.missing == 0) {
            // Missed end of previous frame.
            self.frags[0].flags |= VLC_FRAME_FLAG_CORRUPTED;
            self.send_frags();
            logger.warn(&format!(
                "reassembly error: {} missing fragments",
                self.missing
            ));
        }

        if frametype == 0 {
            self.decode_compound(enhanced, block, framenum, logger);
            return;
        }

        if self.frags.is_empty() {
            if frametype == 3 {
                // Missed start of current frame. Not much to do without header.
                debug_assert!(!enhanced);
                logger.warn("reassembly error: missing initial fragment");
                return;
            }

            // Initial fragment of a new frame
            if framenum == 0 {
                return;
            }

            self.missing = framenum;
        }

        debug_assert!(self.missing > 0);
        self.missing -= 1;
        self.frags.push(block);

        if info.m {
            if self.missing != 0 {
                self.frags[0].flags |= VLC_FRAME_FLAG_CORRUPTED;
                logger.warn(&format!(
                    "reassembly error: {} missing fragments",
                    self.missing
                ));
            }
            self.send_frags();
        }
    }

    /// Convenience wrapper passing `pt.is_enhanced()` into [`Self::decode`].
    pub fn decode_with_pt(
        &mut self,
        pt: &RtpAc3,
        block: VlcFrame,
        info: &RtpPktInfo,
        logger: &mut impl RtpLogger,
    ) {
        self.decode(pt.is_enhanced(), block, info, logger);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestSink {
        frames: Vec<VlcFrame>,
        destroyed: std::rc::Rc<std::cell::Cell<bool>>,
    }

    impl RtpEsSink for TestSink {
        fn send(&mut self, frame: VlcFrame) {
            self.frames.push(frame);
        }

        fn destroy(&mut self) {
            self.destroyed.set(true);
        }
    }

    fn make_ac3_frame(size: usize, fill: u8) -> Vec<u8> {
        // 48 kHz, 128 kbps -> fscod=0 (00), frmsizcod=16 (010000) -> byte[4] = 0x10 -> 256 words = 512 bytes
        // bsid=8 (01000), bsmod=0 (000) -> byte[5] = 0x40
        // acmod=2 (010, 2/0), dsurmod=0 (00), lfeon=0 (0) -> byte[6] = 0x40
        let mut buf = vec![fill; size];
        buf[0] = 0x0b;
        buf[1] = 0x77;
        buf[2] = 0x00;
        buf[3] = 0x00;
        buf[4] = 0x10;
        buf[5] = 0x40;
        buf[6] = 0x40;
        buf[7] = 0x00;
        buf
    }

    #[test]
    fn open_and_begin_formats() {
        let ac3 = RtpAc3::open(&RtpSdpPt {
            name: "AC3",
            clock_rate: 48_000,
            channel_count: 0,
            parameters: None,
        })
        .expect("ac3 should be supported");
        assert!(!ac3.is_enhanced());

        let mut captured_fmt = None;
        let destroyed = std::rc::Rc::new(std::cell::Cell::new(false));
        let src = ac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 96,
                channel_count: 0,
            },
            |fmt| {
                captured_fmt = Some(*fmt);
                TestSink {
                    frames: Vec::new(),
                    destroyed: destroyed.clone(),
                }
            },
        );
        let fmt = captured_fmt.unwrap();
        assert_eq!(fmt.category, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_A52);
        assert_eq!(fmt.rate, 48_000);
        assert_eq!(fmt.channels, 6);
        assert!(!destroyed.get());
        src.end();
        assert!(destroyed.get());

        let eac3 = RtpAc3::open(&RtpSdpPt {
            name: "eac3",
            clock_rate: 48_000,
            channel_count: 6,
            parameters: None,
        })
        .expect("eac3 should be supported");
        assert!(eac3.is_enhanced());

        let mut captured_eac3 = None;
        let src2 = eac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 97,
                channel_count: 6,
            },
            |fmt| {
                captured_eac3 = Some(*fmt);
                TestSink::default()
            },
        );
        let fmt2 = captured_eac3.unwrap();
        assert_eq!(fmt2.codec, VLC_CODEC_EAC3);
        assert_eq!(fmt2.channels, 0);
        src2.end();

        assert!(matches!(
            RtpAc3::open(&RtpSdpPt {
                name: "opus",
                clock_rate: 48_000,
                channel_count: 2,
                parameters: None,
            }),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn compound_packet_splits_ac3_frames_and_clears_subsequent_pts() {
        let ac3 = RtpAc3::open(&RtpSdpPt {
            name: "ac3",
            clock_rate: 48_000,
            channel_count: 2,
            parameters: None,
        })
        .unwrap();
        let mut src = ac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 96,
                channel_count: 2,
            },
            |_| TestSink::default(),
        );

        let f1 = make_ac3_frame(512, 0xAA);
        let f2 = make_ac3_frame(512, 0xBB);
        let mut payload = Vec::with_capacity(2 + 512 + 512);
        payload.extend_from_slice(&[0x00, 0x02]); // frametype=0, framenum=2
        payload.extend_from_slice(&f1);
        payload.extend_from_slice(&f2);

        let mut pkt = VlcFrame::new(payload);
        pkt.pts = 123_456;

        let mut log = VecLogger::default();
        src.decode_with_pt(&ac3, pkt, &RtpPktInfo { m: true }, &mut log);

        assert!(log.warnings.is_empty());
        assert_eq!(src.es().frames.len(), 2);
        assert_eq!(src.es().frames[0].data, f1);
        assert_eq!(src.es().frames[0].pts, 123_456);
        assert_eq!(src.es().frames[1].data, f2);
        assert_eq!(src.es().frames[1].pts, VLC_TICK_INVALID);
    }

    #[test]
    fn fragmented_packet_reassembly_and_corruption_handling() {
        let ac3 = RtpAc3::open(&RtpSdpPt {
            name: "ac3",
            clock_rate: 48_000,
            channel_count: 2,
            parameters: None,
        })
        .unwrap();
        let mut src = ac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 96,
                channel_count: 2,
            },
            |_| TestSink::default(),
        );
        let mut log = VecLogger::default();

        // Orphan continuation fragment (frametype == 3) is dropped with warning.
        src.decode_with_pt(
            &ac3,
            VlcFrame::new(vec![0x03, 0x02, 0x11, 0x22]),
            &RtpPktInfo { m: false },
            &mut log,
        );
        assert_eq!(src.es().frames.len(), 0);
        assert_eq!(log.warnings.len(), 1);

        // Normal 2-fragment reassembly: initial frametype=1, framenum=2; final frametype=3 with m=true.
        let mut frag1 = VlcFrame::new(vec![0x01, 0x02, 0xDE, 0xAD]);
        frag1.pts = 999;
        src.decode_with_pt(&ac3, frag1, &RtpPktInfo { m: false }, &mut log);
        assert_eq!(src.pending_fragments(), 1);
        assert_eq!(src.missing_fragments(), 1);

        let frag2 = VlcFrame::new(vec![0x03, 0x02, 0xBE, 0xEF]);
        src.decode_with_pt(&ac3, frag2, &RtpPktInfo { m: true }, &mut log);
        assert_eq!(src.pending_fragments(), 0);
        assert_eq!(src.missing_fragments(), 0);
        assert_eq!(src.es().frames.len(), 1);
        assert_eq!(src.es().frames[0].data, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(src.es().frames[0].pts, 999);
        assert_eq!(src.es().frames[0].flags & VLC_FRAME_FLAG_CORRUPTED, 0);

        // Incomplete fragmented frame flushed with CORRUPTED flag when marker arrives early.
        src.decode_with_pt(
            &ac3,
            VlcFrame::new(vec![0x01, 0x03, 0x01, 0x02]),
            &RtpPktInfo { m: true },
            &mut log,
        );
        assert_eq!(src.es().frames.len(), 2);
        assert_ne!(src.es().frames[1].flags & VLC_FRAME_FLAG_CORRUPTED, 0);
        assert_eq!(log.warnings.len(), 2);
    }

    #[test]
    fn eac3_header_and_compound_parsing() {
        // E-AC-3 syncframe: syncword 0x0b77, strmtyp=0, substreamid=0, frmsiz=15 (32 bytes),
        // fscod=0 (48kHz), numblkscod=3 (6 blocks), acmod=2 (2/0), lfeon=0, bsid=16.
        // Byte 2: strmtyp(00) substreamid(000) frmsiz_hi(000) -> 0x00
        // Byte 3: frmsiz_lo(00001111) -> 0x0f
        // Byte 4: fscod(00) numblkscod(11) acmod(010) lfeon(0) -> 0b00_11_010_0 = 0x34
        // Byte 5: bsid(10000) ... -> 0x80
        let mut frame = vec![0x55; 32];
        frame[0] = 0x0b;
        frame[1] = 0x77;
        frame[2] = 0x00;
        frame[3] = 0x0f;
        frame[4] = 0x34;
        frame[5] = 0x80;
        frame[6] = 0x00;
        frame[7] = 0x00;

        let hdr = parse_a52_header(&frame).expect("valid E-AC-3 header");
        assert!(hdr.b_eac3);
        assert_eq!(hdr.size, 32);
        assert_eq!(hdr.rate, 48_000);
        assert_eq!(hdr.blocks_per_sync_frame, 6);
        assert_eq!(hdr.channels, 2);

        // Reject E-AC-3 inside non-enhanced AC-3 compound packet.
        let ac3 = RtpAc3::open(&RtpSdpPt {
            name: "ac3",
            clock_rate: 48_000,
            channel_count: 2,
            parameters: None,
        })
        .unwrap();
        let mut src = ac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 96,
                channel_count: 2,
            },
            |_| TestSink::default(),
        );
        let mut compound = vec![0x00, 0x02];
        compound.extend_from_slice(&frame);
        compound.extend_from_slice(&frame);

        let mut log = VecLogger::default();
        src.decode_with_pt(&ac3, VlcFrame::new(compound.clone()), &RtpPktInfo { m: true }, &mut log);
        assert_eq!(src.es().frames.len(), 0);
        assert_eq!(log.warnings.len(), 1);

        // Accept E-AC-3 compound packet when enhanced == true.
        let eac3 = RtpAc3::open(&RtpSdpPt {
            name: "eac3",
            clock_rate: 48_000,
            channel_count: 2,
            parameters: None,
        })
        .unwrap();
        let mut src_e = eac3.begin(
            &RtpPtConfig {
                frequency: 48_000,
                number: 97,
                channel_count: 2,
            },
            |_| TestSink::default(),
        );
        let mut log_e = VecLogger::default();
        src_e.decode_with_pt(&eac3, VlcFrame::new(compound), &RtpPktInfo { m: true }, &mut log_e);
        assert!(log_e.warnings.is_empty());
        assert_eq!(src_e.es().frames.len(), 2);
        assert_eq!(src_e.es().frames[0].data.len(), 32);
        assert_eq!(src_e.es().frames[1].data.len(), 32);
    }
}
