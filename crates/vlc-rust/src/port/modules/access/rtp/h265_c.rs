//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/h265.c` (RTP H.265 / HEVC payload parser).
//!
//! Upstream provenance:
//! - Source: `modules/access/rtp/h265.c` (with inline helpers from `h26x.h` and `fmtp.h`)
//! - Copyright (C) 2022 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// HEVC four-character codec code (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Flag indicating Decoding Order Number (DONL/DOND) fields are present (`FLAG_DONL`).
pub const FLAG_DONL: u32 = 1;

/// Annex B 4-byte NAL unit start code (`0x00000001`).
pub const ANNEXB_HEADER: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Block flag marking stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;

/// Block flag marking the end of an access unit (`BLOCK_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 1 << 11;

/// RTP H.265 NAL unit types defined by RFC 7798.
pub const H265_NAL_AP: u8 = 48;
pub const H265_NAL_FU: u8 = 49;
pub const H265_NAL_PACI: u8 = 50;

/// SDP payload type description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SdpPt {
    pub name: String,
    pub parameters: String,
}

impl SdpPt {
    pub fn new(name: impl Into<String>, parameters: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parameters: parameters.into(),
        }
    }
}

/// Per-packet RTP header metadata (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct RtpPktInfo {
    /// RTP Marker (`M`) bit indicating Access Unit end (`b_au_end`).
    pub m: bool,
    /// RTP sequence number.
    pub seq: u16,
    /// RTP 90 kHz timestamp.
    pub timestamp: u32,
}

/// Elementary stream format descriptor (`es_format_t` subset for RTP H.265).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_HEVC,
            packetized: false,
        }
    }
}

/// Minimal DTS generator state mirroring `struct dtsgen_t` from `live555_dtsgen.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DtsGen {
    last_pts: VlcTick,
    last_dts: VlcTick,
}

impl DtsGen {
    pub fn new() -> Self {
        Self {
            last_pts: VLC_TICK_INVALID,
            last_dts: VLC_TICK_INVALID,
        }
    }

    pub fn resync(&mut self) {
        self.last_pts = VLC_TICK_INVALID;
        self.last_dts = VLC_TICK_INVALID;
    }

    pub fn add_next_pts(&mut self, pts: VlcTick) {
        self.last_pts = pts;
        if pts != VLC_TICK_INVALID {
            self.last_dts = pts;
        }
    }

    pub fn get_dts(&self) -> VlcTick {
        self.last_dts
    }
}

/// Payload type opaque state (`struct h265_pt_opaque`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct H265PtOpaque {
    /// Concatenated Annex-B VPS/SPS/PPS extracted from SDP `fmtp`.
    pub sdpxps: Option<Vec<u8>>,
    /// Whether `sprop-max-don-diff > 0` requires DONL/DOND parsing.
    pub b_donl: bool,
}

/// Active RTP H.26x parser instance state (`struct rtp_h26x_sys`).
#[derive(Debug, Clone, PartialEq)]
pub struct RtpH26xSys {
    pub flags: u32,
    pub pts: VlcTick,
    pub packets: Vec<Vec<u8>>,
    pub xps: Option<Vec<u8>>,
    pub fmt: EsFormat,
    pub dtsgen: DtsGen,
    pub output_frames: Vec<VlcFrame>,
}

impl Default for RtpH26xSys {
    fn default() -> Self {
        Self {
            flags: 0,
            pts: VLC_TICK_INVALID,
            packets: Vec::new(),
            xps: None,
            fmt: EsFormat::default(),
            dtsgen: DtsGen::new(),
            output_frames: Vec::new(),
        }
    }
}

impl RtpH26xSys {
    /// Clears buffered fragment chains and pending extradata (`rtp_h26x_clear`).
    pub fn clear(&mut self) {
        self.packets.clear();
        self.xps = None;
    }

    /// Drains and returns all emitted output frames.
    pub fn drain_output(&mut self) -> Vec<VlcFrame> {
        std::mem::take(&mut self.output_frames)
    }
}

/// Looks up a semicolon-delimited `name=value` parameter in SDP `fmtp` (`vlc_sdp_fmtp_get_str`).
pub fn vlc_sdp_fmtp_get_str<'a>(desc: &'a SdpPt, name: &str) -> Option<&'a str> {
    let mut p = desc.parameters.as_str();
    while !p.is_empty() {
        p = p.trim_start_matches(' ');
        if p.len() > name.len()
            && p.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes())
            && p.as_bytes()[name.len()] == b'='
        {
            let val_start = &p[name.len() + 1..];
            let end = val_start.find(';').unwrap_or(val_start.len());
            return Some(&val_start[..end]);
        }
        match p.find(';') {
            Some(idx) => p = &p[idx + 1..],
            None => break,
        }
    }
    None
}

