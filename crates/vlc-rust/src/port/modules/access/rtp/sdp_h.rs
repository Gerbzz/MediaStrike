//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/sdp.h` (Session Description Protocol).
//!
//! Upstream source: `modules/access/rtp/sdp.h` (and companion RFC 4566 parser logic
//! from `modules/access/rtp/sdp.c`).
//! Original copyright: © 2020 Rémi Denis-Courmont, VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later per upstream VLC provenance.

use crate::prelude::*;

/// Address family constant indicating an unrecognized/unspecified SDP address family (`AF_UNSPEC`).
pub const VLC_SDP_AF_UNSPEC: i32 = 0;
/// Address family indicator for SDP `IN IP4` connection addresses.
pub const VLC_SDP_AF_INET: i32 = 4;
/// Address family indicator for SDP `IN IP6` connection addresses.
pub const VLC_SDP_AF_INET6: i32 = 6;

/// SDP attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpAttr {
    /// Attribute name.
    pub name: String,
    /// Attribute value, or `None` if this is a value-less flag attribute.
    pub value: Option<String>,
}

/// SDP connection address (`struct vlc_sdp_conn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpConn {
    /// Address family (`VLC_SDP_AF_INET`, `VLC_SDP_AF_INET6`, or `VLC_SDP_AF_UNSPEC`).
    pub family: i32,
    /// Multicast TTL (defaults to `255`).
    pub ttl: u8,
    /// Multicast address count (defaults to `1`).
    pub addr_count: u16,
    /// Address name, usually an IP literal or hostname.
    pub addr: String,
}

impl Default for VlcSdpConn {
    fn default() -> Self {
        Self {
            family: VLC_SDP_AF_UNSPEC,
            ttl: 255,
            addr_count: 1,
            addr: String::new(),
        }
    }
}

/// SDP media descriptor (`struct vlc_sdp_media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpMedia {
    /// Media type, e.g. `"audio"` or `"video"`.
    pub media_type: String,
    /// Media port number.
    pub port: u32,
    /// Number of ports (usually `1`).
    pub port_count: u32,
    /// Media protocol, e.g. `"RTP/AVP"`.
    pub proto: String,
    /// Protocol-specific format parameters.
    pub format: String,
    /// List of media connection addresses.
    pub conns: Vec<VlcSdpConn>,
    /// List of media attributes.
    pub attrs: Vec<VlcSdpAttr>,
}

impl VlcSdpMedia {
    /// Gets a media attribute by name.
    ///
    /// Does **not** fall back to session attributes; use [`VlcSdp::attr_get`] explicitly
    /// when a session-level fallback is appropriate.
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_media_attr_get(self, name)
    }

    /// Checks whether a media attribute is present.
    pub fn attr_present(&self, name: &str) -> bool {
        vlc_sdp_media_attr_present(self, name)
    }

    /// Returns a media attribute's value, or `None` if absent or value-less.
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        vlc_sdp_media_attr_value(self, name)
    }

    /// Returns the first effective connection address for this media, falling back to
    /// the containing session's connection address when `self.conns` is empty.
    pub fn conn<'a>(&'a self, session: &'a VlcSdp) -> Option<&'a VlcSdpConn> {
        vlc_sdp_media_conn(self, session)
    }

    /// Returns the effective media connection address slice, falling back to the
    /// containing session's connection address when `self.conns` is empty.
    pub fn conns<'a>(&'a self, session: &'a VlcSdp) -> &'a [VlcSdpConn] {
        vlc_sdp_media_conns(self, session)
    }
}

/// SDP session descriptor (`struct vlc_sdp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdp {
    /// Session name (`s=` line).
    pub name: String,
    /// Session description (`i=` line), or `None` if absent.
    pub info: Option<String>,
    /// Session connection address (`c=` line), or `None` if absent.
    pub conn: Option<VlcSdpConn>,
    /// List of session attributes (`a=` lines).
    pub attrs: Vec<VlcSdpAttr>,
    /// List of session media descriptions (`m=` sections).
    pub media: Vec<VlcSdpMedia>,
}

impl VlcSdp {
    /// Parses an SDP session descriptor from a UTF-8 string.
    pub fn parse(sdp: &str) -> VlcResult<Self> {
        vlc_sdp_parse(sdp)
    }

    /// Parses an SDP session descriptor from a raw byte slice.
    pub fn parse_bytes(bytes: &[u8]) -> VlcResult<Self> {
        vlc_sdp_parse_bytes(bytes)
    }

