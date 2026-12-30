//! Pure-Rust port of `videolan/vlc` `modules/stream_out/rtpfmt.c` (RTP payload formats).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/rtpfmt.c` (with contract definitions from `modules/stream_out/rtp.h`,
//!   `modules/demux/xiph.h`, `modules/packetizer/hxxx_nal.h`, `modules/packetizer/h264_nal.h`,
//!   and `modules/packetizer/hevc_nal.h`).
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Copyright (C) 2007 Remi Denis-Courmont
//! - Authors: Laurent Aimar, Wim Taymans (RFC 4175 support)
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Standard RTP fixed header size in bytes.
pub const RTP_HEADER_LEN: usize = 12;

/// Xiph RTP stream identifier (`XIPH_IDENT`).
pub const XIPH_IDENT: u32 = 0;

/// Maximum number of packed Xiph headers (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Discontinuity flag on `VlcFrame::flags` (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// H.263 RFC 2429 payload header size (plen = 0).
pub const RTP_H263_HEADER_SIZE: usize = 2;
/// H.263 RFC 2429 payload offset from start of RTP packet.
pub const RTP_H263_PAYLOAD_START: usize = RTP_HEADER_LEN + RTP_H263_HEADER_SIZE;

/// VP8 RTP payload descriptor size.
pub const RTP_VP8_HEADER_SIZE: usize = 1;
/// VP8 RTP payload offset from start of RTP packet.
pub const RTP_VP8_PAYLOAD_START: usize = RTP_HEADER_LEN + RTP_VP8_HEADER_SIZE;

/// H.264 NAL unit types used by `rtp_get_fmt`.
pub const H264_NAL_SPS: u8 = 7;
pub const H264_NAL_PPS: u8 = 8;

/// HEVC NAL unit types used by `rtp_get_fmt`.
pub const HEVC_NAL_VPS: u8 = 32;
pub const HEVC_NAL_SPS: u8 = 33;
pub const HEVC_NAL_PPS: u8 = 34;
pub const HEVC_NAL_PREF_SEI: u8 = 39;

// VLC codec FourCC constants referenced by `rtpfmt.c` (from `include/vlc_fourcc.h`).
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_ADPCM_G726_LE: VlcFourcc = VlcFourcc::from_bytes(*b"g72s");
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_R420: VlcFourcc = VlcFourcc::from_bytes(*b"r420");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");

/// Audio stream metadata subset of `es_format_t` needed by `rtp_get_fmt`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct RtpAudioFormat {
    pub rate: u32,
    pub channels: u32,
}

/// Video stream metadata subset of `es_format_t` needed by `rtp_get_fmt`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct RtpVideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Elementary stream descriptor mirroring the `es_format_t` fields read by `rtpfmt.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RtpEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub audio: RtpAudioFormat,
    pub video: RtpVideoFormat,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
}

impl RtpEsFormat {
    /// Creates an elementary stream format with `profile = -1` and `level = -1` (VLC defaults).
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            audio: RtpAudioFormat::default(),
            video: RtpVideoFormat::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            extra: Vec::new(),
        }
    }

    /// Mirrors `es_format_HasVpxAlpha` from `include/vlc_es.h`.
    pub const fn has_vpx_alpha(&self) -> bool {
        self.level != -1 && (self.level & 0x1000) == 0x1000
    }
}

/// Configuration options inherited from VLC object variables in `rtpfmt.c`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct RtpConfig {
    /// Equivalent to `var_InheritBool(obj, "sout-rtp-mp4a-latm")`.
    pub mp4a_latm: bool,
}

/// Packetizer callback signature (`pf_rtp_packetizer_t`).
pub type RtpPacketizerFn = fn(&mut RtpStreamState, VlcFrame) -> VlcResult<()>;

/// RTP payload format descriptor mirroring `rtp_format_t` in `modules/stream_out/rtp.h`.
#[derive(Debug, Clone)]
pub struct RtpFormat {
    pub payload_type: u8,
    pub clock_rate: u32,
    pub channels: u32,
    pub cat: EsCategory,
    pub bitrate: u32,
    pub ptname: &'static str,
    pub fmtp: Option<String>,
    pub pf_packetize: Option<RtpPacketizerFn>,
}

impl Default for RtpFormat {
    fn default() -> Self {
        Self {
            payload_type: 96,
            clock_rate: 90000,
            channels: 0,
            cat: EsCategory::Unknown,
            bitrate: 0,
            ptname: "",
            fmtp: None,
            pf_packetize: None,
        }
    }
}

/// RTP stream packetization state mirroring `sout_stream_id_sys_t` for `rtpfmt.c`.
#[derive(Debug, Clone)]
pub struct RtpStreamState {
    /// Configured maximum RTP packet size in bytes (including 12-byte RTP header).
    pub mtu: usize,
    pub payload_type: u8,
    pub clock_rate: u32,
    /// 32-bit sequence counter; low 16 bits are the RTP sequence number, high 16 bits are extended sequence.
    pub sequence: u32,
    pub ssrc: [u8; 4],
    pub ts_init: bool,
    pub pts_zero: VlcTick,
    pub pts_offset: VlcTick,
    pub ts_offset: u32,
    pub fmtp: Option<String>,
    /// Queue of generated RTP packets emitted by `rtp_packetize_send`.
    pub packets: Vec<VlcFrame>,
}

impl RtpStreamState {
    /// Constructs a stream state from a resolved `RtpFormat`.
    pub fn new(fmt: &RtpFormat, mtu: usize, sequence_init: u32, ssrc: [u8; 4]) -> Self {
        Self {
            mtu: mtu.max(RTP_HEADER_LEN + 1),
            payload_type: fmt.payload_type,
            clock_rate: fmt.clock_rate,
            sequence: sequence_init,
            ssrc,
            ts_init: false,
            pts_zero: 0,
            pts_offset: 0,
            ts_offset: 0,
            fmtp: fmt.fmtp.clone(),
            packets: Vec::new(),
        }
    }

    /// Returns max RTP payload size excluding the 12-byte RTP header (`rtp_mtu`).
    pub const fn rtp_mtu(&self) -> usize {
        self.mtu.saturating_sub(RTP_HEADER_LEN)
    }

    /// Returns upper 16 bits of the RTP sequence number for RFC 4175 (`rtp_get_extended_sequence`).
    pub const fn rtp_get_extended_sequence(&self) -> u16 {
        (self.sequence >> 16) as u16
    }

    /// Parses `width=<d>; height=<d>;` from `fmtp` (`rtp_get_video_geometry`).
    pub fn rtp_get_video_geometry(&self) -> VlcResult<(usize, usize)> {
        let fmtp = self
            .fmtp
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing fmtp for video geometry".into()))?;
        let width = parse_fmtp_uint(fmtp, "width=")
            .ok_or_else(|| VlcError::Generic("missing width in fmtp".into()))?;
        let height = parse_fmtp_uint(fmtp, "height=")
            .ok_or_else(|| VlcError::Generic("missing height in fmtp".into()))?;
        Ok((width, height))
    }

    /// Writes the 12-byte RTP common header into `buf[..12]` and increments `self.sequence`
    /// (`rtp_packetize_common`).
    pub fn rtp_packetize_common(&mut self, buf: &mut [u8], marker: bool, pts: VlcTick) {
        if !self.ts_init {
            self.pts_offset = self.pts_zero.wrapping_sub(pts);
            self.ts_offset = rtp_compute_ts(self.clock_rate, self.pts_offset);
            self.ts_init = true;
        }

        let timestamp = rtp_compute_ts(self.clock_rate, pts).wrapping_add(self.ts_offset);
        let seq = self.sequence as u16;

        buf[0] = 0x80;
        buf[1] = (if marker { 0x80 } else { 0x00 }) | (self.payload_type & 0x7f);
        buf[2] = (seq >> 8) as u8;
        buf[3] = (seq & 0xff) as u8;
        buf[4] = ((timestamp >> 24) & 0xff) as u8;
        buf[5] = ((timestamp >> 16) & 0xff) as u8;
        buf[6] = ((timestamp >> 8) & 0xff) as u8;
        buf[7] = (timestamp & 0xff) as u8;
        buf[8..12].copy_from_slice(&self.ssrc);

        self.sequence = self.sequence.wrapping_add(1);
    }

    /// Enqueues a completed RTP packet (`rtp_packetize_send`).
    pub fn rtp_packetize_send(&mut self, packet: VlcFrame) {
        self.packets.push(packet);
    }

    /// Drains and returns all queued RTP packets.
    pub fn take_packets(&mut self) -> Vec<VlcFrame> {
        std::mem::take(&mut self.packets)
    }
}

/// Overflow-proof RTP timestamp calculation (`rtp_compute_ts`).
pub const fn rtp_compute_ts(clock_rate: u32, pts: VlcTick) -> u32 {
    let quot = pts / CLOCK_FREQ;
    let rem = pts % CLOCK_FREQ;
    let ts = quot
        .wrapping_mul(clock_rate as i64)
        .wrapping_add(rem.wrapping_mul(clock_rate as i64) / CLOCK_FREQ);
    ts as u32
}

