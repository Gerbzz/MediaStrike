//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/test/sdp.c`.
//!
//! Upstream provenance:
//! - Source: `modules/access/rtp/test/sdp.c` (and `modules/access/rtp/sdp.h` / `sdp.c` contracts)
//! - Copyright © 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Unspecified address family (`AF_UNSPEC` fallback).
pub const AF_UNSPEC: i32 = 0;

/// IPv4 address family marker used by `VlcSdpConn::family`.
pub const SDP_FAMILY_IPV4: i32 = 4;

/// IPv6 address family marker used by `VlcSdpConn::family`.
pub const SDP_FAMILY_IPV6: i32 = 6;

/// SDP attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdpAttr {
    /// Attribute name.
    pub name: String,
    /// Optional attribute value (`None` for valueless flags such as `a=recvonly`).
    pub value: Option<String>,
}

/// SDP connection address (`struct vlc_sdp_conn`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdpConn {
    /// Address family (`4` for IPv4, `6` for IPv6, or `0` if unrecognized).
    pub family: i32,
    /// Multicast TTL (defaults to `255`).
    pub ttl: u8,
    /// Multicast address count (defaults to `1`).
    pub addr_count: u16,
    /// Address name, usually an IP literal.
    pub addr: String,
}

/// SDP media description (`struct vlc_sdp_media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdpMedia {
    /// Media type, e.g. `"audio"`, `"video"`, or `"text"`.
    pub media_type: String,
    /// Media base port number.
    pub port: u32,
    /// Number of consecutive ports (defaults to `1`).
    pub port_count: u32,
    /// Media transport protocol, e.g. `"RTP/AVP"`.
    pub proto: String,
    /// Protocol-specific format parameters.
    pub format: String,
    /// Media-level connection addresses (`c=` lines).
    pub conns: Vec<VlcSdpConn>,
    /// Media-level attributes (`a=` lines).
    pub attrs: Vec<VlcSdpAttr>,
}

impl VlcSdpMedia {
    /// Gets the first media attribute matching `name` (`vlc_sdp_media_attr_get`).
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_attr_first_by_name(&self.attrs, name)
    }

    /// Checks whether a media attribute with `name` is present (`vlc_sdp_media_attr_present`).
    pub fn attr_present(&self, name: &str) -> bool {
        self.attr_get(name).is_some()
    }

    /// Returns the value of the first media attribute matching `name` (`vlc_sdp_media_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        self.attr_get(name).and_then(|a| a.value.as_deref())
    }

    /// Returns the effective connection address list for this media (`vlc_sdp_media_conn`),
    /// falling back to the session connection if the media defines none.
    pub fn conn<'a>(&'a self, session: &'a VlcSdp) -> &'a [VlcSdpConn] {
        if !self.conns.is_empty() {
            &self.conns
        } else {
            session.conn.as_slice()
        }
    }
}

/// Parsed SDP session descriptor (`struct vlc_sdp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdp {
    /// Session name (`s=` line).
    pub name: String,
    /// Optional session description (`i=` line).
    pub info: Option<String>,
    /// Optional session-level connection address (`c=` line).
    pub conn: Option<VlcSdpConn>,
    /// Session-level attributes (`a=` lines).
    pub attrs: Vec<VlcSdpAttr>,
    /// Media descriptions (`m=` sections).
    pub media: Vec<VlcSdpMedia>,
}

impl VlcSdp {
    /// Gets the first session attribute matching `name` (`vlc_sdp_attr_get`).
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_attr_first_by_name(&self.attrs, name)
    }

    /// Checks whether a session attribute with `name` is present (`vlc_sdp_attr_present`).
    pub fn attr_present(&self, name: &str) -> bool {
        self.attr_get(name).is_some()
    }

    /// Returns the value of the first session attribute matching `name` (`vlc_sdp_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        self.attr_get(name).and_then(|a| a.value.as_deref())
    }

    /// Returns the connection addresses for `media`, falling back to `self.conn`.
    pub fn media_conn<'a>(&'a self, media: &'a VlcSdpMedia) -> &'a [VlcSdpConn] {
        media.conn(self)
    }
}