    /// Gets a session attribute by name.
    pub fn attr_get(&self, name: &str) -> Option<&VlcSdpAttr> {
        vlc_sdp_attr_get(self, name)
    }

    /// Checks whether a session attribute is present.
    pub fn attr_present(&self, name: &str) -> bool {
        vlc_sdp_attr_present(self, name)
    }

    /// Returns a session attribute's value, or `None` if absent or value-less.
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        vlc_sdp_attr_value(self, name)
    }
}

/// Finds the first attribute matching `name` in an attribute slice.
pub fn vlc_sdp_attr_first_by_name<'a>(
    attrs: &'a [VlcSdpAttr],
    name: &str,
) -> Option<&'a VlcSdpAttr> {
    attrs.iter().find(|attr| attr.name == name)
}

/// Gets a media attribute by name (without checking session-level attributes).
pub fn vlc_sdp_media_attr_get<'a>(
    media: &'a VlcSdpMedia,
    name: &str,
) -> Option<&'a VlcSdpAttr> {
    vlc_sdp_attr_first_by_name(&media.attrs, name)
}

/// Checks if a media attribute is present.
pub fn vlc_sdp_media_attr_present(media: &VlcSdpMedia, name: &str) -> bool {
    vlc_sdp_media_attr_get(media, name).is_some()
}

/// Returns a media attribute value, or `None` if missing or value-less.
///
/// Use [`vlc_sdp_media_attr_present`] to distinguish between a missing attribute
/// and a present attribute without a value.
pub fn vlc_sdp_media_attr_value<'a>(
    media: &'a VlcSdpMedia,
    name: &str,
) -> Option<&'a str> {
    vlc_sdp_media_attr_get(media, name).and_then(|attr| attr.value.as_deref())
}

/// Returns the first effective connection address for a media descriptor, falling back
/// to `session.conn` when `media.conns` is empty.
pub fn vlc_sdp_media_conn<'a>(
    media: &'a VlcSdpMedia,
    session: &'a VlcSdp,
) -> Option<&'a VlcSdpConn> {
    media.conns.first().or(session.conn.as_ref())
}

/// Returns the effective connection address list for a media descriptor, falling back
/// to `session.conn` when `media.conns` is empty.
pub fn vlc_sdp_media_conns<'a>(
    media: &'a VlcSdpMedia,
    session: &'a VlcSdp,
) -> &'a [VlcSdpConn] {
    if !media.conns.is_empty() {
        &media.conns
    } else if let Some(conn) = session.conn.as_ref() {
        std::slice::from_ref(conn)
    } else {
        &[]
    }
}

/// Gets a session attribute by name.
pub fn vlc_sdp_attr_get<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a VlcSdpAttr> {
    vlc_sdp_attr_first_by_name(&sdp.attrs, name)
}

/// Checks if a session attribute is present.
pub fn vlc_sdp_attr_present(sdp: &VlcSdp, name: &str) -> bool {
    vlc_sdp_attr_get(sdp, name).is_some()
}

/// Returns a session attribute value, or `None` if missing or value-less.
///
/// Use [`vlc_sdp_attr_present`] to distinguish between a missing attribute and
/// a present attribute without a value.
pub fn vlc_sdp_attr_value<'a>(sdp: &'a VlcSdp, name: &str) -> Option<&'a str> {
    vlc_sdp_attr_get(sdp, name).and_then(|attr| attr.value.as_deref())
}

/// Destroys a parsed SDP session descriptor (`vlc_sdp_free`).
pub fn vlc_sdp_free(sdp: VlcSdp) {
    drop(sdp);
}

/// Checks whether `c` is a valid RFC 4566 §9 `token-char`.
fn is_token_char(c: u8) -> bool {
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

fn token_length(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|&&b| is_token_char(b)).count()
}

fn is_token(bytes: &[u8]) -> bool {
    !bytes.is_empty() && token_length(bytes) == bytes.len()
}