fn parse_fmtp_uint(fmtp: &str, key: &str) -> Option<usize> {
    let idx = fmtp.find(key)?;
    let rest = &fmtp[idx + key.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<usize>().ok()
}

/// Formats bytes as lowercase hexadecimal (`sprintf_hexa`).
pub fn format_hex_lower(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(data.len() * 2);
    for &b in data {
        out.push(HEX[((b >> 4) & 0x0f) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Encodes binary data into standard padded Base64 (`vlc_b64_encode_binary`).
pub fn b64_encode_binary(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Decodes standard Base64 string into binary bytes (`vlc_b64_decode_binary`).
pub fn b64_decode_binary(input: &str) -> VlcResult<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.len() % 4 != 0 {
        return Err(VlcError::Generic("invalid base64 length".into()));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (idx, chunk) in bytes.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == bytes.len() / 4;
        let c0 = val(chunk[0]).ok_or_else(|| VlcError::Generic("invalid base64 char".into()))?;
        let c1 = val(chunk[1]).ok_or_else(|| VlcError::Generic("invalid base64 char".into()))?;
        let c2 = if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return Err(VlcError::Generic("invalid base64 padding".into()));
            }
            out.push(((c0 << 2) | (c1 >> 4)) as u8);
            break;
        } else {
            val(chunk[2]).ok_or_else(|| VlcError::Generic("invalid base64 char".into()))?
        };
        let c3 = if chunk[3] == b'=' {
            if !is_last {
                return Err(VlcError::Generic("invalid base64 padding".into()));
            }
            out.push(((c0 << 2) | (c1 >> 4)) as u8);
            out.push((((c1 & 0x0f) << 4) | (c2 >> 2)) as u8);
            break;
        } else {
            val(chunk[3]).ok_or_else(|| VlcError::Generic("invalid base64 char".into()))?
        };
        let triple = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((triple >> 16) & 0xff) as u8);
        out.push(((triple >> 8) & 0xff) as u8);
        out.push((triple & 0xff) as u8);
    }
    Ok(out)
}

/// Splits Xiph packed extradata headers (`xiph_SplitHeaders` from `modules/demux/xiph.h`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extradata".into()));
    }
    let count = extra[0] as usize + 1;
    if 1 + (count - 1) > extra.len() || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated xiph header sizes".into()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("xiph header size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_minus_last = total_minus_last
            .checked_add(sz)
            .ok_or_else(|| VlcError::Generic("xiph total header size overflow".into()))?;
        sizes.push(sz);
    }

    if pos
        .checked_add(total_minus_last)
        .is_none_or(|end| end > extra.len())
    {
        return Err(VlcError::Generic("xiph headers exceed extradata".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(&extra[pos..pos + sz]);
        pos += sz;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Packs Xiph headers into RFC 5215 packed header format (`rtp_xiph_pack_headers`).
fn rtp_xiph_pack_headers(
    room: usize,
    extra: &[u8],
    capture_theora_pixel_fmt: bool,
) -> VlcResult<(Vec<u8>, Option<u8>)> {
    let packets = xiph_split_headers(extra)?;
    if packets.len() < 3 {
        return Err(VlcError::Generic("xiph requires at least 3 headers".into()));
    }

    let theora_pixel_fmt = if capture_theora_pixel_fmt {
        if packets[0].len() < 42 {
            return Err(VlcError::Generic("theora identification header too short".into()));
        }
        Some((packets[0][41] >> 3) & 0x03)
    } else {
        None
    };

    let mut length_size = [0usize; 2];
    for (i, len_slot) in length_size.iter_mut().enumerate() {
        let mut size = packets[i].len();
        while size > 0 {
            *len_slot += 1;
            size >>= 7;
        }
    }

    let total_len = room
        + 1
        + length_size[0]
        + length_size[1]
        + packets[0].len()
        + packets[1].len()
        + packets[2].len();
    let mut buf = vec![0u8; total_len];
    let mut p = room;

    // Number of headers minus 1 (2 => 3 headers follow).
    buf[p] = 2;
    p += 1;

    for i in 0..2 {
        let mut size = length_size[i];
        while size > 0 {
            let mut byte = ((packets[i].len() >> (7 * (size - 1))) & 0x7f) as u8;
            size -= 1;
            if size > 0 {
                byte |= 0x80;
            }
            buf[p] = byte;
            p += 1;
        }
    }

    for pkt in &packets[..3] {
        buf[p..p + pkt.len()].copy_from_slice(pkt);
        p += pkt.len();
    }

    Ok((buf, theora_pixel_fmt))
}

/// Generates base64-encoded RFC 5215 out-of-band configuration (`rtp_xiph_b64_oob_config`).
fn rtp_xiph_b64_oob_config(
    extra: &[u8],
    capture_theora_pixel_fmt: bool,
) -> VlcResult<(String, Option<u8>)> {
    let (mut buf, pixel_fmt) = rtp_xiph_pack_headers(9, extra, capture_theora_pixel_fmt)?;
    let total_len = buf.len();

    // Number of packed headers = 1
    buf[0..4].copy_from_slice(&1u32.to_be_bytes());
    // Ident (24-bit)
    let ident = XIPH_IDENT;
    buf[4..6].copy_from_slice(&((ident >> 8) as u16).to_be_bytes());
    buf[6] = (ident & 0xff) as u8;
    // Length field
    buf[7..9].copy_from_slice(&(total_len as u16).to_be_bytes());

    Ok((b64_encode_binary(&buf), pixel_fmt))
}

/// Strips `[0]* 0 0 1` Annex-B startcode (`hxxx_strip_AnnexB_startcode`).
fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < data.len() && data[idx] <= 1 {
        bitflow = (bitflow << 1) | u32::from(data[idx] == 0);
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&data[idx..]);
            }
            return None;
        }
    }
    None
}

fn find_annexb_startcode(data: &[u8], from: usize) -> Option<usize> {
    if data.len().saturating_sub(from) < 3 {
        return None;
    }
    data[from..]
        .windows(3)
        .position(|w| w == [0x00, 0x00, 0x01])
        .map(|rel| from + rel)
}

/// Annex-B NAL iterator mirroring `hxxx_iterator_ctx_t` + `hxxx_annexb_iterate_next`.
struct AnnexbNalIterator<'a> {
    data: &'a [u8],
    head: usize,
}

impl<'a> AnnexbNalIterator<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, head: 0 }
    }

    /// Mirrors `it.p_head + 3 >= it.p_tail` used to detect the final NAL unit.
    fn is_at_tail(&self) -> bool {
        self.head.saturating_add(3) >= self.data.len()
    }

    fn next_nal(&mut self) -> Option<&'a [u8]> {
        let start = find_annexb_startcode(self.data, self.head)?;
        self.head = start;
        let mut end = find_annexb_startcode(self.data, start + 3).unwrap_or(self.data.len());
        while end > start && self.data[end - 1] == 0 {
            end -= 1;
        }
        self.head = end;
        hxxx_strip_annexb_startcode(&self.data[start..end])
    }
}