/// Parses an unsigned 16-bit integer from SDP `fmtp` (`vlc_sdp_fmtp_get_u16`).
pub fn vlc_sdp_fmtp_get_u16(desc: &SdpPt, name: &str) -> VlcResult<u16> {
    let val = vlc_sdp_fmtp_get_str(desc, name)
        .ok_or_else(|| VlcError::NotFound(format!("missing fmtp parameter {name}")))?;
    if val.is_empty() {
        return Err(VlcError::InvalidArg(format!("empty fmtp parameter {name}")));
    }
    val.parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid u16 fmtp parameter {name}={val}")))
}

/// Decodes a Base64 slice up to padding or comma/semicolon delimiter (mirrors `vlc_b64_decode_binary`).
fn decode_base64_segment(input: &str) -> Option<Vec<u8>> {
    fn b64_val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for &b in input.as_bytes() {
        if b == b'=' || b == b',' || b == b';' {
            break;
        }
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = b64_val(b)?;
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }

    Some(out)
}

/// Extracts comma-separated Base64 NAL units from an SDP `sprop-*` value and wraps each in Annex B (`h26x_fillextradata`).
pub fn h26x_fillextradata(psz: &str) -> Option<Vec<u8>> {
    let end = psz.find(';').unwrap_or(psz.len());
    let slice = &psz[..end];
    let mut gathered = Vec::new();

    for part in slice.split(',') {
        let trimmed = part.trim_start_matches(' ');
        if trimmed.is_empty() {
            continue;
        }
        if let Some(xps) = decode_base64_segment(trimmed) {
            if !xps.is_empty() {
                gathered.extend_from_slice(&ANNEXB_HEADER);
                gathered.extend_from_slice(&xps);
            }
        }
    }

    if gathered.is_empty() {
        None
    } else {
        Some(gathered)
    }
}

/// Prepends an Annex B start code or 4-byte big-endian length prefix (`h26x_wrap_prefix`).
pub fn h26x_wrap_prefix(payload: &[u8], b_annexb: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + payload.len());
    if b_annexb {
        out.extend_from_slice(&ANNEXB_HEADER);
    } else {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    }
    out.extend_from_slice(payload);
    out
}

/// Emits a packetized frame (preceded by pending SDP XPS extradata if present) (`h26x_output`).
pub fn h26x_output(
    sys: &mut RtpH26xSys,
    mut data: Vec<u8>,
    pts: VlcTick,
    _pcr: bool,
    au_end: bool,
    discontinuity: bool,
) {
    if data.is_empty() {
        return;
    }

    if let Some(xps) = sys.xps.take() {
        h26x_output(sys, xps, pts, _pcr, false, false);
    }

    if discontinuity {
        sys.dtsgen.resync();
    }

    sys.dtsgen.add_next_pts(pts);
    let dts = sys.dtsgen.get_dts();

    let mut flags = 0u32;
    if discontinuity {
        flags |= BLOCK_FLAG_DISCONTINUITY;
    }
    if au_end {
        flags |= BLOCK_FLAG_AU_END;
    }

    let mut frame = VlcFrame::new(std::mem::take(&mut data));
    frame.pts = pts;
    frame.dts = dts;
    frame.flags = flags;
    sys.output_frames.push(frame);
}

/// Flushes any accumulated FU fragments as a single NAL unit (`h26x_output_blocks`).
pub fn h26x_output_blocks(sys: &mut RtpH26xSys, b_annexb: bool) {
    if sys.packets.is_empty() {
        return;
    }
    let total_len: usize = sys.packets.iter().map(|p| p.len()).sum();
    let mut gathered = Vec::with_capacity(total_len);
    for pkt in sys.packets.drain(..) {
        gathered.extend_from_slice(&pkt);
    }
    let wrapped = h26x_wrap_prefix(&gathered, b_annexb);
    let pts = sys.pts;
    h26x_output(sys, wrapped, pts, true, false, false);
}

