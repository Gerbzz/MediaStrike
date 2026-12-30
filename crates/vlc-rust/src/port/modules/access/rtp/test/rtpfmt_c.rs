//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/test/rtpfmt.c`.
//!
//! Upstream provenance:
//! - Original C file: `modules/access/rtp/test/rtpfmt.c` (`rtpfmt_test.c`)
//! - Copyright © 2021 Rémi Denis-Courmont (and VLC authors / VideoLAN for SDP/RTP helpers)
//! - Licensed under GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).
//!
//! Self-contained test harness and SDP/RTP payload-type parsing & registration
//! verification ported to safe Rust.

use crate::prelude::*;

/// Upstream VLC module name (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "rtpfmt_test";

/// Maximum number of 7-bit RTP payload types in an RTP session (`0..128`).
pub const RTP_PAYLOAD_TYPE_COUNT: usize = 128;

/// SDP `v=0` attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpAttr {
    pub name: String,
    pub value: Option<String>,
}

/// SDP connection address (`struct vlc_sdp_conn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpConn {
    pub family: i32,
    pub ttl: u8,
    pub addr_count: u16,
    pub addr: String,
}

/// SDP media descriptor (`struct vlc_sdp_media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpMedia {
    pub media_type: String,
    pub port: u32,
    pub port_count: u32,
    pub proto: String,
    pub format: String,
    pub conns: Vec<VlcSdpConn>,
    pub attrs: Vec<VlcSdpAttr>,
}

/// Parsed SDP session descriptor (`struct vlc_sdp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdp {
    pub name: String,
    pub info: Option<String>,
    pub conn: Option<VlcSdpConn>,
    pub attrs: Vec<VlcSdpAttr>,
    pub media: Vec<VlcSdpMedia>,
}

/// RTP payload type mapping extracted from SDP (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSdpPt {
    pub media_type: String,
    pub name: String,
    pub clock_rate: u32,
    pub channel_count: u8,
    pub parameters: Option<String>,
    pub defined: bool,
}

/// RTP packet header metadata passed to payload decoders (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcRtpPktInfo {
    pub m: bool,
}

/// RTP payload type callbacks (`struct vlc_rtp_pt_operations`).
#[derive(Copy, Clone, Default)]
pub struct VlcRtpPtOperations {
    pub release: Option<fn(&mut VlcRtpPt)>,
    pub init: Option<fn(&mut VlcRtpPt)>,
    pub destroy: Option<fn(&mut VlcRtpPt)>,
    pub decode: Option<fn(&mut VlcRtpPt, VlcFrame, &VlcRtpPktInfo)>,
}

/// Owner callbacks for an RTP payload type (`struct vlc_rtp_pt_owner_operations`).
#[derive(Copy, Clone, Default)]
pub struct VlcRtpPtOwnerOperations {
    pub request_es: Option<fn(&VlcRtpPt, EsCategory, VlcFourcc)>,
    pub request_mux: Option<fn(&VlcRtpPt, &str)>,
}

/// Owner context embedded in [`VlcRtpPt`] (`struct vlc_rtp_pt_owner`).
#[derive(Copy, Clone, Default)]
pub struct VlcRtpPtOwner {
    pub ops: Option<&'static VlcRtpPtOwnerOperations>,
}

/// Registered RTP payload type instance (`struct vlc_rtp_pt`).
#[derive(Clone)]
pub struct VlcRtpPt {
    pub ops: &'static VlcRtpPtOperations,
    pub owner: VlcRtpPtOwner,
    pub frequency: u32,
    pub number: u8,
    pub channel_count: u8,
}

/// Dummy/test payload operations (`static const struct vlc_rtp_pt_operations ops`).
pub static TEST_PT_OPS: VlcRtpPtOperations = VlcRtpPtOperations {
    release: None,
    init: None,
    destroy: None,
    decode: None,
};

/// Dummy/test payload owner (`static const struct vlc_rtp_pt_owner owner`).
pub static TEST_PT_OWNER: VlcRtpPtOwner = VlcRtpPtOwner { ops: None };