/// Finds the first attribute in `attrs` with `name` (`vlc_sdp_attr_first_by_name`).
pub fn vlc_sdp_attr_first_by_name<'a>(attrs: &'a [VlcSdpAttr], name: &str) -> Option<&'a VlcSdpAttr> {
    attrs.iter().find(|a| a.name == name)
}

/// Gets a session attribute by name (`vlc_sdp_attr_get`).
pub fn vlc_sdp_attr_get<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a VlcSdpAttr> {
    sdp.attr_get(name)
}

/// Checks if a session attribute is present (`vlc_sdp_attr_present`).
pub fn vlc_sdp_attr_present(sdp: &VlcSdp, name: &str) -> bool {
    sdp.attr_present(name)
}

/// Returns a session attribute value (`vlc_sdp_attr_value`).
pub fn vlc_sdp_attr_value<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a str> {
    sdp.attr_value(name)
}

/// Gets a media attribute by name (`vlc_sdp_media_attr_get`).
pub fn vlc_sdp_media_attr_get<'a>(media: &'a VlcSdpMedia, name: &str) -> Option<&'a VlcSdpAttr> {
    media.attr_get(name)
}

/// Checks if a media attribute is present (`vlc_sdp_media_attr_present`).
pub fn vlc_sdp_media_attr_present(media: &VlcSdpMedia, name: &str) -> bool {
    media.attr_present(name)
}

/// Returns a media attribute value (`vlc_sdp_media_attr_value`).
pub fn vlc_sdp_media_attr_value<'a>(media: &'a VlcSdpMedia, name: &str) -> Option<&'a str> {
    media.attr_value(name)
}

/// Returns the media connection address slice (`vlc_sdp_media_conn`).
pub fn vlc_sdp_media_conn<'a>(media: &'a VlcSdpMedia, session: &'a VlcSdp) -> &'a [VlcSdpConn] {
    media.conn(session)
}

/// RFC 4566 §9 `token-char` predicate (`istokenchar`).
pub fn is_token_char(c: u8) -> bool {
    if !(0x21..=0x7E).contains(&c) {
        return false;
    }
    if matches!(c, b'"' | b'(' | b')' | b',' | b'/' | b'[' | b'\\' | b']') {
        return false;
    }
    if (0x3A..=0x40).contains(&c) {
        return false;
    }
    true
}

fn sdp_token_length(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|&&b| is_token_char(b)).count()
}

fn sdp_is_token(bytes: &[u8]) -> bool {
    sdp_token_length(bytes) == bytes.len()
}

fn parse_c_uint_prefix(bytes: &[u8]) -> Option<(u64, &[u8])> {
    let digits_len = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 {
        return None;
    }
    let mut val: u64 = 0;
    for &b in &bytes[..digits_len] {
        val = val.wrapping_mul(10).wrapping_add(u64::from(b - b'0'));
    }
    Some((val, &bytes[digits_len..]))
}

