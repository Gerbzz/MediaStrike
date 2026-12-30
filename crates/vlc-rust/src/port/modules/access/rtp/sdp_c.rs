//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/sdp.c` (and `sdp.h` types/helpers).
//!
//! Upstream source: `modules/access/rtp/sdp.c`
//! Copyright © 2020 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::{VlcError, VlcResult};

/// Unrecognized address family sentinel matching C `AF_UNSPEC` / `0` in `sdp.c`.
pub const VLC_SDP_AF_UNSPEC: i32 = 0;
/// IPv4 address family marker (`4`) used by `vlc_sdp_conn`.
pub const VLC_SDP_AF_INET: i32 = 4;
/// IPv6 address family marker (`6`) used by `vlc_sdp_conn`.
pub const VLC_SDP_AF_INET6: i32 = 6;
/// Default multicast TTL when omitted in a `c=` line.
pub const VLC_SDP_DEFAULT_TTL: u8 = 255;
/// Default multicast address count when omitted in a `c=` line.
pub const VLC_SDP_DEFAULT_ADDR_COUNT: u16 = 1;
/// Default port count when omitted in an `m=` line.
pub const VLC_SDP_DEFAULT_PORT_COUNT: u32 = 1;

/// SDP attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpAttr {
    /// Attribute name.
    pub name: String,
    /// Attribute value, or `None` if no `:` separator was present.
    pub value: Option<String>,
}

/// SDP connection address (`struct vlc_sdp_conn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpConn {
    /// Address family (`4` for IP4, `6` for IP6, or `0` if unrecognized).
    pub family: i32,
    /// Multicast TTL (defaults to `255`).
    pub ttl: u8,
    /// Multicast address count (defaults to `1`).
    pub addr_count: u16,
    /// Address literal or hostname without `/ttl` or `/count` suffixes.
    pub addr: String,
}

/// SDP media description (`struct vlc_sdp_media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpMedia {
    /// Media type token, e.g. `"audio"` or `"video"`.
    pub media_type: String,
    /// Starting media port number.
    pub port: u32,
    /// Number of consecutive ports (defaults to `1`).
    pub port_count: u32,
    /// Media transport protocol, e.g. `"RTP/AVP"`.
    pub proto: String,
    /// Protocol-specific format parameters.
    pub format: String,
    /// Media-level connection addresses.
    pub conns: Vec<VlcSdpConn>,
    /// Media-level attributes.
    pub attrs: Vec<VlcSdpAttr>,
}

/// SDP session descriptor (`struct vlc_sdp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdp {
    /// Session name (`s=` line).
    pub name: String,
    /// Optional session information (`i=` line).
    pub info: Option<String>,
    /// Optional session-level connection address (`c=` line).
    pub conn: Option<VlcSdpConn>,
    /// Session-level attributes (`a=` lines).
    pub attrs: Vec<VlcSdpAttr>,
    /// Media descriptions (`m=` sections).
    pub media: Vec<VlcSdpMedia>,
}

impl VlcSdp {
    /// Parses an SDP session descriptor from raw bytes (`vlc_sdp_parse`).
    pub fn parse(input: &[u8]) -> VlcResult<Self> {
        vlc_sdp_parse(input)
    }

    /// Parses an SDP session descriptor from a string slice.
    pub fn parse_str(input: &str) -> VlcResult<Self> {
        vlc_sdp_parse_str(input)
    }

    /// Gets the first session attribute with `name` (`vlc_sdp_attr_get`).
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_attr_get(self, name)
    }

    /// Checks whether a session attribute with `name` is present (`vlc_sdp_attr_present`).
    pub fn attr_present(&self, name: &str) -> bool {
        vlc_sdp_attr_present(self, name)
    }

    /// Returns the value of the first session attribute with `name` (`vlc_sdp_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        vlc_sdp_attr_value(self, name)
    }
}