/// Resolves RTP payload format, SDP parameters, and packetizer function (`rtp_get_fmt`).
pub fn rtp_get_fmt(
    fmt: Option<&RtpEsFormat>,
    mux: Option<&str>,
    cfg: RtpConfig,
) -> VlcResult<RtpFormat> {
    if fmt.is_none() && mux.is_none() {
        return Err(VlcError::InvalidArg("either fmt or mux must be provided".into()));
    }

    let mut rtp_fmt = RtpFormat {
        payload_type: 96,
        cat: if mux.is_some() {
            EsCategory::Video
        } else {
            fmt.map_or(EsCategory::Unknown, |f| f.cat)
        },
        clock_rate: 90000,
        channels: 0,
        bitrate: fmt.map_or(0, |f| f.bitrate / 1000),
        ptname: "",
        fmtp: None,
        pf_packetize: None,
    };

    if rtp_fmt.cat == EsCategory::Audio {
        if let Some(f) = fmt {
            rtp_fmt.clock_rate = f.audio.rate;
            rtp_fmt.channels = f.audio.channels;
        }
    }

    if let Some(mux_str) = mux {
        if mux_str.starts_with("ts") {
            rtp_fmt.payload_type = 33;
            rtp_fmt.ptname = "MP2T";
        } else {
            rtp_fmt.ptname = "MP2P";
        }
        return Ok(rtp_fmt);
    }

    let p_fmt = fmt.expect("fmt checked above");

    match p_fmt.codec {
        VLC_CODEC_MULAW => {
            if p_fmt.audio.channels == 1 && p_fmt.audio.rate == 8000 {
                rtp_fmt.payload_type = 0;
            }
            rtp_fmt.ptname = "PCMU";
            rtp_fmt.pf_packetize = Some(rtp_packetize_pcm);
        }
        VLC_CODEC_ALAW => {
            if p_fmt.audio.channels == 1 && p_fmt.audio.rate == 8000 {
                rtp_fmt.payload_type = 8;
            }
            rtp_fmt.ptname = "PCMA";
            rtp_fmt.pf_packetize = Some(rtp_packetize_pcm);
        }
        VLC_CODEC_S16B | VLC_CODEC_S16L => {
            if p_fmt.audio.channels == 1 && p_fmt.audio.rate == 44100 {
                rtp_fmt.payload_type = 11;
            } else if p_fmt.audio.channels == 2 && p_fmt.audio.rate == 44100 {
                rtp_fmt.payload_type = 10;
            }
            rtp_fmt.ptname = "L16";
            rtp_fmt.pf_packetize = Some(if p_fmt.codec == VLC_CODEC_S16B {
                rtp_packetize_pcm
            } else {
                rtp_packetize_swab
            });
        }
        VLC_CODEC_U8 => {
            rtp_fmt.ptname = "L8";
            rtp_fmt.pf_packetize = Some(rtp_packetize_pcm);
        }
        VLC_CODEC_S24B => {
            rtp_fmt.ptname = "L24";
            rtp_fmt.pf_packetize = Some(rtp_packetize_pcm);
        }
        VLC_CODEC_MPGA => {
            rtp_fmt.payload_type = 14;
            rtp_fmt.ptname = "MPA";
            rtp_fmt.clock_rate = 90000;
            rtp_fmt.pf_packetize = Some(rtp_packetize_mpa);
        }
        VLC_CODEC_MPGV => {
            rtp_fmt.payload_type = 32;
            rtp_fmt.ptname = "MPV";
            rtp_fmt.pf_packetize = Some(rtp_packetize_mpv);
        }
        VLC_CODEC_ADPCM_G726_LE => match p_fmt.bitrate / 1000 {
            16 => {
                rtp_fmt.ptname = "G726-16";
                rtp_fmt.pf_packetize = Some(rtp_packetize_g726_16);
            }
            24 => {
                rtp_fmt.ptname = "G726-24";
                rtp_fmt.pf_packetize = Some(rtp_packetize_g726_24);
            }
            32 => {
                rtp_fmt.ptname = "G726-32";
                rtp_fmt.pf_packetize = Some(rtp_packetize_g726_32);
            }
            40 => {
                rtp_fmt.ptname = "G726-40";
                rtp_fmt.pf_packetize = Some(rtp_packetize_g726_40);
            }
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported G.726 bit rate: {}",
                    p_fmt.bitrate
                )));
            }
        },
        VLC_CODEC_ADPCM_G726 => {
            if p_fmt.bitrate != 32000 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported G.726 bit rate: {}",
                    p_fmt.bitrate
                )));
            }
            rtp_fmt.ptname = "32kadpcm";
            rtp_fmt.pf_packetize = Some(rtp_packetize_g726_32);
        }
        VLC_CODEC_A52 => {
            rtp_fmt.ptname = "ac3";
            rtp_fmt.pf_packetize = Some(rtp_packetize_ac3);
        }
        VLC_CODEC_EAC3 => {
            rtp_fmt.ptname = "eac3";
            rtp_fmt.pf_packetize = Some(rtp_packetize_eac3);
        }
        VLC_CODEC_H263 => {
            rtp_fmt.ptname = "H263-1998";
            rtp_fmt.pf_packetize = Some(rtp_packetize_h263);
        }
        VLC_CODEC_H264 => {
            rtp_fmt.ptname = "H264";
            rtp_fmt.pf_packetize = Some(rtp_packetize_h264);

            if !p_fmt.extra.is_empty() {
                let mut sps_b64: Option<String> = None;
                let mut pps_b64: Option<String> = None;
                let mut hexa = String::new();
                let mut it = AnnexbNalIterator::new(&p_fmt.extra);
                while let Some(nal) = it.next_nal() {
                    if nal.len() < 2 {
                        continue;
                    }
                    let nal_type = nal[0] & 0x1f;
                    if nal_type == H264_NAL_SPS && nal.len() >= 4 {
                        sps_b64 = Some(b64_encode_binary(nal));
                        hexa = format_hex_lower(&nal[1..4]);
                    } else if nal_type == H264_NAL_PPS {
                        pps_b64 = Some(b64_encode_binary(nal));
                    }
                }
                if let (Some(sps), Some(pps)) = (sps_b64, pps_b64) {
                    rtp_fmt.fmtp = Some(format!(
                        "packetization-mode=1;profile-level-id={hexa};sprop-parameter-sets={sps},{pps};"
                    ));
                }
            }
            if rtp_fmt.fmtp.is_none() {
                rtp_fmt.fmtp = Some("packetization-mode=1".to_string());
            }
        }
        VLC_CODEC_HEVC => {
            rtp_fmt.ptname = "H265";
            rtp_fmt.pf_packetize = Some(rtp_packetize_h265);

            let mut profile = p_fmt.profile;
            let mut level = p_fmt.level;
            let mut tiers = -1i32;
            let mut space = -1i32;

            struct NalSet {
                nal: u8,
                extend: u8,
                name: &'static str,
                b64: Option<String>,
            }
            let mut nalsets = [
                NalSet { nal: HEVC_NAL_VPS, extend: 0, name: "vps", b64: None },
                NalSet { nal: HEVC_NAL_SPS, extend: 0, name: "sps", b64: None },
                NalSet { nal: HEVC_NAL_PPS, extend: 0, name: "pps", b64: None },
                NalSet { nal: HEVC_NAL_PREF_SEI, extend: 1, name: "sei", b64: None },
            ];

            if !p_fmt.extra.is_empty() {
                for set in &mut nalsets {
                    let mut it = AnnexbNalIterator::new(&p_fmt.extra);
                    while let Some(nal) = it.next_nal() {
                        if nal.is_empty() {
                            continue;
                        }
                        let nal_type = (nal[0] & 0x7E) >> 1;
                        if nal_type < set.nal || nal_type > set.nal + set.extend {
                            continue;
                        }
                        let encoded = b64_encode_binary(nal);
                        match &mut set.b64 {
                            None => set.b64 = Some(encoded),
                            Some(existing) => {
                                existing.push(',');
                                existing.push_str(&encoded);
                            }
                        }
                        if nal_type == HEVC_NAL_SPS && nal.len() > 12 {
                            if profile < 0 {
                                profile = i32::from(nal[1] & 0x1F);
                            }
                            if space < 0 {
                                space = i32::from(nal[1] >> 6);
                            }
                            if tiers < 0 {
                                tiers = i32::from((nal[1] & 0x20) != 0);
                            }
                            if level < 0 {
                                level = i32::from(nal[12]);
                            }
                        }
                    }
                }
            }

            let mut fmtp = String::from("tx-mode=SRST;");
            if profile >= 0 {
                fmtp.push_str(&format!("profile-id={profile};"));
            }
            if level >= 0 {
                fmtp.push_str(&format!("level-id={level};"));
            }
            if tiers >= 0 {
                fmtp.push_str(&format!("tier-flag={tiers};"));
            }
            if space >= 0 {
                fmtp.push_str(&format!("profile-space={space};"));
            }
            for set in &nalsets {
                if let Some(ref b64) = set.b64 {
                    fmtp.push_str(&format!("sprop-{}={b64};", set.name));
                }
            }
            rtp_fmt.fmtp = Some(fmtp);
        }
        VLC_CODEC_MP4V => {
            rtp_fmt.ptname = "MP4V-ES";
            rtp_fmt.pf_packetize = Some(rtp_packetize_split);
            if !p_fmt.extra.is_empty() {
                let hexa = format_hex_lower(&p_fmt.extra);
                rtp_fmt.fmtp = Some(format!("profile-level-id=3; config={hexa};"));
            }
        }
        VLC_CODEC_MP4A => {
            if !cfg.mp4a_latm {
                let hexa = format_hex_lower(&p_fmt.extra);
                rtp_fmt.ptname = "mpeg4-generic";
                rtp_fmt.pf_packetize = Some(rtp_packetize_mp4a);
                rtp_fmt.fmtp = Some(format!(
                    "streamtype=5; profile-level-id=15; mode=AAC-hbr; config={hexa}; SizeLength=13; IndexLength=3; IndexDeltaLength=3; Profile=1;"
                ));
            } else {
                const AAC_SRATES: [u32; 15] = [
                    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025,
                    8000, 7350, 0, 0,
                ];
                let idx = AAC_SRATES
                    .iter()
                    .position(|&r| r == p_fmt.audio.rate)
                    .unwrap_or(15);
                let config = [
                    0x40u8,
                    0u8,
                    0x20 | (idx as u8),
                    ((p_fmt.audio.channels as u8) << 4),
                    0x3f,
                    0xc0,
                ];
                rtp_fmt.ptname = "MP4A-LATM";
                rtp_fmt.pf_packetize = Some(rtp_packetize_mp4a_latm);
                let hexa = format_hex_lower(&config);
                rtp_fmt.fmtp = Some(format!(
                    "profile-level-id=15; object=2; cpresent=0; config={hexa}"
                ));
            }
        }
        VLC_CODEC_AMR_NB => {
            rtp_fmt.ptname = "AMR";
            rtp_fmt.fmtp = Some("octet-align=1".to_string());
            rtp_fmt.pf_packetize = Some(rtp_packetize_amr);
        }
        VLC_CODEC_AMR_WB => {
            rtp_fmt.ptname = "AMR-WB";
            rtp_fmt.fmtp = Some("octet-align=1".to_string());
            rtp_fmt.pf_packetize = Some(rtp_packetize_amr);
        }
        VLC_CODEC_SPEEX => {
            rtp_fmt.ptname = "SPEEX";
            rtp_fmt.pf_packetize = Some(rtp_packetize_spx);
        }
        VLC_CODEC_VORBIS => {
            rtp_fmt.ptname = "vorbis";
            rtp_fmt.pf_packetize = Some(rtp_packetize_xiph);
            if !p_fmt.extra.is_empty() {
                if let Ok((config, _)) = rtp_xiph_b64_oob_config(&p_fmt.extra, false) {
                    rtp_fmt.fmtp = Some(format!("configuration={config};"));
                }
            }
        }
        VLC_CODEC_THEORA => {
            rtp_fmt.ptname = "theora";
            rtp_fmt.pf_packetize = Some(rtp_packetize_xiph);
            if !p_fmt.extra.is_empty() {
                if let Ok((config, Some(pixel_fmt))) =
                    rtp_xiph_b64_oob_config(&p_fmt.extra, true)
                {
                    if pixel_fmt != 1 {
                        let (c1, c2) = match pixel_fmt {
                            0 => (2u8, 0u8),
                            2 => (2u8, 2u8),
                            3 => (4u8, 4u8),
                            _ => {
                                return Err(VlcError::Generic("invalid theora pixel format".into()));
                            }
                        };
                        rtp_fmt.fmtp = Some(format!(
                            "sampling=YCbCr-4:{c1}:{c2}; width={}; height={}; delivery-method=inline; configuration={config}; delivery-method=in_band;",
                            p_fmt.video.width, p_fmt.video.height
                        ));
                    }
                }
            }
        }
        VLC_CODEC_ITU_T140 => {
            rtp_fmt.ptname = "t140";
            rtp_fmt.clock_rate = 1000;
            rtp_fmt.pf_packetize = Some(rtp_packetize_t140);
        }
        VLC_CODEC_GSM => {
            rtp_fmt.payload_type = 3;
            rtp_fmt.ptname = "GSM";
            rtp_fmt.pf_packetize = Some(rtp_packetize_split);
        }
        VLC_CODEC_OPUS => {
            if p_fmt.audio.channels > 2 {
                return Err(VlcError::Unsupported(format!(
                    "Multistream opus not supported in RTP ({} channels)",
                    p_fmt.audio.channels
                )));
            }
            rtp_fmt.ptname = "opus";
            rtp_fmt.pf_packetize = Some(rtp_packetize_simple);
            rtp_fmt.clock_rate = 48000;
            rtp_fmt.channels = 2;
            if p_fmt.audio.channels == 2 {
                rtp_fmt.fmtp = Some("sprop-stereo=1".to_string());
            }
        }
        VLC_CODEC_VP8 => {
            if p_fmt.has_vpx_alpha() {
                return Err(VlcError::Unsupported("VP8 with alpha extradata".into()));
            }
            rtp_fmt.ptname = "VP8";
            rtp_fmt.pf_packetize = Some(rtp_packetize_vp8);
        }
        VLC_CODEC_R420 => {
            rtp_fmt.ptname = "raw";
            rtp_fmt.pf_packetize = Some(rtp_packetize_r420);
            let colorimetry = if p_fmt.video.visible_height > 576 {
                "709-2"
            } else {
                "601-5"
            };
            rtp_fmt.fmtp = Some(format!(
                "sampling=YCbCr-4:2:0; width={}; height={}; depth=8; colorimetry={colorimetry}",
                p_fmt.video.visible_width, p_fmt.video.visible_height
            ));
        }
        VLC_CODEC_RGB24 => {
            rtp_fmt.ptname = "raw";
            rtp_fmt.pf_packetize = Some(rtp_packetize_rgb24);
            rtp_fmt.fmtp = Some(format!(
                "sampling=RGB; width={}; height={}; depth=8; colorimetry=SMPTE240M",
                p_fmt.video.visible_width, p_fmt.video.visible_height
            ));
        }
        VLC_CODEC_BGR24 => {
            rtp_fmt.ptname = "raw";
            rtp_fmt.pf_packetize = Some(rtp_packetize_bgr24);
            rtp_fmt.fmtp = Some(format!(
                "sampling=BGR; width={}; height={}; depth=8; colorimetry=SMPTE240M",
                p_fmt.video.visible_width, p_fmt.video.visible_height
            ));
        }
        VLC_CODEC_MJPG | VLC_CODEC_JPEG => {
            rtp_fmt.ptname = "JPEG";
            rtp_fmt.payload_type = 26;
            rtp_fmt.pf_packetize = Some(rtp_packetize_jpeg);
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "cannot add this stream (unsupported codec: {other})"
            )));
        }
    }

    Ok(rtp_fmt)
}