fn sdp_conn_parse(line: &[u8]) -> VlcResult<VlcSdpConn> {
    let Some(sp1) = line.iter().position(|&b| b == b' ') else {
        return Err(VlcError::InvalidArg("missing address type in c=".into()));
    };
    let net_type = &line[..sp1];
    let after_net = &line[sp1 + 1..];

    let Some(sp2) = after_net.iter().position(|&b| b == b' ') else {
        return Err(VlcError::InvalidArg("missing address in c=".into()));
    };
    let addr_type = &after_net[..sp2];
    let addr_raw = &after_net[sp2 + 1..];

    if addr_raw.contains(&b' ') {
        return Err(VlcError::InvalidArg("unexpected space in c= address".into()));
    }

    let mut family = AF_UNSPEC;
    let mut ttl: u8 = 255;
    let mut addr_count: u16 = 1;
    let mut addr_slice = addr_raw;

    if line.len() >= 7 && net_type == b"IN" {
        if addr_type == b"IP4" {
            family = SDP_FAMILY_IPV4;
            if addr_raw.starts_with(b"/") {
                // Matches C sscanf("%*[^/]%tn/%hhu/%hu"): first conversion fails,
                // leaving offset at 0 and ttl/addr_count at defaults.
                addr_slice = b"";
            } else if let Some(slash) = addr_raw.iter().position(|&b| b == b'/') {
                addr_slice = &addr_raw[..slash];
                let tail = &addr_raw[slash + 1..];
                if let Some((parsed_ttl, rem)) = parse_c_uint_prefix(tail) {
                    ttl = parsed_ttl as u8;
                    if let Some(after_slash) = rem.strip_prefix(b"/") {
                        if let Some((parsed_cnt, _)) = parse_c_uint_prefix(after_slash) {
                            addr_count = parsed_cnt as u16;
                        }
                    }
                }
            }
        } else if addr_type == b"IP6" {
            family = SDP_FAMILY_IPV6;
            if addr_raw.starts_with(b"/") {
                addr_slice = b"";
            } else if let Some(slash) = addr_raw.iter().position(|&b| b == b'/') {
                addr_slice = &addr_raw[..slash];
                let tail = &addr_raw[slash + 1..];
                if let Some((parsed_cnt, _)) = parse_c_uint_prefix(tail) {
                    addr_count = parsed_cnt as u16;
                }
            }
        }
    }

    Ok(VlcSdpConn {
        family,
        ttl,
        addr_count,
        addr: String::from_utf8_lossy(addr_slice).into_owned(),
    })
}

fn sdp_attr_parse(line: &[u8]) -> VlcResult<VlcSdpAttr> {
    let namelen = sdp_token_length(line);
    if namelen < line.len() && line[namelen] != b':' {
        return Err(VlcError::InvalidArg("invalid attribute syntax".into()));
    }
    let name = String::from_utf8_lossy(&line[..namelen]).into_owned();
    let value = if namelen < line.len() {
        Some(String::from_utf8_lossy(&line[namelen + 1..]).into_owned())
    } else {
        None
    };
    Ok(VlcSdpAttr { name, value })
}

fn sdp_media_parse(line: &[u8]) -> VlcResult<VlcSdpMedia> {
    let Some(sp1) = line.iter().position(|&b| b == b' ') else {
        return Err(VlcError::InvalidArg("missing port in m=".into()));
    };
    let media_type = &line[..sp1];
    let after_type = &line[sp1 + 1..];

    let Some(sp2) = after_type.iter().position(|&b| b == b' ') else {
        return Err(VlcError::InvalidArg("missing proto in m=".into()));
    };
    let port_spec = &after_type[..sp2];
    let after_port = &after_type[sp2 + 1..];

    let (port, port_count) = match port_spec.iter().position(|&b| b == b'/') {
        Some(slash) => {
            let p_str = std::str::from_utf8(&port_spec[..slash])
                .map_err(|_| VlcError::InvalidArg("non-UTF8 media port".into()))?;
            let c_str = std::str::from_utf8(&port_spec[slash + 1..])
                .map_err(|_| VlcError::InvalidArg("non-UTF8 media port count".into()))?;
            if !p_str.bytes().all(|b| b.is_ascii_digit()) || p_str.is_empty() {
                return Err(VlcError::InvalidArg("invalid media port".into()));
            }
            if !c_str.bytes().all(|b| b.is_ascii_digit()) || c_str.is_empty() {
                return Err(VlcError::InvalidArg("invalid media port count".into()));
            }
            let p: u32 = p_str
                .parse()
                .map_err(|_| VlcError::InvalidArg("media port overflow".into()))?;
            let c: u32 = c_str
                .parse()
                .map_err(|_| VlcError::InvalidArg("media port count overflow".into()))?;
            (p, c)
        }
        None => {
            let p_str = std::str::from_utf8(port_spec)
                .map_err(|_| VlcError::InvalidArg("non-UTF8 media port".into()))?;
            if !p_str.bytes().all(|b| b.is_ascii_digit()) || p_str.is_empty() {
                return Err(VlcError::InvalidArg("invalid media port".into()));
            }
            let p: u32 = p_str
                .parse()
                .map_err(|_| VlcError::InvalidArg("media port overflow".into()))?;
            (p, 1)
        }
    };

    let Some(sp3) = after_port.iter().position(|&b| b == b' ') else {
        return Err(VlcError::InvalidArg("missing format in m=".into()));
    };
    let proto = &after_port[..sp3];
    let format = &after_port[sp3 + 1..];

    if format.is_empty() {
        return Err(VlcError::InvalidArg("empty format in m=".into()));
    }
    if !sdp_is_token(media_type) {
        return Err(VlcError::InvalidArg("invalid media type token".into()));
    }

    Ok(VlcSdpMedia {
        media_type: String::from_utf8_lossy(media_type).into_owned(),
        port,
        port_count,
        proto: String::from_utf8_lossy(proto).into_owned(),
        format: String::from_utf8_lossy(format).into_owned(),
        conns: Vec::new(),
        attrs: Vec::new(),
    })
}