/// 128-bit payload type expectation bitmask (`uint8_t ptmask[16]`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PtMask {
    pub bytes: [u8; 16],
}

impl PtMask {
    /// Creates an empty payload type bitmask.
    pub const fn new() -> Self {
        Self { bytes: [0; 16] }
    }

    /// Verifies that no unexpected payload types remain pending, then sets the
    /// expected payload type bits (`EXPECT_PTS(...)` macro in `rtpfmt.c`).
    pub fn expect_pts(&mut self, nums: &[u8]) -> VlcResult<()> {
        if self.bytes.iter().any(|&b| b != 0) {
            return Err(VlcError::Generic(
                "ptmask was not cleared before EXPECT_PTS".to_string(),
            ));
        }
        for &num in nums {
            if usize::from(num) >= RTP_PAYLOAD_TYPE_COUNT {
                return Err(VlcError::InvalidArg(format!(
                    "expected payload type out of range: {num}"
                )));
            }
            self.bytes[usize::from(num) / 8] |= 1u8 << (usize::from(num) % 8);
        }
        Ok(())
    }

    /// Checks whether all expected payload type bits have been consumed.
    pub fn is_empty(&self) -> bool {
        self.bytes.iter().all(|&b| b == 0)
    }

    /// Consumes a single payload type bit, returning an error if it was not expected.
    pub fn consume(&mut self, num: u8) -> VlcResult<()> {
        if usize::from(num) >= RTP_PAYLOAD_TYPE_COUNT {
            return Err(VlcError::InvalidArg(format!(
                "payload type {num} >= {RTP_PAYLOAD_TYPE_COUNT}"
            )));
        }
        let idx = usize::from(num) / 8;
        let bit = 1u8 << (usize::from(num) % 8);
        if (self.bytes[idx] & bit) == 0 {
            return Err(VlcError::Generic(format!(
                "unexpected payload type {num} registered"
            )));
        }
        self.bytes[idx] &= !bit;
        Ok(())
    }
}

/// Test stub corresponding to `vlc_rtp_pt_instantiate()` in `test/rtpfmt.c`.
pub fn vlc_rtp_pt_instantiate(pt: &mut VlcRtpPt, _desc: &VlcSdpPt) -> VlcResult<()> {
    pt.ops = &TEST_PT_OPS;
    Ok(())
}

/// Releases a payload type (`vlc_rtp_pt_release()`).
pub fn vlc_rtp_pt_release(mut pt: VlcRtpPt) {
    if let Some(release) = pt.ops.release {
        release(&mut pt);
    }
}

/// Test stub corresponding to `rtp_add_type()` in `test/rtpfmt.c`.
pub fn rtp_add_type(ptmask: &mut PtMask, pt: VlcRtpPt) -> VlcResult<()> {
    ptmask.consume(pt.number)?;
    vlc_rtp_pt_release(pt);
    Ok(())
}

/// Checks whether a byte is an SDP token character per RFC 4566 §9.
fn is_sdp_token_char(c: u8) -> bool {
    if !(0x21..=0x7E).contains(&c) {
        return false;
    }
    if b"\"(),/[]\\".contains(&c) {
        return false;
    }
    if (0x3A..=0x40).contains(&c) {
        return false;
    }
    true
}

fn sdp_token_length(s: &str) -> usize {
    s.bytes().take_while(|&b| is_sdp_token_char(b)).count()
}

fn sdp_is_token(s: &str) -> bool {
    !s.is_empty() && sdp_token_length(s) == s.len()
}