impl VlcSdpMedia {
    /// Gets the first media attribute with `name` (`vlc_sdp_media_attr_get`).
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_media_attr_get(self, name)
    }

    /// Checks whether a media attribute with `name` is present (`vlc_sdp_media_attr_present`).
    pub fn attr_present(&self, name: &str) -> bool {
        vlc_sdp_media_attr_present(self, name)
    }

    /// Returns the value of the first media attribute with `name` (`vlc_sdp_media_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        vlc_sdp_media_attr_value(self, name)
    }

    /// Returns the first effective connection address for this media (`vlc_sdp_media_conn`).
    pub fn conn<'a>(&'a self, session: &'a VlcSdp) -> Option<&'a VlcSdpConn> {
        vlc_sdp_media_conn(self, session)
    }

    /// Returns the effective connection address list for this media, falling back to the
    /// session connection address when media-level connections are absent.
    pub fn conns<'a>(&'a self, session: &'a VlcSdp) -> &'a [VlcSdpConn] {
        vlc_sdp_media_conns(self, session)
    }
}

/// Checks whether `c` is an SDP token character per RFC 4566 §9 (`istokenchar`).
pub const fn vlc_sdp_is_token_char(c: u8) -> bool {
    if c < 0x21 || c > 0x7E {
        return false;
    }
    if matches!(
        c,
        b'"' | b'(' | b')' | b',' | b'/' | b'[' | b'\\' | b']'
    ) {
        return false;
    }
    if c > 0x39 && c < 0x41 {
        return false;
    }
    true
}

/// Returns the leading length of valid RFC 4566 token bytes (`vlc_sdp_token_length`).
pub fn vlc_sdp_token_length(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|&&b| vlc_sdp_is_token_char(b))
        .count()
}

/// Returns `true` if every byte in `bytes` is a valid RFC 4566 token character (`vlc_sdp_is_token`).
pub fn vlc_sdp_is_token(bytes: &[u8]) -> bool {
    vlc_sdp_token_length(bytes) == bytes.len()
}

/// Finds the first attribute matching `name` in `attrs` (`vlc_sdp_attr_first_by_name`).
pub fn vlc_sdp_attr_first_by_name<'a>(
    attrs: &'a [VlcSdpAttr],
    name: &str,
) -> Option<&'a VlcSdpAttr> {
    attrs.iter().find(|a| a.name == name)
}

/// Gets a media attribute by name (`vlc_sdp_media_attr_get`).
pub fn vlc_sdp_media_attr_get<'a>(
    media: &'a VlcSdpMedia,
    name: &str,
) -> Option<&'a VlcSdpAttr> {
    vlc_sdp_attr_first_by_name(&media.attrs, name)
}

/// Checks whether a media attribute is present (`vlc_sdp_media_attr_present`).
pub fn vlc_sdp_media_attr_present(media: &VlcSdpMedia, name: &str) -> bool {
    vlc_sdp_media_attr_get(media, name).is_some()
}

/// Returns a media attribute value, or `None` if missing or value-less (`vlc_sdp_media_attr_value`).
pub fn vlc_sdp_media_attr_value<'a>(media: &'a VlcSdpMedia, name: &str) -> Option<&'a str> {
    vlc_sdp_media_attr_get(media, name).and_then(|a| a.value.as_deref())
}

/// Returns the first effective connection address for `media` (`vlc_sdp_media_conn`).
pub fn vlc_sdp_media_conn<'a>(
    media: &'a VlcSdpMedia,
    session: &'a VlcSdp,
) -> Option<&'a VlcSdpConn> {
    media.conns.first().or(session.conn.as_ref())
}

/// Returns the effective connection address slice for `media`.
pub fn vlc_sdp_media_conns<'a>(
    media: &'a VlcSdpMedia,
    session: &'a VlcSdp,
) -> &'a [VlcSdpConn] {
    if !media.conns.is_empty() {
        &media.conns
    } else {
        session.conn.as_ref().map_or(&[][..], std::slice::from_ref)
    }
}

/// Gets a session attribute by name (`vlc_sdp_attr_get`).
pub fn vlc_sdp_attr_get<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a VlcSdpAttr> {
    vlc_sdp_attr_first_by_name(&sdp.attrs, name)
}

/// Checks whether a session attribute is present (`vlc_sdp_attr_present`).
pub fn vlc_sdp_attr_present(sdp: &VlcSdp, name: &str) -> bool {
    vlc_sdp_attr_get(sdp, name).is_some()
}