fn parse_conn(line: &str) -> VlcResult<VlcSdpConn> {
    let (net_type, rest) = line
        .split_once(' ')
        .ok_or_else(|| VlcError::InvalidArg("SDP connection line missing address type".into()))?;
    let (addr_type, addr_field) = rest
        .split_once(' ')
        .ok_or_else(|| VlcError::InvalidArg("SDP connection line missing address".into()))?;

    if addr_field.contains(' ') {
        return Err(VlcError::InvalidArg(
            "SDP connection line contains extra whitespace".into(),
        ));
    }

    let mut conn = VlcSdpConn {
        family: VLC_SDP_AF_UNSPEC,
        ttl: 255,
        addr_count: 1,
        addr: addr_field.to_string(),
    };

    if net_type == "IN" {
        if addr_type == "IP4" {
            conn.family = VLC_SDP_AF_INET;
            if let Some((base, suffix)) = addr_field.split_once('/') {
                if !base.is_empty() {
                    let mut parts = suffix.split('/');
                    if let Some(ttl_str) = parts.next() {
                        if let Ok(ttl) = ttl_str.parse::<u8>() {
                            conn.ttl = ttl;
                            if let Some(count_str) = parts.next() {
                                if let Ok(count) = count_str.parse::<u16>() {
                                    conn.addr_count = count;
                                }
                            }
                        }
                    }
                    conn.addr = base.to_string();
                }
            }
        } else if addr_type == "IP6" {
            conn.family = VLC_SDP_AF_INET6;
            if let Some((base, suffix)) = addr_field.split_once('/') {
                if !base.is_empty() {
                    if let Ok(count) = suffix.parse::<u16>() {
                        conn.addr_count = count;
                    }
                    conn.addr = base.to_string();
                }
            }
        }
    }

    Ok(conn)
}

fn parse_attr(line: &str) -> VlcResult<VlcSdpAttr> {
    let bytes = line.as_bytes();
    let namelen = token_length(bytes);
    if namelen == 0 || (namelen < bytes.len() && bytes[namelen] != b':') {
        return Err(VlcError::InvalidArg(format!(
            "invalid SDP attribute line: {line}"
        )));
    }

    let name = line[..namelen].to_string();
    let value = if namelen < bytes.len() {
        Some(line[namelen + 1..].to_string())
    } else {
        None
    };

    Ok(VlcSdpAttr { name, value })
}

fn parse_media(line: &str) -> VlcResult<VlcSdpMedia> {
    let (media_type, rest) = line
        .split_once(' ')
        .ok_or_else(|| VlcError::InvalidArg("SDP media line missing port".into()))?;
    if !is_token(media_type.as_bytes()) {
        return Err(VlcError::InvalidArg(format!(
            "invalid SDP media type token: {media_type}"
        )));
    }

    let (port_spec, rest) = rest
        .split_once(' ')
        .ok_or_else(|| VlcError::InvalidArg("SDP media line missing protocol".into()))?;
    let (port, port_count) = match port_spec.split_once('/') {
        Some((p_str, count_str)) => {
            let p = p_str
                .parse::<u32>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid SDP media port: {p_str}")))?;
            let count = count_str.parse::<u32>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid SDP media port count: {count_str}"))
            })?;
            (p, count)
        }
        None => {
            let p = port_spec.parse::<u32>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid SDP media port: {port_spec}"))
            })?;
            (p, 1)
        }
    };

    let (proto, format) = rest
        .split_once(' ')
        .ok_or_else(|| VlcError::InvalidArg("SDP media line missing format".into()))?;
    if proto.is_empty() || format.is_empty() {
        return Err(VlcError::InvalidArg(
            "SDP media line has empty protocol or format".into(),
        ));
    }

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
    data: &'a [u8],
    pos: usize,
}

impl<'a> SdpCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn next_line(&mut self) -> VlcResult<Option<(u8, &'a str)>> {
        if self.pos == self.data.len() {
            return Ok(None);
        }

        let rem = &self.data[self.pos..];
        let lf_idx = rem
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| VlcError::InvalidArg("SDP line missing LF terminator".into()))?;

        let raw_line = &rem[..lf_idx];
        let line_end = match raw_line.iter().position(|&b| b == b'\r') {
            Some(cr_idx) => {
                if cr_idx + 1 != lf_idx {
                    return Err(VlcError::InvalidArg(
                        "unexpected CR within SDP line".into(),
                    ));
                }
                cr_idx
            }
            None => lf_idx,
        };

        let line = &raw_line[..line_end];
        if line.len() < 2 || line[1] != b'=' {
            return Err(VlcError::InvalidArg(
                "SDP line must begin with '<type>='".into(),
            ));
        }

        let payload = std::str::from_utf8(&line[2..])
            .map_err(|_| VlcError::InvalidArg("SDP line is not valid UTF-8".into()))?;
        let line_type = line[0];
        self.pos += lf_idx + 1;
        Ok(Some((line_type, payload)))
    }
}