/// Deaggregates an RFC 7798 Aggregation Packet (`AP`, NAL type 48) (`h265_deaggregate_AP`).
///
/// `data` must point immediately after the 2-byte AP PayloadHdr.
pub fn h265_deaggregate_ap(data: &[u8], b_donl: bool, b_annexb: bool) -> Option<Vec<u8>> {
    let mut p = data;
    if b_donl {
        if p.len() < 4 {
            return None;
        }
        // Skip half of 16-bit DONL so each loop iteration skips 1 byte (remaining half DONL or 8-bit DOND).
        p = &p[1..];
    }

    let min_rem = if b_donl { 3 } else { 2 };

    // First pass: compute exact output size.
    let mut total = 0usize;
    {
        let mut scan = p;
        while scan.len() > min_rem {
            if b_donl {
                scan = &scan[1..];
            }
            if scan.len() < 2 {
                break;
            }
            let nalsz = u16::from_be_bytes([scan[0], scan[1]]) as usize;
            if nalsz + 2 > scan.len() {
                break;
            }
            total += nalsz + 4;
            scan = &scan[2 + nalsz..];
        }
    }

    let mut out = Vec::with_capacity(total);
    let mut cur = p;
    while cur.len() > min_rem {
        if b_donl {
            cur = &cur[1..];
        }
        if cur.len() < 2 {
            break;
        }
        let nalsz = u16::from_be_bytes([cur[0], cur[1]]) as usize;
        if nalsz + 2 > cur.len() {
            break;
        }
        if b_annexb {
            out.extend_from_slice(&ANNEXB_HEADER);
        } else {
            out.extend_from_slice(&(nalsz as u32).to_be_bytes());
        }
        out.extend_from_slice(&cur[2..2 + nalsz]);
        cur = &cur[2 + nalsz..];
    }

    Some(out)
}

/// Opens and configures an RTP H.265 payload type from SDP attributes (`rtp_h265_open`).
pub fn rtp_h265_open(desc: &SdpPt) -> VlcResult<H265PtOpaque> {
    if !desc.name.eq_ignore_ascii_case("H265") {
        return Err(VlcError::Unsupported(format!(
            "unsupported RTP payload name: {}",
            desc.name
        )));
    }

    let mut opaque = H265PtOpaque::default();

    if let Ok(don_diff) = vlc_sdp_fmtp_get_u16(desc, "sprop-max-don-diff") {
        opaque.b_donl = don_diff > 0;
    }

    let mut sdpxps = Vec::new();
    for prop in ["sprop-vps", "sprop-sps", "sprop-pps"] {
        if let Some(value) = vlc_sdp_fmtp_get_str(desc, prop) {
            if !value.is_empty() {
                if let Some(xps) = h26x_fillextradata(value) {
                    sdpxps.extend_from_slice(&xps);
                }
            }
        }
    }
    if !sdpxps.is_empty() {
        opaque.sdpxps = Some(sdpxps);
    }

    Ok(opaque)
}

/// Initializes a per-stream RTP H.265 decoder state (`rtp_h265_init`).
pub fn rtp_h265_init(opaque: &H265PtOpaque) -> RtpH26xSys {
    let mut sys = RtpH26xSys::default();
    sys.fmt = EsFormat {
        category: EsCategory::Video,
        codec: VLC_CODEC_HEVC,
        packetized: false,
    };
    sys.xps = opaque.sdpxps.clone();
    if opaque.b_donl {
        sys.flags |= FLAG_DONL;
    }
    sys
}

/// Destroys a per-stream RTP H.265 decoder state (`rtp_h265_destroy`).
pub fn rtp_h265_destroy(sys: &mut RtpH26xSys) {
    sys.clear();
}

/// Releases payload-type opaque state (`rtp_h265_release`).
pub fn rtp_h265_release(mut opaque: H265PtOpaque) {
    opaque.sdpxps = None;
}