/// Sends a Vorbis/Theora packed configuration packet (RFC 5215 §3.1) extracted from `fmtp`
/// (`rtp_packetize_xiph_config`).
pub fn rtp_packetize_xiph_config(
    id: &mut RtpStreamState,
    fmtp: Option<&str>,
    pts: VlcTick,
) -> VlcResult<()> {
    let fmtp = fmtp.ok_or_else(|| VlcError::Generic("missing xiph fmtp".into()))?;
    let start_key = "configuration=";
    let start = fmtp
        .find(start_key)
        .ok_or_else(|| VlcError::Generic("missing configuration= in fmtp".into()))?
        + start_key.len();
    let end = fmtp[start..]
        .find(';')
        .map(|rel| start + rel)
        .ok_or_else(|| VlcError::Generic("unterminated configuration= in fmtp".into()))?;
    let b64 = &fmtp[start..end];

    let max_payload = id
        .rtp_mtu()
        .checked_sub(6)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for xiph config".into()))?;

    let decoded = b64_decode_binary(b64)?;
    if decoded.len() <= 9 {
        return Err(VlcError::Generic("decoded xiph config too short".into()));
    }
    let data = &decoded[9..];
    let count = data.len().div_ceil(max_payload);

    for (i, chunk) in data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 18 + chunk.len()];
        let (fragtype, numpkts): (u32, u32) = if count == 1 {
            (0, 1)
        } else {
            let ft = if i == 0 {
                1
            } else if i == count - 1 {
                3
            } else {
                2
            };
            (ft, 0)
        };
        let header: u32 = ((XIPH_IDENT & 0x00ff_ffff) << 8) | (fragtype << 6) | (1 << 4) | numpkts;

        id.rtp_packetize_common(&mut out_buf, false, pts);
        out_buf[12..16].copy_from_slice(&header.to_be_bytes());
        out_buf[16..18].copy_from_slice(&(chunk.len() as u16).to_be_bytes());
        out_buf[18..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = pts;
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 5215 packetizer for Vorbis and Theora (`rtp_packetize_xiph`).
pub fn rtp_packetize_xiph(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(6)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for xiph".into()))?;
    let count = input.data.len().div_ceil(max_payload);

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 18 + chunk.len()];
        let (fragtype, numpkts): (u32, u32) = if count == 1 {
            (0, 1)
        } else {
            let ft = if i == 0 {
                1
            } else if i == count - 1 {
                3
            } else {
                2
            };
            (ft, 0)
        };
        let header: u32 = ((XIPH_IDENT & 0x00ff_ffff) << 8) | (fragtype << 6) | numpkts;

        id.rtp_packetize_common(&mut out_buf, false, input.pts);
        out_buf[12..16].copy_from_slice(&header.to_be_bytes());
        out_buf[16..18].copy_from_slice(&(chunk.len() as u16).to_be_bytes());
        out_buf[18..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 2250 MPEG-1/2 audio packetizer (`rtp_packetize_mpa`).
pub fn rtp_packetize_mpa(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(4)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for MPA".into()))?;
    let count = input.data.len().div_ceil(max_payload);

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 16 + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, input.pts);
        // mbz = 0
        out_buf[12..14].copy_from_slice(&0u16.to_be_bytes());
        // fragment offset in the current frame
        out_buf[14..16].copy_from_slice(&((i * max_payload) as u16).to_be_bytes());
        out_buf[16..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 2250 MPEG-1/2 video packetizer (`rtp_packetize_mpv`).
pub fn rtp_packetize_mpv(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(4)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for MPV".into()))?;
    let count = input.data.len().div_ceil(max_payload);

    let mut b_sequence_start = 0u32;
    let mut i_temporal_ref = 0u32;
    let mut i_picture_coding_type = 0u32;
    let mut i_fbv = 0u32;
    let mut i_bfc = 0u32;
    let mut i_ffv = 0u32;
    let mut i_ffc = 0u32;
    let mut b_start_slice = 0u32;

    let mut it = AnnexbNalIterator::new(&input.data);
    while let Some(p) = it.next_nal() {
        if p.is_empty() {
            continue;
        }
        if p[0] == 0xb3 {
            b_sequence_start = 1;
        } else if p[0] == 0x00 && p.len() >= 5 {
            i_temporal_ref = (u32::from(p[1]) << 2) | u32::from((p[2] >> 6) & 0x03);
            i_picture_coding_type = u32::from((p[2] >> 3) & 0x07);
            if i_picture_coding_type == 2 || i_picture_coding_type == 3 {
                i_ffv = u32::from((p[3] >> 2) & 0x01);
                i_ffc = u32::from(((p[3] & 0x03) << 1) | ((p[4] >> 7) & 0x01));
                if p.len() > 5 && i_picture_coding_type == 3 {
                    i_fbv = u32::from((p[4] >> 6) & 0x01);
                    i_bfc = u32::from((p[4] >> 3) & 0x07);
                }
            }
        } else if p[0] <= 0xaf {
            b_start_slice = 1;
        }
    }

    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 16 + chunk.len()];
        let h: u32 = (i_temporal_ref << 16)
            | (b_sequence_start << 13)
            | (b_start_slice << 12)
            | (if i + 1 == count { 1 << 11 } else { 0 })
            | (i_picture_coding_type << 8)
            | (i_fbv << 7)
            | (i_bfc << 4)
            | (i_ffv << 3)
            | i_ffc;

        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        out_buf[12..16].copy_from_slice(&h.to_be_bytes());
        out_buf[16..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 4184 AC-3 packetizer (`rtp_packetize_ac3`).
pub fn rtp_packetize_ac3(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(2)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for AC3".into()))?;
    let count = input.data.len().div_ceil(max_payload);

    let mut hdr = [
        if count <= 1 {
            0u8 // One complete frame
        } else if input.data.len() * 5 <= max_payload * 8 {
            1u8 // Initial fragment with at least 5/8th of frame
        } else {
            2u8 // Initial fragment with less than 5/8th of frame
        },
        count as u8,
    ];

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 14 + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, input.pts);
        out_buf[12..14].copy_from_slice(&hdr);
        out_buf[14..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);

        hdr[0] = 3; // Fragment other than initial fragment
    }

    Ok(())
}

/// RFC 4598 E-AC-3 packetizer (`rtp_packetize_eac3`).
pub fn rtp_packetize_eac3(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let mtu = id
        .rtp_mtu()
        .checked_sub(2)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for EAC3".into()))?;
    if input.data.is_empty() {
        return Ok(());
    }

    // Matches upstream `frag_count = (in->i_buffer + mtu - 1) / mtu - 1` safely.
    let frag_count = input.data.len().div_ceil(mtu).saturating_sub(1) as u8;
    let frame_type = u8::from(frag_count > 0);
    let mut offset = 0usize;

    for i in 0..frag_count {
        let last = i == frag_count - 1;
        let remaining = input.data.len() - offset;
        let len = if last { remaining } else { mtu.min(remaining) };
        let mut out_buf = vec![0u8; 14 + len];

        id.rtp_packetize_common(&mut out_buf, false, input.pts);
        out_buf[12] = frame_type;
        out_buf[13] = frag_count;
        out_buf[14..].copy_from_slice(&input.data[offset..offset + len]);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (frag_count as i64);
        id.rtp_packetize_send(out);

        offset += len;
    }

    Ok(())
}

/// Single-frame passthrough RTP packetizer (`rtp_packetize_simple`).
pub fn rtp_packetize_simple(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let marker = (input.flags & BLOCK_FLAG_DISCONTINUITY) != 0;
    let mut out_buf = vec![0u8; RTP_HEADER_LEN + input.data.len()];
    id.rtp_packetize_common(&mut out_buf, marker, input.pts);
    out_buf[RTP_HEADER_LEN..].copy_from_slice(&input.data);

    let mut out = VlcFrame::new(out_buf);
    out.pts = input.pts;
    out.dts = input.dts;
    out.length = input.length;
    out.flags = input.flags;
    out.nb_samples = input.nb_samples;
    id.rtp_packetize_send(out);
    Ok(())
}

/// Generic MTU splitter packetizer (`rtp_packetize_split`).
pub fn rtp_packetize_split(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if max_payload == 0 {
        return Err(VlcError::Generic("MTU too small for split".into()));
    }
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// Linear PCM / G.711 packetizer (`rtp_packetize_pcm`).
pub fn rtp_packetize_pcm(id: &mut RtpStreamState, mut input: VlcFrame) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if max_payload == 0 {
        return Err(VlcError::Generic("MTU too small for PCM".into()));
    }

    let mut offset = 0usize;
    while input.data.len() - offset > max_payload {
        let rem = input.data.len() - offset;
        let duration = (input.length * (max_payload as i64)) / (rem as i64);
        let marker = (input.flags & BLOCK_FLAG_DISCONTINUITY) != 0;

        let mut out_buf = vec![0u8; RTP_HEADER_LEN + max_payload];
        id.rtp_packetize_common(&mut out_buf, marker, input.pts);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(&input.data[offset..offset + max_payload]);
        id.rtp_packetize_send(VlcFrame::new(out_buf));

        offset += max_payload;
        input.pts += duration;
        input.length -= duration;
        input.flags &= !BLOCK_FLAG_DISCONTINUITY;
    }

    let tail = if offset == 0 {
        input
    } else {
        let mut f = VlcFrame::new(input.data[offset..].to_vec());
        f.pts = input.pts;
        f.dts = input.dts;
        f.length = input.length;
        f.flags = input.flags;
        f.nb_samples = input.nb_samples;
        f
    };
    rtp_packetize_simple(id, tail)
}

/// Splits and byte-swaps 16-bit little-endian PCM to network byte order (`rtp_packetize_swab`).
pub fn rtp_packetize_swab(id: &mut RtpStreamState, mut input: VlcFrame) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if max_payload == 0 {
        return Err(VlcError::Generic("MTU too small for swab PCM".into()));
    }

    let mut offset = 0usize;
    while offset < input.data.len() {
        let rem = input.data.len() - offset;
        let payload = max_payload.min(rem);
        let duration = (input.length * (payload as i64)) / (rem as i64);
        let marker = (input.flags & BLOCK_FLAG_DISCONTINUITY) != 0;

        let mut out_buf = vec![0u8; RTP_HEADER_LEN + payload];
        id.rtp_packetize_common(&mut out_buf, marker, input.pts);
        let src = &input.data[offset..offset + payload];
        let dst = &mut out_buf[RTP_HEADER_LEN..];
        let mut j = 0usize;
        while j + 1 < payload {
            dst[j] = src[j + 1];
            dst[j + 1] = src[j];
            j += 2;
        }
        if j < payload {
            dst[j] = src[j];
        }
        id.rtp_packetize_send(VlcFrame::new(out_buf));

        offset += payload;
        input.pts += duration;
        input.length -= duration;
        input.flags &= !BLOCK_FLAG_DISCONTINUITY;
    }

    Ok(())
}

/// RFC 3016 MPEG-4 Audio LATM packetizer (`rtp_packetize_mp4a_latm`).
pub fn rtp_packetize_mp4a_latm(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(2)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for MP4A-LATM".into()))?;
    let mut latm_hdr_size = input.data.len() / 0xff + 1;
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        if i != 0 {
            latm_hdr_size = 0;
        }
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + latm_hdr_size + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);

        if i == 0 {
            let mut tmp = input.data.len();
            let mut idx = RTP_HEADER_LEN;
            while tmp > 0xfe {
                out_buf[idx] = 0xff;
                idx += 1;
                tmp -= 0xff;
            }
            out_buf[idx] = tmp as u8;
        }

        out_buf[RTP_HEADER_LEN + latm_hdr_size..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 3640 MPEG-4 Generic (AAC-hbr) packetizer (`rtp_packetize_mp4a`).
pub fn rtp_packetize_mp4a(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(4)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for MP4A".into()))?;
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; 16 + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        // AU headers length in bits (16 bits = 2 bytes)
        out_buf[12] = 0;
        out_buf[13] = 2 * 8;
        // AU size (13 bits) + AU index (3 bits = 0)
        let au_hdr = ((input.data.len() as u16) << 3) | 0;
        out_buf[14..16].copy_from_slice(&au_hdr.to_be_bytes());
        out_buf[16..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 2429 H.263-1998 packetizer (`rtp_packetize_h263`).
pub fn rtp_packetize_h263(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(RTP_H263_HEADER_SIZE)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for H.263".into()))?;

    if input.data.len() < 2 || input.data[0] != 0 || input.data[1] != 0 {
        return Err(VlcError::Generic("invalid H.263 PSC prefix".into()));
    }

    // Remove 2 leading zero bytes.
    let data = &input.data[2..];
    let count = data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; RTP_H263_PAYLOAD_START + chunk.len()];
        let p_bit: u16 = u16::from(i == 0);
        let h: u16 = p_bit << 10;

        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        out_buf[12..14].copy_from_slice(&h.to_be_bytes());
        out_buf[RTP_H263_PAYLOAD_START..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 3984 / RFC 6184 H.264 NAL packetizer (`rtp_packetize_h264_nal`).
pub fn rtp_packetize_h264_nal(
    id: &mut RtpStreamState,
    data: &[u8],
    pts: VlcTick,
    dts: VlcTick,
    last: bool,
    length: VlcTick,
) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if data.len() < 2 {
        return Ok(());
    }

    let nal_hdr = data[0];
    let nal_type = nal_hdr & 0x1f;

    if data.len() <= max_payload {
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + data.len()];
        id.rtp_packetize_common(&mut out_buf, last, pts);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(data);

        let mut out = VlcFrame::new(out_buf);
        out.dts = dts;
        out.length = length;
        id.rtp_packetize_send(out);
    } else {
        let fu_max = max_payload
            .checked_sub(2)
            .filter(|&m| m > 0)
            .ok_or_else(|| VlcError::Generic("MTU too small for H.264 FU-A".into()))?;
        let body = &data[1..];
        let count = body.len().div_ceil(fu_max);

        for (i, chunk) in body.chunks(fu_max).enumerate() {
            let is_last_frag = i + 1 == count;
            let mut out_buf = vec![0u8; 14 + chunk.len()];
            id.rtp_packetize_common(&mut out_buf, last && is_last_frag, pts);
            // FU indicator
            out_buf[12] = (nal_hdr & 0x60) | 28;
            // FU header
            out_buf[13] = (if i == 0 { 0x80 } else { 0x00 })
                | (if is_last_frag { 0x40 } else { 0x00 })
                | nal_type;
            out_buf[14..].copy_from_slice(chunk);

            let mut out = VlcFrame::new(out_buf);
            out.dts = dts + (i as i64) * length / (count as i64);
            out.length = length / (count as i64);
            id.rtp_packetize_send(out);
        }
    }

    Ok(())
}

/// RFC 3984 H.264 Annex-B packetizer (`rtp_packetize_h264`).
pub fn rtp_packetize_h264(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    if input.data.is_empty() {
        return Ok(());
    }
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };
    let mut it = AnnexbNalIterator::new(&input.data);
    while let Some(nal) = it.next_nal() {
        let is_last = it.is_at_tail();
        let nal_len = input.length * (nal.len() as i64) / (input.data.len() as i64);
        rtp_packetize_h264_nal(id, nal, pts, input.dts, is_last, nal_len)?;
    }
    Ok(())
}

/// RFC 7798 HEVC NAL packetizer (`rtp_packetize_h265_nal`).
pub fn rtp_packetize_h265_nal(
    id: &mut RtpStreamState,
    data: &[u8],
    pts: VlcTick,
    dts: VlcTick,
    last: bool,
    length: VlcTick,
) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if data.len() < 3 {
        return Ok(());
    }

    if data.len() <= max_payload {
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + data.len()];
        id.rtp_packetize_common(&mut out_buf, last, pts);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(data);

        let mut out = VlcFrame::new(out_buf);
        out.dts = dts;
        out.length = length;
        id.rtp_packetize_send(out);
    } else {
        let fu_max = max_payload
            .checked_sub(3)
            .filter(|&m| m > 0)
            .ok_or_else(|| VlcError::Generic("MTU too small for H.265 FU".into()))?;
        let nal_hdr = (u16::from_be_bytes([data[0], data[1]]) & 0x81FF) | 0x6200; // PT 49
        let nal_type = (data[0] & 0x7E) >> 1;
        let body = &data[2..];
        let count = body.len().div_ceil(fu_max);

        for (i, chunk) in body.chunks(fu_max).enumerate() {
            let is_last_frag = i + 1 == count;
            let mut out_buf = vec![0u8; 15 + chunk.len()];
            id.rtp_packetize_common(&mut out_buf, last && is_last_frag, pts);
            out_buf[12] = (nal_hdr >> 8) as u8;
            out_buf[13] = (nal_hdr & 0x00FF) as u8;
            out_buf[14] = (if i == 0 { 0x80 } else { 0x00 })
                | (if is_last_frag { 0x40 } else { 0x00 })
                | nal_type;
            out_buf[15..].copy_from_slice(chunk);

            let mut out = VlcFrame::new(out_buf);
            out.dts = dts + (i as i64) * length / (count as i64);
            out.length = length / (count as i64);
            id.rtp_packetize_send(out);
        }
    }

    Ok(())
}