/// Returns a session attribute value, or `None` if missing or value-less (`vlc_sdp_attr_value`).
pub fn vlc_sdp_attr_value<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a str> {
    vlc_sdp_attr_get(sdp, name).and_then(|a| a.value.as_deref())
}

fn invalid_sdp(msg: &str) -> VlcError {
    VlcError::InvalidArg(msg.to_owned())
}

fn bytes_to_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn split_once_byte(bytes: &[u8], delim: u8) -> Option<(&[u8], &[u8])> {
    let idx = bytes.iter().position(|&b| b == delim)?;
    Some((&bytes[..idx], &bytes[idx + 1..]))
}

fn parse_decimal_u64_prefix(s: &str) -> Option<(u64, &str)> {
    let digits_len = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 {
        return None;
    }
    let val = s[..digits_len].parse::<u64>().ok()?;
    Some((val, &s[digits_len..]))
}

fn parse_decimal_u32_exact(bytes: &[u8]) -> VlcResult<u32> {
    if bytes.is_empty() || !bytes.iter().all(|b| b.is_ascii_digit()) {
        return Err(invalid_sdp("invalid decimal integer in SDP"));
    }
    let s = std::str::from_utf8(bytes).map_err(|_| invalid_sdp("invalid UTF-8 integer"))?;
    s.parse::<u32>()
        .map_err(|_| invalid_sdp("integer overflow in SDP"))
}

fn parse_conn(line: &[u8]) -> VlcResult<VlcSdpConn> {
    let (net_type, rest) =
        split_once_byte(line, b' ').ok_or_else(|| invalid_sdp("SDP c= missing addrtype"))?;
    let (addr_type, addr_bytes) =
        split_once_byte(rest, b' ').ok_or_else(|| invalid_sdp("SDP c= missing address"))?;

    if addr_bytes.contains(&b' ') {
        return Err(invalid_sdp("SDP c= contains unexpected space in address"));
    }

    let mut conn = VlcSdpConn {
        family: VLC_SDP_AF_UNSPEC,
        ttl: VLC_SDP_DEFAULT_TTL,
        addr_count: VLC_SDP_DEFAULT_ADDR_COUNT,
        addr: bytes_to_string(addr_bytes),
    };

    if line.len() >= 7 && net_type == b"IN" {
        if addr_type == b"IP4" {
            conn.family = VLC_SDP_AF_INET;
            if let Some(slash_pos) = conn.addr.find('/') {
                let rest = &conn.addr[slash_pos + 1..];
                if slash_pos > 0 {
                    if let Some((ttl_val, after_ttl)) = parse_decimal_u64_prefix(rest) {
                        if let Ok(ttl) = u8::try_from(ttl_val) {
                            conn.ttl = ttl;
                            if let Some(count_str) = after_ttl.strip_prefix('/') {
                                if let Some((count_val, _)) = parse_decimal_u64_prefix(count_str) {
                                    if let Ok(count) = u16::try_from(count_val) {
                                        conn.addr_count = count;
                                    }
                                }
                            }
                        }
                    }
                }
                conn.addr.truncate(slash_pos);
            }
        } else if addr_type == b"IP6" {
            conn.family = VLC_SDP_AF_INET6;
            if let Some(slash_pos) = conn.addr.find('/') {
                let rest = &conn.addr[slash_pos + 1..];
                if slash_pos > 0 {
                    if let Some((count_val, _)) = parse_decimal_u64_prefix(rest) {
                        if let Ok(count) = u16::try_from(count_val) {
                            conn.addr_count = count;
                        }
                    }
                }
                conn.addr.truncate(slash_pos);
            }
        }
    }

    Ok(conn)
}

fn parse_attr(line: &[u8]) -> VlcResult<VlcSdpAttr> {
    let namelen = vlc_sdp_token_length(line);
    if namelen < line.len() && line[namelen] != b':' {
        return Err(invalid_sdp("invalid SDP attribute name"));
    }

    let name = bytes_to_string(&line[..namelen]);
    let value = if namelen < line.len() {
        Some(bytes_to_string(&line[namelen + 1..]))
    } else {
        None
    };

    Ok(VlcSdpAttr { name, value })
}