struct SdpInput<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SdpInput<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn getline(&mut self) -> VlcResult<Option<(u8, &'a [u8])>> {
        if self.pos == self.data.len() {
            return Ok(None);
        }

        let rem = &self.data[self.pos..];
        let Some(lf_rel) = rem.iter().position(|&b| b == b'\n') else {
            return Err(VlcError::InvalidArg("unterminated SDP line".into()));
        };

        let line_end_rel = match rem[..lf_rel].iter().position(|&b| b == b'\r') {
            Some(cr_rel) => {
                if cr_rel + 1 != lf_rel {
                    return Err(VlcError::InvalidArg("CR within SDP line".into()));
                }
                cr_rel
            }
            None => lf_rel,
        };

        let line = &rem[..line_end_rel];
        if line.len() < 2 || line[1] != b'=' {
            return Err(VlcError::InvalidArg("malformed SDP type=value line".into()));
        }

        let line_type = line[0];
        let payload = &line[2..];
        self.pos += lf_rel + 1;

        Ok(Some((line_type, payload)))
    }
}

/// Parses an SDP session descriptor (`vlc_sdp_parse`).
pub fn vlc_sdp_parse(input: &[u8]) -> VlcResult<VlcSdp> {
    if input.contains(&0) {
        return Err(VlcError::InvalidArg("NUL byte inside SDP".into()));
    }

    let mut reader = SdpInput::new(input);

    // Version line, must be "0".
    match reader.getline()? {
        Some((b'v', b"0")) => {}
        _ => return Err(VlcError::InvalidArg("missing or invalid v=0 line".into())),
    }

    // Origin line (ignored for now).
    match reader.getline()? {
        Some((b'o', _)) => {}
        _ => return Err(VlcError::InvalidArg("missing o= line".into())),
    }

    // Session name line.
    let name = match reader.getline()? {
        Some((b's', payload)) => String::from_utf8_lossy(payload).into_owned(),
        _ => return Err(VlcError::InvalidArg("missing s= line".into())),
    };

    let mut cur = reader.getline()?;

    // Session information line (optional).
    let info = if let Some((b'i', payload)) = cur {
        let info = String::from_utf8_lossy(payload).into_owned();
        cur = reader.getline()?;
        Some(info)
    } else {
        None
    };

    // URL line (optional).
    if matches!(cur, Some((b'u', _))) {
        cur = reader.getline()?;
    }

    // Email lines.
    while matches!(cur, Some((b'e', _))) {
        cur = reader.getline()?;
    }

    // Phone number lines.
    while matches!(cur, Some((b'p', _))) {
        cur = reader.getline()?;
    }

    // Session connection line (optional).
    let conn = if let Some((b'c', payload)) = cur {
        let parsed = sdp_conn_parse(payload)?;
        cur = reader.getline()?;
        Some(parsed)
    } else {
        None
    };

    // Session bandwidth lines.
    while matches!(cur, Some((b'b', _))) {
        cur = reader.getline()?;
    }

    // Time descriptions / Session time lines.
    while matches!(cur, Some((b't', _))) {
        cur = reader.getline()?;
        while matches!(cur, Some((b'r', _))) {
            cur = reader.getline()?;
        }
    }

    // Time adjustment lines.
    while matches!(cur, Some((b'z', _))) {
        cur = reader.getline()?;
    }

    // Session encryption key line (optional).
    if matches!(cur, Some((b'k', _))) {
        cur = reader.getline()?;
    }

    // Session attribute lines.
    let mut attrs = Vec::new();
    while let Some((b'a', payload)) = cur {
        attrs.push(sdp_attr_parse(payload)?);
        cur = reader.getline()?;
    }

    // Media descriptions.
    let mut media = Vec::new();
    while let Some((b'm', payload)) = cur {
        let mut m = sdp_media_parse(payload)?;
        cur = reader.getline()?;

        // Media title line.
        if matches!(cur, Some((b'i', _))) {
            cur = reader.getline()?;
        }

        // Media connection lines.
        while let Some((b'c', c_payload)) = cur {
            m.conns.push(sdp_conn_parse(c_payload)?);
            cur = reader.getline()?;
        }

        // Media bandwidth lines.
        while matches!(cur, Some((b'b', _))) {
            cur = reader.getline()?;
        }

        // Media encryption key line.
        if matches!(cur, Some((b'k', _))) {
            cur = reader.getline()?;
        }

        // Media attribute lines.
        while let Some((b'a', a_payload)) = cur {
            m.attrs.push(sdp_attr_parse(a_payload)?);
            cur = reader.getline()?;
        }

        media.push(m);
    }

    if cur.is_some() {
        return Err(VlcError::InvalidArg("unexpected trailing SDP line".into()));
    }

    Ok(VlcSdp {
        name,
        info,
        conn,
        attrs,
        media,
    })
}