fn parse_sdp_conn(line: &str) -> VlcResult<VlcSdpConn> {
    let mut parts = line.split(' ');
    let net_type = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing SDP net type".into()))?;
    let addr_type = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing SDP addr type".into()))?;
    let raw_addr = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing SDP address".into()))?;
    if parts.next().is_some() {
        return Err(VlcError::InvalidArg("unexpected space in SDP connection".into()));
    }

    let mut conn = VlcSdpConn {
        family: 0,
        ttl: 255,
        addr_count: 1,
        addr: raw_addr.to_string(),
    };

    if net_type == "IN" && addr_type == "IP4" {
        conn.family = 4;
        let mut segs = raw_addr.split('/');
        if let Some(host) = segs.next() {
            conn.addr = host.to_string();
        }
        if let Some(ttl_str) = segs.next() {
            if let Ok(ttl) = ttl_str.parse::<u8>() {
                conn.ttl = ttl;
            }
        }
        if let Some(cnt_str) = segs.next() {
            if let Ok(cnt) = cnt_str.parse::<u16>() {
                conn.addr_count = cnt;
            }
        }
    } else if net_type == "IN" && addr_type == "IP6" {
        conn.family = 6;
        let mut segs = raw_addr.split('/');
        if let Some(host) = segs.next() {
            conn.addr = host.to_string();
        }
        if let Some(cnt_str) = segs.next() {
            if let Ok(cnt) = cnt_str.parse::<u16>() {
                conn.addr_count = cnt;
            }
        }
    }

    Ok(conn)
}

fn parse_sdp_attr(line: &str) -> VlcResult<VlcSdpAttr> {
    let namelen = sdp_token_length(line);
    if namelen < line.len() && line.as_bytes()[namelen] != b':' {
        return Err(VlcError::InvalidArg(format!("invalid SDP attribute: {line}")));
    }
    let name = line[..namelen].to_string();
    let value = if namelen < line.len() {
        Some(line[namelen + 1..].to_string())
    } else {
        None
    };
    Ok(VlcSdpAttr { name, value })
}

fn parse_sdp_media(line: &str) -> VlcResult<VlcSdpMedia> {
    let mut parts = line.splitn(4, ' ');
    let media_type = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing media type".into()))?;
    let port_field = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing media port".into()))?;
    let proto = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing media proto".into()))?;
    let format = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing media format".into()))?;

    if format.is_empty() || !sdp_is_token(media_type) {
        return Err(VlcError::InvalidArg(format!("invalid SDP media line: {line}")));
    }

    let (port, port_count) = match port_field.split_once('/') {
        Some((p, c)) => (
            p.parse::<u32>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid media port: {port_field}")))?,
            c.parse::<u32>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid media port count: {port_field}")))?,
        ),
        None => (
            port_field
                .parse::<u32>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid media port: {port_field}")))?,
            1,
        ),
    };

    Ok(VlcSdpMedia {
        media_type: media_type.to_string(),
        port,
        port_count,
        proto: proto.to_string(),
        format: format.to_string(),
        conns: Vec::new(),
        attrs: Vec::new(),
    })
}

struct SdpCursor<'a> {
    rest: &'a str,
}

impl<'a> SdpCursor<'a> {
    fn next_line(&mut self) -> VlcResult<Option<(char, &'a str)>> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let lf = self
            .rest
            .find('\n')
            .ok_or_else(|| VlcError::InvalidArg("SDP line missing LF".into()))?;
        let raw = &self.rest[..lf];
        let line = match raw.find('\r') {
            Some(cr) if cr + 1 == raw.len() => &raw[..cr],
            Some(_) => {
                return Err(VlcError::InvalidArg("CR inside SDP line".into()));
            }
            None => raw,
        };
        let bytes = line.as_bytes();
        if bytes.len() < 2 || bytes[1] != b'=' {
            return Err(VlcError::InvalidArg(format!("malformed SDP line: {line}")));
        }
        self.rest = &self.rest[lf + 1..];
        Ok(Some((bytes[0] as char, &line[2..])))
    }
}