/// RFC 7798 HEVC Annex-B packetizer (`rtp_packetize_h265`).
pub fn rtp_packetize_h265(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    if input.data.is_empty() {
        return Ok(());
    }
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };
    let mut it = AnnexbNalIterator::new(&input.data);
    while let Some(nal) = it.next_nal() {
        let is_last = it.is_at_tail();
        let nal_len = input.length * (nal.len() as i64) / (input.data.len() as i64);
        rtp_packetize_h265_nal(id, nal, pts, input.dts, is_last, nal_len)?;
    }
    Ok(())
}

/// RFC 4867 AMR / AMR-WB octet-aligned packetizer (`rtp_packetize_amr`).
pub fn rtp_packetize_amr(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(2)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for AMR".into()))?;
    if input.data.is_empty() {
        return Ok(());
    }
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        // 12 RTP header + 1 CMR + 1 ToC + (chunk.len() - 1) speech data
        let mut out_buf = vec![0u8; 13 + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        out_buf[12] = 0xF0; // CMR
        out_buf[13] = chunk[0] & 0x7C; // ToC
        if chunk.len() > 1 {
            out_buf[14..].copy_from_slice(&chunk[1..]);
        }

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 4103 T.140 text packetizer with UTF-8 boundary preservation (`rtp_packetize_t140`).
pub fn rtp_packetize_t140(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id.rtp_mtu();
    if max_payload == 0 {
        return Err(VlcError::Generic("MTU too small for T.140".into()));
    }

    let mut pos = 0usize;
    let mut packet_idx = 0i64;
    while pos < input.data.len() {
        let rem = input.data.len() - pos;
        let mut payload = rem;

        // Make sure we stop on a UTF-8 character boundary.
        if rem > max_payload {
            payload = max_payload;
            while (input.data[pos + payload] & 0xC0) == 0x80 {
                if payload == 0 {
                    return Ok(()); // fishy input
                }
                payload -= 1;
            }
        }

        let mut out_buf = vec![0u8; RTP_HEADER_LEN + payload];
        id.rtp_packetize_common(&mut out_buf, false, input.pts + packet_idx);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(&input.data[pos..pos + payload]);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.pts;
        out.length = 0;
        id.rtp_packetize_send(out);

        pos += payload;
        packet_idx += 1;
    }

    Ok(())
}

/// RFC 5574 Speex packetizer with 32-bit word padding (`rtp_packetize_spx`).
pub fn rtp_packetize_spx(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let data_size = input.data.len();
    if data_size > id.rtp_mtu() {
        return Ok(());
    }

    let padding = (4 - (data_size % 4)) % 4;
    let payload_size = data_size + padding;
    let mut out_buf = vec![0u8; RTP_HEADER_LEN + payload_size];

    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };
    id.rtp_packetize_common(&mut out_buf, false, pts);
    out_buf[RTP_HEADER_LEN..RTP_HEADER_LEN + data_size].copy_from_slice(&input.data);

    if padding > 0 {
        out_buf[RTP_HEADER_LEN + data_size] = 0x7F;
        for pad_byte in &mut out_buf[RTP_HEADER_LEN + data_size + 1..] {
            *pad_byte = 0xFF;
        }
    }

    let mut out = VlcFrame::new(out_buf);
    out.dts = input.dts;
    out.length = input.length;
    id.rtp_packetize_send(out);
    Ok(())
}

fn rtp_packetize_g726(id: &mut RtpStreamState, input: VlcFrame, pad: isize) -> VlcResult<()> {
    let max_signed = ((id.rtp_mtu() as isize) - 12 + pad - 1) & !pad;
    if max_signed <= 0 {
        return Err(VlcError::Generic("MTU too small for G.726".into()));
    }
    let max_payload = max_signed as usize;
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, false, pts);
        out_buf[RTP_HEADER_LEN..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

pub fn rtp_packetize_g726_16(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_g726(id, input, 4)
}

pub fn rtp_packetize_g726_24(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_g726(id, input, 8)
}

pub fn rtp_packetize_g726_32(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_g726(id, input, 2)
}

pub fn rtp_packetize_g726_40(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_g726(id, input, 8)
}

/// RFC 7741 VP8 packetizer (`rtp_packetize_vp8`).
pub fn rtp_packetize_vp8(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let max_payload = id
        .rtp_mtu()
        .checked_sub(RTP_VP8_HEADER_SIZE)
        .filter(|&m| m > 0)
        .ok_or_else(|| VlcError::Generic("MTU too small for VP8".into()))?;
    let count = input.data.len().div_ceil(max_payload);
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    for (i, chunk) in input.data.chunks(max_payload).enumerate() {
        let mut out_buf = vec![0u8; RTP_VP8_PAYLOAD_START + chunk.len()];
        id.rtp_packetize_common(&mut out_buf, i + 1 == count, pts);
        // All frames are marked as reference ones; S=1 for first packet.
        out_buf[12] = if i == 0 { 0x10 } else { 0x00 };
        out_buf[RTP_VP8_PAYLOAD_START..].copy_from_slice(chunk);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts + (i as i64) * input.length / (count as i64);
        out.length = input.length / (count as i64);
        id.rtp_packetize_send(out);
    }

    Ok(())
}

/// RFC 4175 uncompressed raw video packetizer (`rtp_packetize_rawvideo`).
pub fn rtp_packetize_rawvideo(
    id: &mut RtpStreamState,
    input: VlcFrame,
    format: VlcFourcc,
) -> VlcResult<()> {
    let (width, height) = id.rtp_get_video_geometry()?;
    let (pgroup, xdec, ydec) = if format == VLC_CODEC_RGB24 || format == VLC_CODEC_BGR24 {
        (3usize, 1usize, 1usize)
    } else if format == VLC_CODEC_R420 {
        (6usize, 2usize, 2usize)
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported rawvideo format: {format}"
        )));
    };

    let line_header_size = 6usize;
    let min_line_size = line_header_size + pgroup;
    let mut r420_offset = 0usize;

    let mut line_number = 0usize;
    let mut column = 0usize;
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    while line_number < height {
        let max_payload = id
            .rtp_mtu()
            .checked_sub(RTP_HEADER_LEN)
            .filter(|&m| m > 2)
            .ok_or_else(|| VlcError::Generic("MTU too small for RFC 4175 rawvideo".into()))?;
        let mut payload_rem = max_payload;
        let mut out_buf = vec![0u8; RTP_HEADER_LEN + max_payload];

        // Extended sequence number
        let ext_seq = id.rtp_get_extended_sequence();
        out_buf[RTP_HEADER_LEN..RTP_HEADER_LEN + 2].copy_from_slice(&ext_seq.to_be_bytes());
        let mut cursor = RTP_HEADER_LEN + 2;
        payload_rem -= 2;

        let headers_start = cursor;
        let mut cont = 0x80u8;
        while cont != 0 && payload_rem > min_line_size {
            payload_rem -= line_header_size;

            let mut pixels = width.saturating_sub(column);
            let mut length = (pixels * pgroup) / xdec;

            let next_line = payload_rem >= length;
            if !next_line {
                pixels = (payload_rem / pgroup) * xdec;
                length = (pixels * pgroup) / xdec;
            }
            payload_rem -= length;

            out_buf[cursor..cursor + 2].copy_from_slice(&(length as u16).to_be_bytes());
            cursor += 2;

            // Field = 0 (progressive)
            out_buf[cursor..cursor + 2].copy_from_slice(&(line_number as u16).to_be_bytes());
            cursor += 2;

            cont = if payload_rem > min_line_size && line_number < height.saturating_sub(ydec) {
                0x80
            } else {
                0x00
            };

            out_buf[cursor..cursor + 2].copy_from_slice(&(column as u16).to_be_bytes());
            out_buf[cursor] |= cont;
            cursor += 2;

            if next_line {
                column = 0;
                line_number += ydec;
            } else {
                column += pixels;
            }
        }
        let headers_end = cursor;

        // Write actual pixel data for each line descriptor recorded above.
        let mut hdr_pos = headers_start;
        let mut cont_read = 0x80u8;
        while cont_read != 0 && hdr_pos + line_header_size <= headers_end {
            let length = u16::from_be_bytes([out_buf[hdr_pos], out_buf[hdr_pos + 1]]) as usize;
            let lin = (u16::from_be_bytes([out_buf[hdr_pos + 2], out_buf[hdr_pos + 3]]) & 0x7fff)
                as usize;
            let mut offs = (u16::from_be_bytes([out_buf[hdr_pos + 4], out_buf[hdr_pos + 5]])
                & 0x7fff) as usize;
            cont_read = out_buf[hdr_pos + 4] & 0x80;
            hdr_pos += line_header_size;

            if format == VLC_CODEC_RGB24 || format == VLC_CODEC_BGR24 {
                let ystride = width * pgroup;
                offs /= xdec;
                let src_start = lin * ystride + offs * pgroup;
                let src_end = src_start + length;
                if src_end > input.data.len() {
                    return Err(VlcError::Generic("rawvideo input buffer too short".into()));
                }
                out_buf[cursor..cursor + length].copy_from_slice(&input.data[src_start..src_end]);
                cursor += length;
            } else {
                let src_end = r420_offset + length;
                if src_end > input.data.len() {
                    return Err(VlcError::Generic("R420 input buffer too short".into()));
                }
                out_buf[cursor..cursor + length]
                    .copy_from_slice(&input.data[r420_offset..src_end]);
                cursor += length;
                r420_offset = src_end;
            }
        }

        out_buf.truncate(cursor);
        id.rtp_packetize_common(&mut out_buf, line_number >= height, pts);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts;
        out.length = input.length;
        id.rtp_packetize_send(out);
    }

    Ok(())
}