/// Exercises all truncated prefixes of `bytes` without panicking, then asserts the
/// full `bytes` slice parses successfully (`test_sdp_valid` from `test/sdp.c`).
pub fn test_sdp_valid(bytes: &[u8]) {
    for len in 0..bytes.len() {
        let _ = vlc_sdp_parse(&bytes[..len]);
    }
    let parsed = vlc_sdp_parse(bytes);
    assert!(parsed.is_ok(), "expected valid SDP, got: {parsed:?}");
}

/// Exercises all prefixes `0..=base.len()` and asserts the full `base` slice fails
/// to parse (`test_sdp_invalid` from `test/sdp.c`).
pub fn test_sdp_invalid(base: &[u8]) {
    let mut ok = false;
    for i in 0..=base.len() {
        ok = vlc_sdp_parse(&base[..i]).is_ok();
    }
    assert!(!ok, "expected invalid SDP to fail at full length");
}

/// Sample full SDP used in `main()` of `modules/access/rtp/test/sdp.c`.
pub const EXAMPLE_SDP: &[u8] = concat!(
    "v=0\r\n",
    "o=- 1 1 IN IP4 192.0.2.1\r\n",
    "s=Title here\r\n",
    "i=Description here\r\n",
    "u=https://www.example.com/\r\n",
    "e=postmaster@example.com (Postmaster)\r\n",
    "p=+1 800-555-0100\r\n",
    "c=IN IP4 239.255.0.1/127\r\n",
    "b=AS:100\r\n",
    "t=3155673600 3155673600\r\n",
    "r=604800 3600 0 86400\r\n",
    "k=prompt\r\n",
    "a=recvonly\r\n",
    "m=text 5004 RTP/AVP 96\r\n",
    "i=Media title here\r\n",
    "c=IN IP4 239.255.0.2/127\r\n",
    "c=IN IP6 ff03::1/2\r\n",
    "b=AS:100\r\n",
    "k=prompt\r\n",
    "a=rtpmap:96 t140/1000\r\n",
)
.as_bytes();