/// Parses an SDP descriptor (`vlc_sdp_parse()`).
pub fn vlc_sdp_parse(sdp_text: &str) -> VlcResult<VlcSdp> {
    if sdp_text.as_bytes().contains(&0) {
        return Err(VlcError::InvalidArg("NUL byte in SDP".into()));
    }
    let mut cursor = SdpCursor { rest: sdp_text };

    match cursor.next_line()? {
        Some(('v', "0")) => {}
        _ => return Err(VlcError::InvalidArg("missing or invalid SDP version".into())),
    }
    match cursor.next_line()? {
        Some(('o', _)) => {}
        _ => return Err(VlcError::InvalidArg("missing SDP origin".into())),
    }
    let name = match cursor.next_line()? {
        Some(('s', val)) => val.to_string(),
        _ => return Err(VlcError::InvalidArg("missing SDP session name".into())),
    };

    let mut sdp = VlcSdp {
        name,
        info: None,
        conn: None,
        attrs: Vec::new(),
        media: Vec::new(),
    };

    let mut cur = cursor.next_line()?;
    if let Some(('i', val)) = cur {
        sdp.info = Some(val.to_string());
        cur = cursor.next_line()?;
    }
    if matches!(cur, Some(('u', _))) {
        cur = cursor.next_line()?;
    }
    while matches!(cur, Some(('e', _))) {
        cur = cursor.next_line()?;
    }
    while matches!(cur, Some(('p', _))) {
        cur = cursor.next_line()?;
    }
    if let Some(('c', val)) = cur {
        sdp.conn = Some(parse_sdp_conn(val)?);
        cur = cursor.next_line()?;
    }
    while matches!(cur, Some(('b', _))) {
        cur = cursor.next_line()?;
    }
    while matches!(cur, Some(('t', _))) {
        cur = cursor.next_line()?;
        while matches!(cur, Some(('r', _))) {
            cur = cursor.next_line()?;
        }
    }
    while matches!(cur, Some(('z', _))) {
        cur = cursor.next_line()?;
    }
    if matches!(cur, Some(('k', _))) {
        cur = cursor.next_line()?;
    }
    while let Some(('a', val)) = cur {
        sdp.attrs.push(parse_sdp_attr(val)?);
        cur = cursor.next_line()?;
    }

    while let Some(('m', val)) = cur {
        let mut media = parse_sdp_media(val)?;
        cur = cursor.next_line()?;
        if matches!(cur, Some(('i', _))) {
            cur = cursor.next_line()?;
        }
        while let Some(('c', val)) = cur {
            media.conns.push(parse_sdp_conn(val)?);
            cur = cursor.next_line()?;
        }
        while matches!(cur, Some(('b', _))) {
            cur = cursor.next_line()?;
        }
        if matches!(cur, Some(('k', _))) {
            cur = cursor.next_line()?;
        }
        while let Some(('a', val)) = cur {
            media.attrs.push(parse_sdp_attr(val)?);
            cur = cursor.next_line()?;
        }
        sdp.media.push(media);
    }

    if cur.is_some() {
        return Err(VlcError::InvalidArg("unexpected trailing SDP lines".into()));
    }
    Ok(sdp)
}

struct SdpPtDefault {
    number: u8,
    subtype: &'static str,
    channel_count: u8,
    clock_rate: u32,
}

const AUDIO_DEFAULTS: &[SdpPtDefault] = &[
    SdpPtDefault { number: 0, subtype: "PCMU", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 3, subtype: "GSM", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 4, subtype: "G723", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 5, subtype: "DIV4", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 6, subtype: "DIV4", channel_count: 1, clock_rate: 16000 },
    SdpPtDefault { number: 7, subtype: "LPC", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 8, subtype: "PCMA", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 9, subtype: "G722", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 10, subtype: "L16", channel_count: 2, clock_rate: 44100 },
    SdpPtDefault { number: 11, subtype: "L16", channel_count: 1, clock_rate: 44100 },
    SdpPtDefault { number: 12, subtype: "QCELP", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 13, subtype: "CN", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 14, subtype: "MPA", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 15, subtype: "G728", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 16, subtype: "DIV4", channel_count: 1, clock_rate: 11025 },
    SdpPtDefault { number: 17, subtype: "DIV4", channel_count: 1, clock_rate: 22050 },
    SdpPtDefault { number: 18, subtype: "G729", channel_count: 1, clock_rate: 8000 },
    SdpPtDefault { number: 33, subtype: "MP2T", channel_count: 0, clock_rate: 90000 },
];