fn parse_media(line: &[u8]) -> VlcResult<VlcSdpMedia> {
    let (media_bytes, rest1) =
        split_once_byte(line, b' ').ok_or_else(|| invalid_sdp("SDP m= missing port"))?;
    let (port_bytes, rest2) =
        split_once_byte(rest1, b' ').ok_or_else(|| invalid_sdp("SDP m= missing proto"))?;

    let (port, port_count) = match split_once_byte(port_bytes, b'/') {
        Some((p_bytes, count_bytes)) => (
            parse_decimal_u32_exact(p_bytes)?,
            parse_decimal_u32_exact(count_bytes)?,
        ),
        None => (
            parse_decimal_u32_exact(port_bytes)?,
            VLC_SDP_DEFAULT_PORT_COUNT,
        ),
    };

    let (proto_bytes, format_bytes) =
        split_once_byte(rest2, b' ').ok_or_else(|| invalid_sdp("SDP m= missing format"))?;

    if format_bytes.is_empty() {
        return Err(invalid_sdp("SDP m= empty format"));
    }
    if media_bytes.is_empty() || !vlc_sdp_is_token(media_bytes) {
        return Err(invalid_sdp("SDP m= invalid media type token"));
    }

    Ok(VlcSdpMedia {
        media_type: bytes_to_string(media_bytes),
        port,
        port_count,
        proto: bytes_to_string(proto_bytes),
        format: bytes_to_string(format_bytes),
        conns: Vec::new(),
        attrs: Vec::new(),
    })
}

struct SdpInput<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> SdpInput<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }

    fn getline(&mut self) -> VlcResult<Option<(u8, &'a [u8])>> {
        if self.cursor >= self.bytes.len() {
            return Ok(None);
        }

        let rem = &self.bytes[self.cursor..];
        let lf = rem
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| invalid_sdp("cannot locate end of SDP line"))?;

        let raw_line = &rem[..lf];
        let end = match raw_line.iter().position(|&b| b == b'\r') {
            Some(cr) => {
                if cr + 1 != lf {
                    return Err(invalid_sdp("CR within an SDP line is not permitted"));
                }
                cr
            }
            None => lf,
        };

        let line = &raw_line[..end];
        if line.len() < 2 || line[1] != b'=' {
            return Err(invalid_sdp("malformed SDP line"));
        }

        let kind = line[0];
        let value = &line[2..];
        self.cursor += lf + 1;
        Ok(Some((kind, value)))
    }
}

/// Parses an SDP session descriptor from a string slice.
pub fn vlc_sdp_parse_str(input: &str) -> VlcResult<VlcSdp> {
    vlc_sdp_parse(input.as_bytes())
}