/// Decodes a single RTP H.265 packet into Annex B elementary stream frames (`rtp_h265_decode`).
pub fn rtp_h265_decode(sys: &mut RtpH26xSys, block: VlcFrame, info: &RtpPktInfo) {
    let data = &block.data;
    if data.len() < 2 {
        return;
    }

    let nal_type = (data[0] & 0x7E) >> 1;
    let layer_id = ((data[0] & 0x01) << 5) | (data[1] >> 3);
    let temporal_id = data[1] & 0x07;
    let pts = block.pts;
    let b_au_end = info.m;
    let b_donl = (sys.flags & FLAG_DONL) != 0;
    let discontinuity = (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0;

    match nal_type {
        H265_NAL_AP => {
            // End unfinished aggregates before emitting AP NALUs.
            h26x_output_blocks(sys, true);
            if let Some(deagg) = h265_deaggregate_ap(&data[2..], b_donl, true) {
                h26x_output(sys, deagg, pts, true, b_au_end, discontinuity);
            }
        }
        H265_NAL_FU => {
            let min_len = if b_donl { 6 } else { 4 };
            if data.len() < min_len {
                return;
            }
            let start = (data[2] & 0x80) != 0;
            let end = (data[2] & 0x40) != 0;
            let futype = data[2] & 0x3F;
            let payload_offset = if b_donl { 5 } else { 3 };

            if start {
                // End unfinished aggregates before starting a new FU sequence.
                h26x_output_blocks(sys, true);
                let mut frag = Vec::with_capacity(2 + (data.len() - payload_offset));
                frag.push((futype << 1) | (layer_id >> 5));
                frag.push(((layer_id & 0x1F) << 3) | temporal_id);
                frag.extend_from_slice(&data[payload_offset..]);
                sys.pts = pts;
                sys.packets.push(frag);
            } else {
                sys.packets.push(data[payload_offset..].to_vec());
            }

            if end {
                let total_len: usize = sys.packets.iter().map(|p| p.len()).sum();
                let mut gathered = Vec::with_capacity(total_len);
                for pkt in sys.packets.drain(..) {
                    gathered.extend_from_slice(&pkt);
                }
                let wrapped = h26x_wrap_prefix(&gathered, true);
                h26x_output(sys, wrapped, pts, true, b_au_end, discontinuity);
            }
        }
        H265_NAL_PACI => {
            if data.len() < 5 || (data[3] & 0x01) != 0 {
                return;
            }
            let c_type = (data[2] & 0x7F) >> 1;
            let ph_size = (((data[2] & 0x01) as usize) << 7) | ((data[3] >> 4) as usize);
            if ph_size >= data.len() - 4 {
                return;
            }
            // Skip PACI extension and prepend the reconstructed 2-byte NAL payload header.
            let mut inner_data = Vec::with_capacity(2 + (data.len() - (4 + ph_size)));
            inner_data.push((data[0] & 0x81) | (c_type << 1));
            inner_data.push(data[1]);
            inner_data.extend_from_slice(&data[4 + ph_size..]);

            let mut inner_frame = VlcFrame::new(inner_data);
            inner_frame.pts = pts;
            inner_frame.flags = block.flags;
            rtp_h265_decode(sys, inner_frame, info);
        }
        _ => {
            // End unfinished aggregates before emitting single NAL unit.
            h26x_output_blocks(sys, true);

            let nal_bytes = if b_donl {
                if data.len() < 4 {
                    return;
                }
                let mut stripped = Vec::with_capacity(data.len() - 2);
                stripped.extend_from_slice(&data[..2]);
                stripped.extend_from_slice(&data[4..]);
                stripped
            } else {
                data.to_vec()
            };

            let wrapped = h26x_wrap_prefix(&nal_bytes, true);
            h26x_output(sys, wrapped, pts, true, b_au_end, discontinuity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_parses_sdp_fmtp_and_xps() {
        let sdp = SdpPt::new(
            "h265",
            "sprop-max-don-diff=4; sprop-vps=QAEMAf//AWAAAAMAAAMAAAMAAAMAlqwJ; sprop-sps=QgEBAWAAAAMAAAMAAAMAAAMAlqADwIAQ5Za5JLSW; sprop-pps=RAHA8vA8kAA=",
        );
        let opaque = rtp_h265_open(&sdp).expect("H265 SDP open should succeed");
        assert!(opaque.b_donl);
        let xps = opaque.sdpxps.as_ref().expect("XPS extradata expected");
        assert!(xps.starts_with(&ANNEXB_HEADER));

        let mut sys = rtp_h265_init(&opaque);
        assert_eq!(sys.flags, FLAG_DONL);
        assert_eq!(sys.fmt.codec, VLC_CODEC_HEVC);
        assert_eq!(sys.fmt.category, EsCategory::Video);
        rtp_h265_destroy(&mut sys);
        assert!(sys.xps.is_none());
        rtp_h265_release(opaque);
    }

    #[test]
    fn open_rejects_non_h265_payload() {
        let sdp = SdpPt::new("H264", "");
        let err = rtp_h265_open(&sdp).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn decode_single_nal_and_ap_with_and_without_donl() {
        let opaque = rtp_h265_open(&SdpPt::new("H265", "")).unwrap();
        let mut sys = rtp_h265_init(&opaque);

        // Single IDR_W_RADL NAL (type 19 -> byte0 = 19 << 1 = 0x26, tid = 1)
        let mut pkt = VlcFrame::new(vec![0x26, 0x01, 0xAA, 0xBB]);
        pkt.pts = vlc_tick_from_ms(100);
        rtp_h265_decode(&mut sys, pkt, &RtpPktInfo { m: true, seq: 1, timestamp: 9000 });

        let out = sys.drain_output();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].data, vec![0, 0, 0, 1, 0x26, 0x01, 0xAA, 0xBB]);
        assert_eq!(out[0].pts, vlc_tick_from_ms(100));
        assert_ne!(out[0].flags & BLOCK_FLAG_AU_END, 0);

        // Aggregation Packet (type 48 -> byte0 = 48 << 1 = 0x60, tid = 1)
        // Two NALs: [0x40, 0x01, 0x11] (len 3) and [0x42, 0x01, 0x22, 0x33] (len 4)
        let mut ap = VlcFrame::new(vec![
            0x60, 0x01, // AP header
            0x00, 0x03, 0x40, 0x01, 0x11, // NAL 1
            0x00, 0x04, 0x42, 0x01, 0x22, 0x33, // NAL 2
        ]);
        ap.pts = vlc_tick_from_ms(133);
        rtp_h265_decode(&mut sys, ap, &RtpPktInfo { m: false, seq: 2, timestamp: 12000 });

        let out_ap = sys.drain_output();
        assert_eq!(out_ap.len(), 1);
        assert_eq!(
            out_ap[0].data,
            vec![
                0, 0, 0, 1, 0x40, 0x01, 0x11,
                0, 0, 0, 1, 0x42, 0x01, 0x22, 0x33,
            ]
        );

        // AP with DONL enabled
        let mut donl_sys = rtp_h265_init(&H265PtOpaque {
            sdpxps: None,
            b_donl: true,
        });
        let ap_donl = VlcFrame::new(vec![
            0x60, 0x01, // AP header
            0x12, 0x34, // 2-byte DONL
            0x00, 0x02, 0x02, 0x01, // NAL 1
            0x05, // 1-byte DOND
            0x00, 0x02, 0x04, 0x01, // NAL 2
        ]);
        rtp_h265_decode(&mut donl_sys, ap_donl, &RtpPktInfo::default());
        let out_donl = donl_sys.drain_output();
        assert_eq!(out_donl.len(), 1);
        assert_eq!(
            out_donl[0].data,
            vec![0, 0, 0, 1, 0x02, 0x01, 0, 0, 0, 1, 0x04, 0x01]
        );
    }

    #[test]
    fn decode_fu_fragments_and_paci_packet() {
        let mut sys = rtp_h265_init(&H265PtOpaque::default());

        // FU start (type 49 -> 0x62, layerID=1 -> byte0=0x62, byte1=0x09 (layerID_low=1<<3 | tid=1))
        // FU header: S=1, E=0, futype=19 -> 0x80 | 19 = 0x93
        let mut fu1 = VlcFrame::new(vec![0x62, 0x09, 0x93, 0x10, 0x20]);
        fu1.pts = vlc_tick_from_ms(200);
        rtp_h265_decode(&mut sys, fu1, &RtpPktInfo { m: false, seq: 10, timestamp: 18000 });
        assert!(sys.output_frames.is_empty());

        // FU end: S=0, E=1, futype=19 -> 0x40 | 19 = 0x53
        let mut fu2 = VlcFrame::new(vec![0x62, 0x09, 0x53, 0x30, 0x40]);
        fu2.pts = vlc_tick_from_ms(200);
        rtp_h265_decode(&mut sys, fu2, &RtpPktInfo { m: true, seq: 11, timestamp: 18000 });

        let out_fu = sys.drain_output();
        assert_eq!(out_fu.len(), 1);
        // Reconstructed NAL header: (19 << 1) | (1 >> 5) = 0x26, ((1 & 0x1F) << 3) | 1 = 0x09
        assert_eq!(out_fu[0].data, vec![0, 0, 0, 1, 0x26, 0x09, 0x10, 0x20, 0x30, 0x40]);
        assert_ne!(out_fu[0].flags & BLOCK_FLAG_AU_END, 0);

        // PACI (type 50 -> 0x64, tid=1), A=0, cType=1 (0x02), PHSize=1 (byte3=0x10), Y=0
        let mut paci = VlcFrame::new(vec![
            0x64, 0x01, // PACI PayloadHdr
            0x02, 0x10, // cType=1, PHSize=1, Y=0
            0xFF, // 1-byte PHS extension
            0xDE, 0xAD, // inner NAL payload
        ]);
        paci.pts = vlc_tick_from_ms(240);
        rtp_h265_decode(&mut sys, paci, &RtpPktInfo { m: true, seq: 12, timestamp: 21600 });

        let out_paci = sys.drain_output();
        assert_eq!(out_paci.len(), 1);
        assert_eq!(out_paci[0].data, vec![0, 0, 0, 1, 0x02, 0x01, 0xDE, 0xAD]);
    }
}