const VIDEO_DEFAULTS: &[SdpPtDefault] = &[
    SdpPtDefault { number: 25, subtype: "CelB", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 26, subtype: "JPEG", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 28, subtype: "nv", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 31, subtype: "H261", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 32, subtype: "MPV", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 33, subtype: "MP2T", channel_count: 0, clock_rate: 90000 },
    SdpPtDefault { number: 34, subtype: "H263", channel_count: 0, clock_rate: 90000 },
];

fn set_default_types(types: &mut [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT], media: &VlcSdpMedia) {
    let defs: &[SdpPtDefault] = match media.media_type.as_str() {
        "audio" => AUDIO_DEFAULTS,
        "video" => VIDEO_DEFAULTS,
        _ => &[],
    };
    for def in defs {
        let pt = &mut types[usize::from(def.number)];
        pt.media_type = media.media_type.clone();
        pt.name = def.subtype.to_string();
        pt.clock_rate = def.clock_rate;
        pt.channel_count = def.channel_count;
        pt.defined = true;
    }
}

fn parse_rtpmap_value(value: &str) -> Option<(u8, String, u32, u8)> {
    let s = value.trim_start();
    let num_end = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if num_end == 0 {
        return None;
    }
    let number = s[..num_end].parse::<u32>().ok()?;
    if number >= RTP_PAYLOAD_TYPE_COUNT as u32 {
        return None;
    }
    let rest = s[num_end..].trim_start();
    let (name_raw, after_name) = rest.split_once('/')?;
    if name_raw.is_empty() || name_raw.len() > 15 {
        return None;
    }
    let (freq_raw, channels) = match after_name.split_once('/') {
        Some((f, ch)) => {
            let freq_digits = f.bytes().take_while(|b| b.is_ascii_digit()).count();
            let ch_digits = ch.bytes().take_while(|b| b.is_ascii_digit()).count();
            if freq_digits == 0 || ch_digits == 0 {
                return None;
            }
            let freq = f[..freq_digits].parse::<u32>().ok()?;
            let ch_val = ch[..ch_digits].parse::<u8>().ok()?;
            (freq, ch_val)
        }
        None => {
            let freq_digits = after_name.bytes().take_while(|b| b.is_ascii_digit()).count();
            if freq_digits == 0 {
                return None;
            }
            let freq = after_name[..freq_digits].parse::<u32>().ok()?;
            (freq, 0)
        }
    };
    Some((number as u8, name_raw.to_string(), freq_raw, channels))
}

fn parse_fmtp_value(value: &str) -> Option<(u8, String)> {
    let s = value.trim_start();
    let num_end = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if num_end == 0 {
        return None;
    }
    let number = s[..num_end].parse::<u32>().ok()?;
    if number >= RTP_PAYLOAD_TYPE_COUNT as u32 {
        return None;
    }
    let params = s[num_end..].trim_start();
    Some((number as u8, params.to_string()))
}

fn rtp_pt_create(desc: &VlcSdpPt, owner: &VlcRtpPtOwner) -> VlcResult<VlcRtpPt> {
    if desc.clock_rate == 0 {
        return Err(VlcError::InvalidArg("RTP payload clock rate is zero".into()));
    }
    let mut pt = VlcRtpPt {
        ops: &TEST_PT_OPS,
        owner: *owner,
        frequency: desc.clock_rate,
        number: 0,
        channel_count: desc.channel_count,
    };
    vlc_rtp_pt_instantiate(&mut pt, desc)?;
    Ok(pt)
}