pub fn rtp_packetize_r420(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_rawvideo(id, input, VLC_CODEC_R420)
}

pub fn rtp_packetize_rgb24(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_rawvideo(id, input, VLC_CODEC_RGB24)
}

pub fn rtp_packetize_bgr24(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    rtp_packetize_rawvideo(id, input, VLC_CODEC_BGR24)
}

/// RFC 2435 JPEG packetizer (`rtp_packetize_jpeg`).
pub fn rtp_packetize_jpeg(id: &mut RtpStreamState, input: VlcFrame) -> VlcResult<()> {
    let data = &input.data;
    if data.len() < 2 || u16::from_be_bytes([data[0], data[1]]) != 0xffd8 {
        return Err(VlcError::Generic("JPEG SOI marker missing".into()));
    }

    let mut pos = 2usize;
    let mut qtables: Option<&[u8]> = None;
    let mut nb_qtables = 0usize;
    let mut y_sampling_factor = 0u8;
    let mut w = 0usize;
    let mut h = 0usize;
    let mut restart_interval = 0u16;
    let mut dri_found = false;
    let mut header_finished = false;

    while !header_finished && pos + 4 <= data.len() {
        let marker = u16::from_be_bytes([data[pos], data[pos + 1]]);
        if (marker & 0xff00) != 0xff00 {
            return Err(VlcError::Generic("invalid JPEG marker".into()));
        }
        let section_size = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if section_size < 2 || pos + 2 + section_size > data.len() {
            return Err(VlcError::Generic("truncated JPEG marker section".into()));
        }
        let section_body = &data[pos + 4..pos + 2 + section_size];

        match marker {
            0xffdb => {
                if section_body.is_empty() || section_body[0] != 0 {
                    return Err(VlcError::Unsupported(
                        "only 8-bit JPEG quantization tables are supported".into(),
                    ));
                }
                nb_qtables = section_size / 65;
                qtables = Some(section_body);
            }
            0xffc0 => {
                if section_body.len() < 15 {
                    return Err(VlcError::Generic("truncated JPEG SOF0 section".into()));
                }
                let height = u16::from_be_bytes([section_body[1], section_body[2]]) as usize;
                let width = u16::from_be_bytes([section_body[3], section_body[4]]) as usize;
                if width > 2040 || height > 2040 {
                    return Err(VlcError::Unsupported(
                        "JPEG dimensions exceed RFC 2435 2040px limit".into(),
                    ));
                }
                w = ((width + 7) & !7) >> 3;
                h = ((height + 7) & !7) >> 3;

                if section_body[5] != 3 {
                    return Err(VlcError::Unsupported(
                        "RFC 2435 requires exactly 3 JPEG components".into(),
                    ));
                }
                for j in 0..3 {
                    let comp_id = section_body[6 + j * 3];
                    let sampling = section_body[6 + j * 3 + 1];
                    if comp_id == 1 {
                        y_sampling_factor = sampling;
                    } else if sampling != 0x11 {
                        return Err(VlcError::Unsupported(
                            "unsupported JPEG chroma sampling factor".into(),
                        ));
                    }
                }
            }
            0xffdd => {
                if section_body.len() < 2 {
                    return Err(VlcError::Generic("truncated JPEG DRI section".into()));
                }
                restart_interval = u16::from_be_bytes([section_body[0], section_body[1]]);
                dri_found = true;
            }
            0xffda => {
                header_finished = true;
            }
            _ => {}
        }

        pos += 2 + section_size;
    }

    if !header_finished || w == 0 || h == 0 {
        return Err(VlcError::Generic("incomplete JPEG header".into()));
    }

    let mut jpeg_type: u8 = match y_sampling_factor {
        0x22 => 1, // yuvj420p
        0x21 => 0, // yuvj422p
        _ => {
            return Err(VlcError::Unsupported(
                "JPEG sampling format unsupported by RFC 2435".into(),
            ));
        }
    };
    if dri_found {
        jpeg_type += 64;
    }

    let mut off = 0usize;
    let pts = if input.pts != VLC_TICK_INVALID {
        input.pts
    } else {
        input.dts
    };

    while pos < data.len() {
        let mut hdr_size = 8 + if dri_found { 4 } else { 0 };
        if off == 0 && nb_qtables > 0 {
            hdr_size += 4 + 64 * nb_qtables;
        }

        let mtu_avail = id
            .rtp_mtu()
            .checked_sub(hdr_size)
            .filter(|&m| m > 0)
            .ok_or_else(|| VlcError::Generic("MTU too small for JPEG header".into()))?;
        let rem = data.len() - pos;
        let payload = rem.min(mtu_avail);

        let mut out_buf = vec![0u8; RTP_HEADER_LEN + hdr_size + payload];
        let mut p = RTP_HEADER_LEN;

        // Type-specific (0) + 24-bit fragment offset
        out_buf[p..p + 4].copy_from_slice(&((off as u32) & 0x00ff_ffff).to_be_bytes());
        p += 4;
        out_buf[p] = jpeg_type;
        p += 1;
        out_buf[p] = 255; // Q value indicating explicit quantization tables
        p += 1;
        out_buf[p] = w as u8;
        p += 1;
        out_buf[p] = h as u8;
        p += 1;

        if dri_found {
            out_buf[p..p + 2].copy_from_slice(&restart_interval.to_be_bytes());
            p += 2;
            out_buf[p..p + 2].copy_from_slice(&0xffffu16.to_be_bytes());
            p += 2;
        }

        if off == 0 && nb_qtables > 0 {
            let qt = qtables.ok_or_else(|| VlcError::Generic("missing JPEG qtables".into()))?;
            out_buf[p] = 0;
            out_buf[p + 1] = 0;
            out_buf[p + 2..p + 4].copy_from_slice(&((64 * nb_qtables) as u16).to_be_bytes());
            p += 4;
            for i in 0..nb_qtables {
                let start = 65 * i + 1;
                let end = start + 64;
                if end > qt.len() {
                    return Err(VlcError::Generic("truncated JPEG qtable".into()));
                }
                out_buf[p..p + 64].copy_from_slice(&qt[start..end]);
                p += 64;
            }
        }

        id.rtp_packetize_common(&mut out_buf, payload == rem, pts);
        out_buf[p..p + payload].copy_from_slice(&data[pos..pos + payload]);

        let mut out = VlcFrame::new(out_buf);
        out.dts = input.dts;
        out.length = input.length;
        id.rtp_packetize_send(out);

        pos += payload;
        off += payload;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtp_get_fmt_static_and_dynamic_payloads() {
        let mut pcmu = RtpEsFormat::new(EsCategory::Audio, VLC_CODEC_MULAW);
        pcmu.audio = RtpAudioFormat { rate: 8000, channels: 1 };
        let fmt_pcmu = rtp_get_fmt(Some(&pcmu), None, RtpConfig::default()).unwrap();
        assert_eq!(fmt_pcmu.payload_type, 0);
        assert_eq!(fmt_pcmu.ptname, "PCMU");
        assert_eq!(fmt_pcmu.clock_rate, 8000);

        let mut opus = RtpEsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);
        opus.audio = RtpAudioFormat { rate: 44100, channels: 2 };
        let fmt_opus = rtp_get_fmt(Some(&opus), None, RtpConfig::default()).unwrap();
        assert_eq!(fmt_opus.payload_type, 96);
        assert_eq!(fmt_opus.clock_rate, 48000);
        assert_eq!(fmt_opus.channels, 2);
        assert_eq!(fmt_opus.fmtp.as_deref(), Some("sprop-stereo=1"));

        let fmt_ts = rtp_get_fmt(None, Some("ts"), RtpConfig::default()).unwrap();
        assert_eq!(fmt_ts.payload_type, 33);
        assert_eq!(fmt_ts.ptname, "MP2T");
        assert!(fmt_ts.pf_packetize.is_none());
    }

    #[test]
    fn test_rtp_get_fmt_h264_and_hevc_fmtp() {
        let mut h264 = RtpEsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        // Annex-B SPS (NAL type 7, profile 0x42 0x00 0x1e) + PPS (NAL type 8)
        h264.extra = vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e, 0xda, 0x01,
            0x00, 0x00, 0x01, 0x68, 0xce, 0x3c, 0x80,
        ];
        let fmt = rtp_get_fmt(Some(&h264), None, RtpConfig::default()).unwrap();
        let fmtp = fmt.fmtp.unwrap();
        assert!(fmtp.starts_with("packetization-mode=1;profile-level-id=42001e;sprop-parameter-sets="));

        let mut mp4a = RtpEsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
        mp4a.audio = RtpAudioFormat { rate: 48000, channels: 2 };
        let latm = rtp_get_fmt(Some(&mp4a), None, RtpConfig { mp4a_latm: true }).unwrap();
        assert_eq!(latm.ptname, "MP4A-LATM");
        assert_eq!(
            latm.fmtp.as_deref(),
            Some("profile-level-id=15; object=2; cpresent=0; config=400023203fc0")
        );
    }

    #[test]
    fn test_h264_packetize_single_and_fua() {
        let h264 = RtpEsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let fmt = rtp_get_fmt(Some(&h264), None, RtpConfig::default()).unwrap();
        let mut state = RtpStreamState::new(&fmt, 28, 0x0001_000a, [1, 2, 3, 4]);
        // rtp_mtu = 16 bytes; single small NAL (4 bytes) + large NAL (30 bytes -> FU-A 3 frags of 14,14,1)
        let mut frame = VlcFrame::new(vec![
            0x00, 0x00, 0x01, 0x65, 0x11, 0x22, 0x33,
            0x00, 0x00, 0x01, 0x41,
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26, 27, 28, 29,
        ]);
        frame.pts = 1_000_000;
        frame.dts = 1_000_000;
        frame.length = 33_333;

        rtp_packetize_h264(&mut state, frame).unwrap();
        let pkts = state.take_packets();
        assert_eq!(pkts.len(), 4);
        // Packet 0: single NAL, marker=false
        assert_eq!(pkts[0].data[1] & 0x80, 0);
        assert_eq!(&pkts[0].data[12..], &[0x65, 0x11, 0x22, 0x33]);
        // Packets 1..=3: FU-A (type 28 | NRI 0x40 = 0x5c)
        assert_eq!(pkts[1].data[12], 0x5c);
        assert_eq!(pkts[1].data[13], 0x81); // S=1, E=0, type=1
        assert_eq!(pkts[1].data[1] & 0x80, 0);
        assert_eq!(pkts[2].data[12], 0x5c);
        assert_eq!(pkts[2].data[13], 0x01); // S=0, E=0, type=1
        assert_eq!(pkts[3].data[12], 0x5c);
        assert_eq!(pkts[3].data[13], 0x41); // S=0, E=1, type=1
        assert_eq!(pkts[3].data[1] & 0x80, 0x80); // marker=true on final fragment of final NAL
    }

    #[test]
    fn test_t140_utf8_boundary_and_spx_padding() {
        let t140 = RtpEsFormat::new(EsCategory::Spu, VLC_CODEC_ITU_T140);
        let fmt_t140 = rtp_get_fmt(Some(&t140), None, RtpConfig::default()).unwrap();
        // MTU = 16 => max payload = 4. "a€b" is 1 + 3 + 1 = 5 bytes; split must not cut inside '€' (E2 82 AC).
        let mut st_t140 = RtpStreamState::new(&fmt_t140, 16, 1, [0; 4]);
        let mut f_t140 = VlcFrame::new("a€b".as_bytes().to_vec());
        f_t140.pts = 100;
        rtp_packetize_t140(&mut st_t140, f_t140).unwrap();
        let pkts = st_t140.take_packets();
        assert_eq!(pkts.len(), 2);
        assert_eq!(std::str::from_utf8(&pkts[0].data[12..]).unwrap(), "a€");
        assert_eq!(std::str::from_utf8(&pkts[1].data[12..]).unwrap(), "b");

        let spx = RtpEsFormat::new(EsCategory::Audio, VLC_CODEC_SPEEX);
        let fmt_spx = rtp_get_fmt(Some(&spx), None, RtpConfig::default()).unwrap();
        let mut st_spx = RtpStreamState::new(&fmt_spx, 100, 1, [0; 4]);
        rtp_packetize_spx(&mut st_spx, VlcFrame::new(vec![0x11, 0x22])).unwrap();
        let spx_pkts = st_spx.take_packets();
        assert_eq!(spx_pkts.len(), 1);
        assert_eq!(&spx_pkts[0].data[12..], &[0x11, 0x22, 0x7F, 0xFF]);
    }

    #[test]
    fn test_xiph_b64_oob_config_and_packetize_config() {
        // Construct 3 minimal Xiph headers using lacing: sizes 4, 3, 2
        let extra = vec![2, 4, 3, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let (cfg, _) = rtp_xiph_b64_oob_config(&extra, false).unwrap();
        let fmtp = format!("configuration={cfg};");
        let vorbis = RtpEsFormat::new(EsCategory::Audio, VLC_CODEC_VORBIS);
        let fmt = rtp_get_fmt(Some(&vorbis), None, RtpConfig::default()).unwrap();
        let mut state = RtpStreamState::new(&fmt, 128, 0, [9, 8, 7, 6]);
        rtp_packetize_xiph_config(&mut state, Some(&fmtp), 5000).unwrap();
        let pkts = state.take_packets();
        assert_eq!(pkts.len(), 1);
        // Header: ident=0 (24b), fragtype=0, datatype=1 (packed config), numpkts=1 => 0x00000011
        assert_eq!(&pkts[0].data[12..16], &[0x00, 0x00, 0x00, 0x11]);
    }
}