/// Parses an SDP session descriptor (`vlc_sdp_parse`).
pub fn vlc_sdp_parse(input: &[u8]) -> VlcResult<VlcSdp> {
    if input.contains(&0) {
        return Err(invalid_sdp("nul byte inside the SDP is not permitted"));
    }

    let mut inp = SdpInput::new(input);

    // Version line, must be "0"
    match inp.getline()? {
        Some((b'v', b"0")) => {}
        _ => return Err(invalid_sdp("invalid or missing SDP version line")),
    }

    // Origin line (ignored for now)
    match inp.getline()? {
        Some((b'o', _)) => {}
        _ => return Err(invalid_sdp("missing SDP origin line")),
    }

    // Session name line
    let name = match inp.getline()? {
        Some((b's', line)) => bytes_to_string(line),
        _ => return Err(invalid_sdp("missing SDP session name line")),
    };

    let mut cur = inp.getline()?;

    // Session information line (optional)
    let mut info = None;
    if let Some((b'i', line)) = cur {
        info = Some(bytes_to_string(line));
        cur = inp.getline()?;
    }

    // URL line (optional)
    if let Some((b'u', _)) = cur {
        cur = inp.getline()?;
    }

    // Email lines
    while let Some((b'e', _)) = cur {
        cur = inp.getline()?;
    }

    // Phone number lines
    while let Some((b'p', _)) = cur {
        cur = inp.getline()?;
    }

    // Session connection line (optional)
    let mut conn = None;
    if let Some((b'c', line)) = cur {
        conn = Some(parse_conn(line)?);
        cur = inp.getline()?;
    }

    // Session bandwidth lines
    while let Some((b'b', _)) = cur {
        cur = inp.getline()?;
    }

    // Time descriptions / Session time lines
    while let Some((b't', _)) = cur {
        cur = inp.getline()?;

        // Repeat lines
        while let Some((b'r', _)) = cur {
            cur = inp.getline()?;
        }
    }

    // Time adjustment lines
    while let Some((b'z', _)) = cur {
        cur = inp.getline()?;
    }

    // Session encryption key line (unused in real life)
    if let Some((b'k', _)) = cur {
        cur = inp.getline()?;
    }

    // Session attribute lines
    let mut attrs = Vec::new();
    while let Some((b'a', line)) = cur {
        attrs.push(parse_attr(line)?);
        cur = inp.getline()?;
    }

    // Media descriptions / Media lines
    let mut media = Vec::new();
    while let Some((b'm', line)) = cur {
        let mut m = parse_media(line)?;
        cur = inp.getline()?;

        // Media title line
        if let Some((b'i', _)) = cur {
            cur = inp.getline()?;
        }

        // Media connection lines
        while let Some((b'c', cline)) = cur {
            m.conns.push(parse_conn(cline)?);
            cur = inp.getline()?;
        }

        // Media bandwidth lines
        while let Some((b'b', _)) = cur {
            cur = inp.getline()?;
        }

        // Media encryption key line (unused in real life)
        if let Some((b'k', _)) = cur {
            cur = inp.getline()?;
        }

        // Media attribute lines
        while let Some((b'a', aline)) = cur {
            m.attrs.push(parse_attr(aline)?);
            cur = inp.getline()?;
        }

        media.push(m);
    }

    if cur.is_none() {
        Ok(VlcSdp {
            name,
            info,
            conn,
            attrs,
            media,
        })
    } else {
        Err(invalid_sdp("unexpected SDP line order or unknown line type"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_validation() {
        assert!(vlc_sdp_is_token(b"audio"));
        assert!(vlc_sdp_is_token(b"rtpmap-96_v1.0!#$%&'*+^`{|}~"));
        assert!(!vlc_sdp_is_token(b"bad token"));
        assert!(!vlc_sdp_is_token(b"bad:token"));
        assert!(!vlc_sdp_is_token(b"bad(token)"));
        assert!(!vlc_sdp_is_token(b"bad/token"));
        assert!(!vlc_sdp_is_token(b"bad[token]"));
        assert_eq!(vlc_sdp_token_length(b"rtpmap:96 opus/48000/2"), 6);
        assert!(!vlc_sdp_is_token_char(0x20));
        assert!(!vlc_sdp_is_token_char(0x7F));
        assert!(!vlc_sdp_is_token_char(b'='));
    }

    #[test]
    fn test_parse_full_session_and_media() {
        let sdp_text = concat!(
            "v=0\r\n",
            "o=jdoe 2890844526 2890842807 IN IP4 10.47.16.5\r\n",
            "s=SDP Seminar\r\n",
            "i=A Seminar on the session description protocol\r\n",
            "u=http://www.example.com/seminars/sdp.pdf\r\n",
            "e=j.doe@example.com (Jane Doe)\r\n",
            "p=+1 617 555-6011\r\n",
            "c=IN IP4 224.2.17.12/127/2\r\n",
            "b=AS:128\r\n",
            "t=2873397496 2873404696\r\n",
            "r=7d 1h 0 25h\r\n",
            "z=2882844526 -1h\r\n",
            "k=clear:secret\r\n",
            "a=recvonly\r\n",
            "a=tool:vlc\r\n",
            "m=audio 49170 RTP/AVP 0 96\r\n",
            "i=English Audio\r\n",
            "b=AS:64\r\n",
            "a=rtpmap:96 opus/48000/2\r\n",
            "m=video 51372/2 RTP/AVP 99\r\n",
            "c=IN IP6 ff1e::1/3\r\n",
            "c=ATM NSAP 47.0091.8100\r\n",
            "k=prompt\r\n",
            "a=sendonly\r\n",
            "a=rtpmap:99 H264/90000\r\n",
        );

        let sdp = VlcSdp::parse_str(sdp_text).expect("valid SDP should parse");
        assert_eq!(sdp.name, "SDP Seminar");
        assert_eq!(
            sdp.info.as_deref(),
            Some("A Seminar on the session description protocol")
        );

        let sconn = sdp.conn.as_ref().expect("session conn");
        assert_eq!(sconn.family, VLC_SDP_AF_INET);
        assert_eq!(sconn.addr, "224.2.17.12");
        assert_eq!(sconn.ttl, 127);
        assert_eq!(sconn.addr_count, 2);

        assert!(sdp.attr_present("recvonly"));
        assert_eq!(sdp.attr_value("recvonly"), None);
        assert_eq!(sdp.attr_value("tool"), Some("vlc"));
        assert!(!sdp.attr_present("missing"));

        assert_eq!(sdp.media.len(), 2);

        let audio = &sdp.media[0];
        assert_eq!(audio.media_type, "audio");
        assert_eq!(audio.port, 49170);
        assert_eq!(audio.port_count, 1);
        assert_eq!(audio.proto, "RTP/AVP");
        assert_eq!(audio.format, "0 96");
        assert!(audio.conns.is_empty());
        assert_eq!(audio.conn(&sdp), Some(sconn));
        assert_eq!(audio.conns(&sdp), std::slice::from_ref(sconn));
        assert_eq!(audio.attr_value("rtpmap"), Some("96 opus/48000/2"));

        let video = &sdp.media[1];
        assert_eq!(video.media_type, "video");
        assert_eq!(video.port, 51372);
        assert_eq!(video.port_count, 2);
        assert_eq!(video.conns.len(), 2);
        assert_eq!(video.conns[0].family, VLC_SDP_AF_INET6);
        assert_eq!(video.conns[0].addr, "ff1e::1");
        assert_eq!(video.conns[0].ttl, VLC_SDP_DEFAULT_TTL);
        assert_eq!(video.conns[0].addr_count, 3);
        assert_eq!(video.conns[1].family, VLC_SDP_AF_UNSPEC);
        assert_eq!(video.conns[1].addr, "47.0091.8100");
        assert_eq!(video.conn(&sdp), Some(&video.conns[0]));
        assert!(video.attr_present("sendonly"));
        assert_eq!(video.attr_value("rtpmap"), Some("99 H264/90000"));
    }

    #[test]
    fn test_conn_parsing_variants() {
        let sdp_text = concat!(
            "v=0\n",
            "o=- 0 0 IN IP4 127.0.0.1\n",
            "s=Conn Test\n",
            "c=IN IP4 192.0.2.1\n",
            "m=application 9000 udp wb\n",
            "c=IN IP4 239.0.0.1/32\n",
            "c=IN IP6 2001:db8::1\n",
        );

        let sdp = vlc_sdp_parse_str(sdp_text).expect("LF-only SDP should parse");
        let sc = sdp.conn.as_ref().unwrap();
        assert_eq!(sc.family, VLC_SDP_AF_INET);
        assert_eq!(sc.addr, "192.0.2.1");
        assert_eq!(sc.ttl, 255);
        assert_eq!(sc.addr_count, 1);

        let mc0 = &sdp.media[0].conns[0];
        assert_eq!(mc0.addr, "239.0.0.1");
        assert_eq!(mc0.ttl, 32);
        assert_eq!(mc0.addr_count, 1);

        let mc1 = &sdp.media[0].conns[1];
        assert_eq!(mc1.family, VLC_SDP_AF_INET6);
        assert_eq!(mc1.addr, "2001:db8::1");
        assert_eq!(mc1.ttl, 255);
        assert_eq!(mc1.addr_count, 1);
    }

    #[test]
    fn test_invalid_sdp_rejected() {
        let cases: &[&[u8]] = &[
            b"v=0\0\no=- 0 0 IN IP4 127.0.0.1\ns=x\n",
            b"v=1\no=- 0 0 IN IP4 127.0.0.1\ns=x\n",
            b"v=0\ns=x\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\ry\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nmalformed\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nc=IN IP4 1.2.3.4 extra\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\na=bad name:1\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nm=audio abc RTP/AVP 0\n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nm=audio 5004 RTP/AVP \n",
            b"v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nx=unknown\n",
        ];

        for case in cases {
            assert!(
                vlc_sdp_parse(case).is_err(),
                "expected error for {:?}",
                String::from_utf8_lossy(case)
            );
        }
    }
}