/// Connection address starting with `/` test fixture from `modules/access/rtp/test/sdp.c`.
pub const SLASH_ADDR_SDP: &[u8] = concat!(
    "v=0\r\n",
    "o=- 0 0 x y z\r\n",
    "s=\r\n",
    "c=IN IP4 /127\r\n",
    "t=0 0\r\n",
    "m=text 5004 RTP/AVP 96\r\n",
    "c=IN IP6 /2\r\n",
)
.as_bytes();

/// Minimal LF-delimited SDP test fixture from `modules/access/rtp/test/sdp.c`.
pub const SMALLEST_SDP: &[u8] = b"v=0\no=- 0 0 x y z\ns=\nt=0 0\n";

/// Malformed SDP test cases from `bad[]` in `modules/access/rtp/test/sdp.c`.
pub const BAD_SDPS: &[&[u8]] = &[
    b"\r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=\r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=text \r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=text 0 \r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=text 0/1 \r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=video x udp mpeg\r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nm=video 0 udp \r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nc=IN\r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nc=IN IP4\r\n",
    b"v=0\r\no=- 1 1 x y z\r\ns=-\r\nc=IN IP4 example.com x\r\n",
];

/// Runs the complete `main()` verification suite from `modules/access/rtp/test/sdp.c`.
pub fn run_sdp_test_suite() {
    test_sdp_valid(EXAMPLE_SDP);

    let sdp = vlc_sdp_parse(EXAMPLE_SDP).expect("EXAMPLE_SDP should parse");
    assert!(vlc_sdp_attr_present(&sdp, "recvonly"));
    assert!(!vlc_sdp_attr_present(&sdp, "sendrecv"));
    assert_eq!(vlc_sdp_attr_value(&sdp, "recvonly"), None);

    assert_eq!(sdp.media.len(), 1);
    let m = &sdp.media[0];
    assert_eq!(m.media_type, "text");
    assert_eq!(m.port, 5004);
    assert_eq!(m.port_count, 1);
    assert_eq!(m.proto, "RTP/AVP");
    assert_eq!(m.format, "96");
    assert!(vlc_sdp_media_attr_present(m, "rtpmap"));
    assert_eq!(vlc_sdp_media_attr_value(m, "rtpmap"), Some("96 t140/1000"));

    let conns = vlc_sdp_media_conn(m, &sdp);
    assert_eq!(conns.len(), 2);
    assert_eq!(conns[0].family, 4);
    assert_eq!(conns[0].addr, "239.255.0.2");
    assert_eq!(conns[0].ttl, 127);
    assert_eq!(conns[0].addr_count, 1);

    assert_eq!(conns[1].family, 6);
    assert_eq!(conns[1].addr, "ff03::1");
    assert_eq!(conns[1].ttl, 255);
    assert_eq!(conns[1].addr_count, 2);

    test_sdp_valid(SLASH_ADDR_SDP);

    let slash_sdp = vlc_sdp_parse(SLASH_ADDR_SDP).expect("SLASH_ADDR_SDP should parse");
    let sess_conn = slash_sdp.conn.as_ref().expect("session conn expected");
    assert_eq!(sess_conn.family, 4);
    assert_eq!(sess_conn.addr, "");
    assert_eq!(sess_conn.ttl, 255);
    assert_eq!(sess_conn.addr_count, 1);

    assert_eq!(slash_sdp.media.len(), 1);
    let media_conns = vlc_sdp_media_conn(&slash_sdp.media[0], &slash_sdp);
    assert_eq!(media_conns.len(), 1);
    assert_eq!(media_conns[0].family, 6);
    assert_eq!(media_conns[0].addr, "");
    assert_eq!(media_conns[0].addr_count, 1);

    let mut smallest = SMALLEST_SDP.to_vec();
    test_sdp_valid(&smallest);

    smallest[10] = 0;
    test_sdp_invalid(&smallest);
    smallest[10] = b'\r';
    test_sdp_invalid(&smallest);

    for bad in BAD_SDPS {
        test_sdp_invalid(bad);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_example_sdp_and_attributes() {
        test_sdp_valid(EXAMPLE_SDP);
        let sdp = vlc_sdp_parse(EXAMPLE_SDP).expect("example SDP must parse");
        assert_eq!(sdp.name, "Title here");
        assert_eq!(sdp.info.as_deref(), Some("Description here"));
        assert!(vlc_sdp_attr_present(&sdp, "recvonly"));
        assert!(!vlc_sdp_attr_present(&sdp, "sendrecv"));
        assert_eq!(vlc_sdp_attr_value(&sdp, "recvonly"), None);

        let m = &sdp.media[0];
        assert_eq!(m.media_type, "text");
        assert_eq!(m.port, 5004);
        assert_eq!(m.port_count, 1);
        assert_eq!(m.proto, "RTP/AVP");
        assert_eq!(m.format, "96");
        assert_eq!(vlc_sdp_media_attr_value(m, "rtpmap"), Some("96 t140/1000"));

        let conns = vlc_sdp_media_conn(m, &sdp);
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[0].family, 4);
        assert_eq!(conns[0].addr, "239.255.0.2");
        assert_eq!(conns[0].ttl, 127);
        assert_eq!(conns[0].addr_count, 1);
        assert_eq!(conns[1].family, 6);
        assert_eq!(conns[1].addr, "ff03::1");
        assert_eq!(conns[1].ttl, 255);
        assert_eq!(conns[1].addr_count, 2);
    }

    #[test]
    fn test_slash_connection_address() {
        test_sdp_valid(SLASH_ADDR_SDP);
        let sdp = vlc_sdp_parse(SLASH_ADDR_SDP).expect("slashaddr SDP must parse");
        let c = sdp.conn.as_ref().expect("session connection expected");
        assert_eq!(c.family, 4);
        assert_eq!(c.addr, "");
        assert_eq!(c.ttl, 255);
        assert_eq!(c.addr_count, 1);

        let mc = vlc_sdp_media_conn(&sdp.media[0], &sdp);
        assert_eq!(mc[0].family, 6);
        assert_eq!(mc[0].addr, "");
        assert_eq!(mc[0].addr_count, 1);
    }

    #[test]
    fn test_smallest_and_invalid_cases() {
        let mut smallest = SMALLEST_SDP.to_vec();
        test_sdp_valid(&smallest);

        smallest[10] = 0;
        test_sdp_invalid(&smallest);
        smallest[10] = b'\r';
        test_sdp_invalid(&smallest);

        for bad in BAD_SDPS {
            test_sdp_invalid(bad);
        }
    }

    #[test]
    fn test_full_upstream_suite_and_multicast_count() {
        run_sdp_test_suite();

        let multi = b"v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Multicast\r\nc=IN IP4 239.0.0.1/16/4\r\nt=0 0\r\nm=audio 5004/2 RTP/AVP 0\r\n";
        let sdp = vlc_sdp_parse(multi).expect("multicast SDP must parse");
        let conn = sdp.conn.as_ref().expect("session conn expected");
        assert_eq!(conn.addr, "239.0.0.1");
        assert_eq!(conn.ttl, 16);
        assert_eq!(conn.addr_count, 4);
        // Media without own c= falls back to session conn.
        let fallback = vlc_sdp_media_conn(&sdp.media[0], &sdp);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].addr, "239.0.0.1");
        assert_eq!(sdp.media[0].port, 5004);
        assert_eq!(sdp.media[0].port_count, 2);
    }
}