/// Registers all payload types declared in an SDP media (`vlc_rtp_add_media_types()`).
///
/// Returns `Ok(errors)` where `errors` is the count of payload types whose
/// instantiation failed (e.g. `clock_rate == 0`), or `Err(VlcError::InvalidArg)`
/// if the media format list contains non-numeric garbage.
pub fn vlc_rtp_add_media_types(
    ptmask: &mut PtMask,
    media: &VlcSdpMedia,
    owner: &VlcRtpPtOwner,
) -> VlcResult<usize> {
    let mut types: [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT] =
        std::array::from_fn(|_| VlcSdpPt::default());
    set_default_types(&mut types, media);

    for attr in &media.attrs {
        let Some(ref val) = attr.value else {
            continue;
        };
        if attr.name == "rtpmap" {
            if let Some((number, name, freq, channels)) = parse_rtpmap_value(val) {
                let slot = &mut types[usize::from(number)];
                slot.media_type = media.media_type.clone();
                slot.name = name;
                slot.clock_rate = freq;
                slot.channel_count = channels;
                slot.defined = true;
            }
        } else if attr.name == "fmtp" {
            if let Some((number, params)) = parse_fmtp_value(val) {
                types[usize::from(number)].parameters = Some(params);
            }
        }
    }

    let mut rest = media.format.as_str();
    let mut errors = 0usize;

    loop {
        let trimmed = rest.trim_start_matches(' ');
        let digit_len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digit_len == 0 {
            if !trimmed.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "invalid payload type token in media format: {trimmed}"
                )));
            }
            break;
        }
        let number = trimmed[..digit_len].parse::<usize>().unwrap_or(usize::MAX);
        rest = trimmed[digit_len..].trim_start_matches(' ');

        if number >= RTP_PAYLOAD_TYPE_COUNT {
            continue;
        }

        let slot = &mut types[number];
        if !slot.defined {
            continue;
        }

        match rtp_pt_create(slot, owner) {
            Ok(mut pt) => {
                pt.number = number as u8;
                rtp_add_type(ptmask, pt)?;
            }
            Err(_) => {
                errors += 1;
            }
        }
        slot.defined = false;
    }

    Ok(errors)
}

/// Canonical SDP fixture from `modules/access/rtp/test/rtpfmt.c`.
pub const SDP_TEST_TEXT: &str = concat!(
    "v=0\r\n",
    "o=- 1 1 IN IP4 192.0.2.1\r\n",
    "s=Title here\r\n",
    "t=0 0\r\n",
    "m=audio 5004 RTP/AVP 0 3 8 12 14 33 96 97\r\n",
    "a=rtpmap:96 L16/44100/6\r\n",
    "a=rtpmap:97 L16/44100\r\n",
    "m=video 5006 RTP/AVP 32 33 98\r\n",
    "a=rtpmap:98 H264/90000\r\n",
    "a=fmtp:98 profile-level-id=42A01E; packetization-mode=1\r\n",
    "m=text 5008 RTP/AVP 127\r\n",
    "a=rtpmap:127 t140/1000\r\n",
    "m=naughty 5010 RTP/AVP 64 64 foobar 128 255\r\n",
    "a=rtpmap:64 invalid/0/0\r\n",
    "m=evil 5010 RTP/AVP 42 128 255\r\n",
    "a=rtpmap:128 overflow/90000\r\n",
    "m=undead 5012 RTP/AVP 96\r\n",
    "a=rtpmap\r\n",
    "a=fmtp\r\n",
    "a=recvonly\r\n",
    "a=rtpmap:96 t140/1000\r\n",
);