/// Parses an SDP session descriptor (`vlc_sdp_parse`).
pub fn vlc_sdp_parse(sdp: &str) -> VlcResult<VlcSdp> {
    vlc_sdp_parse_bytes(sdp.as_bytes())
}

/// Parses an SDP session descriptor from a byte slice (`vlc_sdp_parse(str, length)`).
pub fn vlc_sdp_parse_bytes(bytes: &[u8]) -> VlcResult<VlcSdp> {
    if bytes.contains(&0) {
        return Err(VlcError::InvalidArg(
            "NUL byte inside SDP descriptor is not permitted".into(),
        ));
    }

    let mut cursor = SdpCursor::new(bytes);

    // Version line, must be "0".
    match cursor.next_line()? {
        Some((b'v', "0")) => {}
        _ => {
            return Err(VlcError::InvalidArg(
                "SDP must start with v=0 line".into(),
            ));
        }
    }

    // Origin line (validated as present, ignored for now).
    match cursor.next_line()? {
        Some((b'o', _)) => {}
        _ => {
            return Err(VlcError::InvalidArg("SDP missing o= origin line".into()));
        }
    }

    // Session name line.
    let name = match cursor.next_line()? {
        Some((b's', s)) => s.to_string(),
        _ => {
            return Err(VlcError::InvalidArg(
                "SDP missing s= session name line".into(),
            ));
        }
    };

    let mut sdp = VlcSdp {
        name,
        info: None,
        conn: None,
        attrs: Vec::new(),
        media: Vec::new(),
    };

    let mut next = cursor.next_line()?;

    // Session information line (optional).
    if let Some((b'i', info)) = next {
        sdp.info = Some(info.to_string());
        next = cursor.next_line()?;
    }

    // URL line (optional).
    if let Some((b'u', _)) = next {
        next = cursor.next_line()?;
    }

    // Email lines.
    while let Some((b'e', _)) = next {
        next = cursor.next_line()?;
    }

    // Phone number lines.
    while let Some((b'p', _)) = next {
        next = cursor.next_line()?;
    }

    // Session connection line (optional).
    if let Some((b'c', conn_line)) = next {
        sdp.conn = Some(parse_conn(conn_line)?);
        next = cursor.next_line()?;
    }

    // Session bandwidth lines.
    while let Some((b'b', _)) = next {
        next = cursor.next_line()?;
    }

    // Time descriptions / session time lines.
    while let Some((b't', _)) = next {
        next = cursor.next_line()?;
        while let Some((b'r', _)) = next {
            next = cursor.next_line()?;
        }
    }

    // Time adjustment lines.
    while let Some((b'z', _)) = next {
        next = cursor.next_line()?;
    }

    // Session encryption key line (optional).
    if let Some((b'k', _)) = next {
        next = cursor.next_line()?;
    }

    // Session attribute lines.
    while let Some((b'a', attr_line)) = next {
        sdp.attrs.push(parse_attr(attr_line)?);
        next = cursor.next_line()?;
    }

    // Media descriptions.
    while let Some((b'm', media_line)) = next {
        let mut media = parse_media(media_line)?;
        next = cursor.next_line()?;

        // Optional media title line.
        if let Some((b'i', _)) = next {
            next = cursor.next_line()?;
        }

        // Media connection lines.
        while let Some((b'c', conn_line)) = next {
            media.conns.push(parse_conn(conn_line)?);
            next = cursor.next_line()?;
        }

        // Media bandwidth lines.
        while let Some((b'b', _)) = next {
            next = cursor.next_line()?;
        }

        // Media encryption key line (optional).
        if let Some((b'k', _)) = next {
            next = cursor.next_line()?;
        }

        // Media attribute lines.
        while let Some((b'a', attr_line)) = next {
            media.attrs.push(parse_attr(attr_line)?);
            next = cursor.next_line()?;
        }

        sdp.media.push(media);
    }

    if let Some((unexpected, _)) = next {
        return Err(VlcError::InvalidArg(format!(
            "unexpected SDP line type '{}'",
            unexpected as char
        )));
    }

    Ok(sdp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SDP: &str = concat!(
        "v=0\r\n",
        "o=jdoe 2890844526 2890842807 IN IP4 10.47.16.5\r\n",
        "s=SDP Seminar\r\n",
        "i=A Seminar on the session description protocol\r\n",
        "u=http://www.example.com/seminars/sdp.pdf\r\n",
        "e=j.doe@example.com (Jane Doe)\r\n",
        "c=IN IP4 224.2.17.12/127/3\r\n",
        "t=2873397496 2873404696\r\n",
        "a=recvonly\r\n",
        "a=tool:vlc-rust\r\n",
        "m=audio 49170 RTP/AVP 0\r\n",
        "m=video 51372/2 RTP/AVP 99\r\n",
        "c=IN IP6 ff15::101/4\r\n",
        "a=rtpmap:99 h263-1998/90000\r\n",
        "a=sendonly\r\n",
    );

    #[test]
    fn parses_session_and_media_fields() {
        let sdp = vlc_sdp_parse(SAMPLE_SDP).expect("valid SDP should parse");
        assert_eq!(sdp.name, "SDP Seminar");
        assert_eq!(
            sdp.info.as_deref(),
            Some("A Seminar on the session description protocol")
        );

        let sess_conn = sdp.conn.as_ref().expect("session connection present");
        assert_eq!(sess_conn.family, VLC_SDP_AF_INET);
        assert_eq!(sess_conn.addr, "224.2.17.12");
        assert_eq!(sess_conn.ttl, 127);
        assert_eq!(sess_conn.addr_count, 3);

        assert_eq!(sdp.media.len(), 2);
        let audio = &sdp.media[0];
        assert_eq!(audio.media_type, "audio");
        assert_eq!(audio.port, 49170);
        assert_eq!(audio.port_count, 1);
        assert_eq!(audio.proto, "RTP/AVP");
        assert_eq!(audio.format, "0");

        let video = &sdp.media[1];
        assert_eq!(video.media_type, "video");
        assert_eq!(video.port, 51372);
        assert_eq!(video.port_count, 2);
        assert_eq!(video.proto, "RTP/AVP");
        assert_eq!(video.format, "99");
        assert_eq!(video.conns.len(), 1);
        assert_eq!(video.conns[0].family, VLC_SDP_AF_INET6);
        assert_eq!(video.conns[0].addr, "ff15::101");
        assert_eq!(video.conns[0].addr_count, 4);
    }

    #[test]
    fn attribute_lookup_and_conn_fallback_match_header_contract() {
        let sdp = vlc_sdp_parse(SAMPLE_SDP).expect("valid SDP should parse");

        assert!(vlc_sdp_attr_present(&sdp, "recvonly"));
        assert_eq!(vlc_sdp_attr_value(&sdp, "recvonly"), None);
        assert_eq!(vlc_sdp_attr_value(&sdp, "tool"), Some("vlc-rust"));
        assert!(!vlc_sdp_attr_present(&sdp, "missing"));

        let audio = &sdp.media[0];
        let video = &sdp.media[1];

        // Media attribute lookup does not fall back to session attributes.
        assert!(!vlc_sdp_media_attr_present(audio, "recvonly"));
        assert!(vlc_sdp_media_attr_present(video, "sendonly"));
        assert_eq!(vlc_sdp_media_attr_value(video, "sendonly"), None);
        assert_eq!(
            vlc_sdp_media_attr_value(video, "rtpmap"),
            Some("99 h263-1998/90000")
        );

        // Media connection falls back to session connection when media.conns is empty.
        let audio_conn = vlc_sdp_media_conn(audio, &sdp).expect("audio falls back to session conn");
        assert_eq!(audio_conn.addr, "224.2.17.12");
        assert_eq!(vlc_sdp_media_conns(audio, &sdp).len(), 1);

        let video_conn = vlc_sdp_media_conn(video, &sdp).expect("video has its own conn");
        assert_eq!(video_conn.addr, "ff15::101");
    }

    #[test]
    fn rejects_malformed_sdp_inputs() {
        assert!(vlc_sdp_parse_bytes(b"v=0\0\no=- 0 0 IN IP4 127.0.0.1\ns=x\n").is_err());
        assert!(vlc_sdp_parse("v=1\no=- 0 0 IN IP4 127.0.0.1\ns=x\n").is_err());
        assert!(vlc_sdp_parse("v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\ra=foo\n").is_err());
        assert!(vlc_sdp_parse("v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nm=bad/type 1234 RTP/AVP 0\n").is_err());
        assert!(vlc_sdp_parse("v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\na=bad attr:1\n").is_err());
    }

    #[test]
    fn vlc_sdp_free_consumes_parsed_descriptor() {
        let sdp = vlc_sdp_parse("v=0\no=- 1 1 IN IP4 127.0.0.1\ns=Test\n")
            .expect("minimal SDP should parse");
        assert_eq!(sdp.name, "Test");
        assert!(sdp.media.is_empty());
        vlc_sdp_free(sdp);
    }
}