/// Executes the `main()` verification sequence from `modules/access/rtp/test/rtpfmt.c`.
pub fn run_rtpfmt_test() -> VlcResult<()> {
    let sdp = vlc_sdp_parse(SDP_TEST_TEXT)?;
    let mut ptmask = PtMask::new();

    if sdp.media.len() != 6 {
        return Err(VlcError::Generic(format!(
            "expected 6 SDP media blocks, got {}",
            sdp.media.len()
        )));
    }

    // audio
    ptmask.expect_pts(&[0, 3, 8, 12, 14, 33, 96, 97])?;
    let val = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[0], &TEST_PT_OWNER)?;
    if val != 0 {
        return Err(VlcError::Generic(format!("audio errors: {val}")));
    }

    // video
    ptmask.expect_pts(&[32, 33, 98])?;
    let val = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[1], &TEST_PT_OWNER)?;
    if val != 0 {
        return Err(VlcError::Generic(format!("video errors: {val}")));
    }

    // text
    ptmask.expect_pts(&[127])?;
    let val = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[2], &TEST_PT_OWNER)?;
    if val != 0 {
        return Err(VlcError::Generic(format!("text errors: {val}")));
    }

    // naughty: 64 has clock_rate=0 (duplicate 64 ignored), "foobar" triggers InvalidArg
    ptmask.expect_pts(&[])?;
    let naughty_res = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[3], &TEST_PT_OWNER);
    if !matches!(naughty_res, Err(VlcError::InvalidArg(_))) {
        return Err(VlcError::Generic(format!(
            "expected InvalidArg for naughty media, got {naughty_res:?}"
        )));
    }

    // evil: 42 undefined for "evil", 128 and 255 >= 128
    ptmask.expect_pts(&[])?;
    let evil_val = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[4], &TEST_PT_OWNER)?;
    if evil_val != 0 {
        return Err(VlcError::Generic(format!("evil errors: {evil_val}")));
    }

    // undead: attributes without a value must be skipped, not dereferenced
    ptmask.expect_pts(&[96])?;
    let val = vlc_rtp_add_media_types(&mut ptmask, &sdp.media[5], &TEST_PT_OWNER)?;
    if val != 0 {
        return Err(VlcError::Generic(format!("undead errors: {val}")));
    }

    ptmask.expect_pts(&[])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_rtpfmt_main_passes() {
        assert_eq!(VLC_MODULE_NAME, "rtpfmt_test");
        run_rtpfmt_test().expect("upstream rtpfmt test scenario should succeed");
    }

    #[test]
    fn ptmask_detects_missing_and_unexpected_payload_types() {
        let mut mask = PtMask::new();
        mask.expect_pts(&[0, 96, 127]).unwrap();
        assert!(!mask.is_empty());

        mask.consume(0).unwrap();
        // Consuming an already-consumed or unexpected PT must fail.
        assert!(mask.consume(0).is_err());
        assert!(mask.consume(42).is_err());
        // Cannot set new expectations while bits remain unconsumed.
        assert!(mask.expect_pts(&[]).is_err());

        mask.consume(96).unwrap();
        mask.consume(127).unwrap();
        assert!(mask.is_empty());
        mask.expect_pts(&[]).unwrap();
    }

    #[test]
    fn valueless_attributes_and_overflow_pt_are_safely_ignored() {
        let sdp = vlc_sdp_parse(SDP_TEST_TEXT).unwrap();
        let undead = &sdp.media[5];
        assert_eq!(undead.media_type, "undead");
        assert_eq!(undead.attrs[0], VlcSdpAttr { name: "rtpmap".into(), value: None });
        assert_eq!(undead.attrs[1], VlcSdpAttr { name: "fmtp".into(), value: None });
        assert_eq!(undead.attrs[2], VlcSdpAttr { name: "recvonly".into(), value: None });
        assert_eq!(
            undead.attrs[3],
            VlcSdpAttr {
                name: "rtpmap".into(),
                value: Some("96 t140/1000".into()),
            }
        );

        let mut mask = PtMask::new();
        mask.expect_pts(&[96]).unwrap();
        assert_eq!(
            vlc_rtp_add_media_types(&mut mask, undead, &TEST_PT_OWNER),
            Ok(0)
        );
        assert!(mask.is_empty());
    }

    #[test]
    fn naughty_media_rejects_zero_clock_rate_and_garbage_format() {
        let sdp_str = concat!(
            "v=0\r\n",
            "o=- 1 1 IN IP4 192.0.2.1\r\n",
            "s=Zero\r\n",
            "t=0 0\r\n",
            "m=custom 5000 RTP/AVP 64 64\r\n",
            "a=rtpmap:64 invalid/0/0\r\n",
        );
        let sdp = vlc_sdp_parse(sdp_str).unwrap();
        let mut mask = PtMask::new();
        // Duplicate 64 is deduplicated after the first 64 fails with clock_rate == 0.
        assert_eq!(
            vlc_rtp_add_media_types(&mut mask, &sdp.media[0], &TEST_PT_OWNER),
            Ok(1)
        );
        assert!(mask.is_empty());
    }
}
