//! Pure-Rust port of `videolan/vlc` header `modules/stream_out/sdp_helper.h`
//! (SDP session-level header generation interface, `vlc_memstream` buffer, and
//! `vlc_sdp_Start` helper contract).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/sdp_helper.h`
//! - Copyright (C) 2002-2008 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt::{self, Write as _};
use std::net::{IpAddr, SocketAddr};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Maximum formatted SDP connection address length (`MAXSDPADDRESS`).
pub const MAX_SDP_ADDRESS: usize = 47;

/// Maximum accepted configuration prefix length (`cfglen < 128` in `vlc_sdp_Start`).
pub const MAX_CFG_PREF_LEN: usize = 127;

/// Seconds between the NTP epoch (1900-01-01) and the Unix epoch (1970-01-01).
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 2_208_988_800;

/// Fallback SDP session name (`s=`) when `<cfgpref>name` is unset or empty.
pub const SDP_DEFAULT_NAME: &str = "Unnamed";

/// Default `a=tool:` identifier emitted by [`vlc_sdp_Start`].
pub const SDP_DEFAULT_TOOL: &str = "VLC media player";

/// Safe pure-Rust equivalent of `struct vlc_memstream` forward-declared in `sdp_helper.h`.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct vlc_memstream {
    buffer: Vec<u8>,
    opened: bool,
    closed: bool,
}

/// Rust-idiomatic alias for [`vlc_memstream`].
pub type VlcMemstream = vlc_memstream;

impl vlc_memstream {
    /// Creates a new unopened memory stream.
    pub const fn new() -> Self {
        Self {
            buffer: Vec::new(),
            opened: false,
            closed: false,
        }
    }

    /// Initializes/opens the memory stream for writing (`vlc_memstream_open`).
    pub fn open(&mut self) {
        self.buffer.clear();
        self.opened = true;
        self.closed = false;
    }

    /// Returns `true` if the stream is currently open and not yet closed.
    pub const fn is_open(&self) -> bool {
        self.opened && !self.closed
    }

    /// Appends raw bytes to the stream (`vlc_memstream_write`).
    pub fn write_bytes(&mut self, data: &[u8]) -> VlcResult<()> {
        if !self.is_open() {
            return Err(VlcError::InvalidArg("vlc_memstream is not open".to_string()));
        }
        self.buffer.extend_from_slice(data);
        Ok(())
    }

    /// Appends a UTF-8 string slice to the stream (`vlc_memstream_puts`).
    pub fn puts(&mut self, s: &str) -> VlcResult<()> {
        self.write_bytes(s.as_bytes())
    }

    /// Closes the memory stream (`vlc_memstream_close`).
    pub fn close(&mut self) -> VlcResult<()> {
        if !self.opened {
            return Err(VlcError::InvalidArg("vlc_memstream was never opened".to_string()));
        }
        self.closed = true;
        Ok(())
    }

    /// Clears the accumulated buffer and resets stream state.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.opened = false;
        self.closed = false;
    }

    /// Returns the accumulated bytes in the stream.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Returns the accumulated stream contents as a UTF-8 `&str`.
    pub fn as_str(&self) -> VlcResult<&str> {
        std::str::from_utf8(&self.buffer)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in vlc_memstream: {e}")))
    }

    /// Consumes the stream and returns its accumulated UTF-8 `String`.
    pub fn into_string(self) -> VlcResult<String> {
        String::from_utf8(self.buffer)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in vlc_memstream: {e}")))
    }
}

impl fmt::Write for vlc_memstream {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.puts(s).map_err(|_| fmt::Error)
    }
}

/// Checks whether `s` is safe for inclusion in an SDP line (`IsSDPString`).
///
/// Rejects strings containing CR (`'\r'`) or LF (`'\n'`).
pub fn is_sdp_string(s: &str) -> bool {
    !s.contains('\r') && !s.contains('\n')
}

/// Checks whether raw bytes represent valid UTF-8 without CR/LF (`IsSDPString`).
pub fn is_sdp_bytes(bytes: &[u8]) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(s) => is_sdp_string(s),
        Err(_) => false,
    }
}

/// Returns the current wall-clock time as an NTP timestamp in seconds (`vlc_ntp_time`).
pub fn vlc_ntp_time() -> u64 {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    unix_secs.saturating_add(NTP_UNIX_EPOCH_OFFSET)
}

/// Formats an IP address as an RFC 4566 SDP connection-data field (`AddressToSDP`).
///
/// IPv4 multicast addresses include the legacy `/255` TTL suffix to match upstream VLC.
pub fn ip_to_sdp(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_multicast() {
                format!("IN IP4 {v4}/255")
            } else {
                format!("IN IP4 {v4}")
            }
        }
        IpAddr::V6(v6) => {
            // `Ipv6Addr` omits interface scope IDs (`%...`), matching upstream's scope stripping.
            format!("IN IP6 {v6}")
        }
    }
}

/// Formats a [`SocketAddr`] as an RFC 4566 SDP connection-data field (`AddressToSDP`).
pub fn address_to_sdp(addr: &SocketAddr) -> String {
    ip_to_sdp(addr.ip())
}

fn ip_version_char(ip: IpAddr) -> char {
    match ip {
        IpAddr::V4(_) => '4',
        IpAddr::V6(_) => '6',
    }
}

fn get_non_empty_var<'a>(obj: &'a VlcMeta, cfgpref: &str, suffix: &str) -> Option<&'a str> {
    let key = format!("{cfgpref}{suffix}");
    obj.get(&key).filter(|v| !v.is_empty())
}

/// Writes the RFC 4566 SDP session-level header into `stream` (`vlc_sdp_Start`).
///
/// Reads `<cfgpref>name`, `<cfgpref>description`, and `<cfgpref>cat` from `obj`,
/// formats `o=`, `s=`, optional `i=`, `c=`, `t=0 0`, standard `a=` attributes,
/// optional `a=source-filter:` from `src`, and optional `a=cat:`/`a=x-plgroup:`.
#[allow(non_snake_case)]
pub fn vlc_sdp_Start(
    stream: &mut vlc_memstream,
    obj: &VlcMeta,
    cfgpref: &str,
    src: Option<&SocketAddr>,
    addr: &SocketAddr,
) -> VlcResult<()> {
    vlc_sdp_start_with_origin(
        stream,
        obj,
        cfgpref,
        src,
        addr,
        vlc_ntp_time(),
        "localhost",
        SDP_DEFAULT_TOOL,
    )
}

/// Deterministic variant of [`vlc_sdp_Start`] accepting explicit origin NTP timestamp,
/// hostname, and `a=tool:` string.
#[allow(clippy::too_many_arguments)]
pub fn vlc_sdp_start_with_origin(
    stream: &mut vlc_memstream,
    obj: &VlcMeta,
    cfgpref: &str,
    src: Option<&SocketAddr>,
    addr: &SocketAddr,
    origin_ntp: u64,
    hostname: &str,
    tool: &str,
) -> VlcResult<()> {
    if cfgpref.len() > MAX_CFG_PREF_LEN {
        return Err(VlcError::InvalidArg(format!(
            "cfgpref length {} exceeds maximum {MAX_CFG_PREF_LEN}",
            cfgpref.len()
        )));
    }
    if !is_sdp_string(hostname) {
        return Err(VlcError::InvalidArg(
            "hostname contains invalid CR/LF characters".to_string(),
        ));
    }
    if !is_sdp_string(tool) {
        return Err(VlcError::InvalidArg(
            "tool string contains invalid CR/LF characters".to_string(),
        ));
    }

    stream.open();

    let result = write_sdp_header(stream, obj, cfgpref, src, addr, origin_ntp, hostname, tool);
    if result.is_err() {
        stream.clear();
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn write_sdp_header(
    stream: &mut vlc_memstream,
    obj: &VlcMeta,
    cfgpref: &str,
    src: Option<&SocketAddr>,
    addr: &SocketAddr,
    origin_ntp: u64,
    hostname: &str,
    tool: &str,
) -> VlcResult<()> {
    let connection = address_to_sdp(addr);
    let ver = ip_version_char(addr.ip());

    stream.puts("v=0\r\n")?;
    write!(
        stream,
        "o=- {origin_ntp} {origin_ntp} IN IP{ver} {hostname}\r\n"
    )
    .map_err(|_| VlcError::Generic("failed to write SDP origin line".to_string()))?;

    if let Some(name) = get_non_empty_var(obj, cfgpref, "name") {
        if !is_sdp_string(name) {
            return Err(VlcError::InvalidArg(
                "SDP session name contains CR/LF".to_string(),
            ));
        }
        write!(stream, "s={name}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP session name".to_string()))?;
    } else {
        write!(stream, "s={SDP_DEFAULT_NAME}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP default name".to_string()))?;
    }

    if let Some(desc) = get_non_empty_var(obj, cfgpref, "description") {
        if !is_sdp_string(desc) {
            return Err(VlcError::InvalidArg(
                "SDP session description contains CR/LF".to_string(),
            ));
        }
        write!(stream, "i={desc}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP description".to_string()))?;
    }

    write!(stream, "c={connection}\r\n")
        .map_err(|_| VlcError::Generic("failed to write SDP connection line".to_string()))?;
    stream.puts("t=0 0\r\n")?;

    write!(stream, "a=tool:{tool}\r\n")
        .map_err(|_| VlcError::Generic("failed to write SDP tool attribute".to_string()))?;
    stream.puts("a=recvonly\r\n")?;
    stream.puts("a=type:broadcast\r\n")?;
    stream.puts("a=charset:UTF-8\r\n")?;

    if let Some(src_addr) = src {
        let src_ip = src_addr.ip();
        let src_ver = ip_version_char(src_ip);
        write!(stream, "a=source-filter: incl IN IP{src_ver} * {src_ip}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP source-filter".to_string()))?;
    }

    if let Some(cat) = get_non_empty_var(obj, cfgpref, "cat") {
        if !is_sdp_string(cat) {
            return Err(VlcError::InvalidArg(
                "SDP category contains CR/LF".to_string(),
            ));
        }
        write!(stream, "a=cat:{cat}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP category".to_string()))?;
        write!(stream, "a=x-plgroup:{cat}\r\n")
            .map_err(|_| VlcError::Generic("failed to write SDP x-plgroup".to_string()))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};

    #[test]
    fn address_to_sdp_formats_unicast_multicast_and_ipv6() {
        let unicast_v4 = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 10), 5004));
        assert_eq!(address_to_sdp(&unicast_v4), "IN IP4 192.168.1.10");

        let mcast_v4 = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(239, 255, 1, 1), 5004));
        assert_eq!(address_to_sdp(&mcast_v4), "IN IP4 239.255.1.1/255");

        let v6_with_scope = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
            5004,
            0,
            7,
        ));
        assert_eq!(address_to_sdp(&v6_with_scope), "IN IP6 fe80::1");
    }

    #[test]
    fn sdp_start_builds_complete_header_with_metadata_and_source_filter() {
        let mut obj = VlcMeta::new();
        obj.set("sout-rtp-name", "Live Feed");
        obj.set("sout-rtp-description", "Main camera stream");
        obj.set("sout-rtp-cat", "Broadcast");

        let src = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 2), 0));
        let dst = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(239, 1, 2, 3), 5004));
        let mut stream = vlc_memstream::new();

        vlc_sdp_start_with_origin(
            &mut stream,
            &obj,
            "sout-rtp-",
            Some(&src),
            &dst,
            3_900_000_000,
            "encoder.local",
            "MediaStrike",
        )
        .expect("valid SDP header generation");
        stream.close().expect("close memstream");

        let expected = concat!(
            "v=0\r\n",
            "o=- 3900000000 3900000000 IN IP4 encoder.local\r\n",
            "s=Live Feed\r\n",
            "i=Main camera stream\r\n",
            "c=IN IP4 239.1.2.3/255\r\n",
            "t=0 0\r\n",
            "a=tool:MediaStrike\r\n",
            "a=recvonly\r\n",
            "a=type:broadcast\r\n",
            "a=charset:UTF-8\r\n",
            "a=source-filter: incl IN IP4 * 10.0.0.2\r\n",
            "a=cat:Broadcast\r\n",
            "a=x-plgroup:Broadcast\r\n",
        );
        assert_eq!(stream.as_str().unwrap(), expected);
    }

    #[test]
    fn sdp_start_defaults_name_and_rejects_crlf_or_long_prefix() {
        let mut obj = VlcMeta::new();
        let dst = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 1234));
        let mut stream = VlcMemstream::new();

        vlc_sdp_Start(&mut stream, &obj, "sout-", None, &dst).expect("default name succeeds");
        let text = stream.as_str().unwrap().to_string();
        assert!(text.contains("v=0\r\n"));
        assert!(text.contains("s=Unnamed\r\n"));
        assert!(!text.contains("\r\ni="));
        assert!(!text.contains("a=source-filter:"));

        obj.set("sout-name", "Bad\r\nName");
        let err = vlc_sdp_Start(&mut stream, &obj, "sout-", None, &dst).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(stream.as_bytes().is_empty());

        let long_pref = "a".repeat(MAX_CFG_PREF_LEN + 1);
        let err = vlc_sdp_Start(&mut stream, &VlcMeta::new(), &long_pref, None, &dst).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn sdp_string_and_bytes_validation() {
        assert!(is_sdp_string("Valid UTF-8 Stream Title"));
        assert!(!is_sdp_string("Line1\nLine2"));
        assert!(!is_sdp_string("Line1\rLine2"));
        assert!(is_sdp_bytes(b"Clean Title"));
        assert!(!is_sdp_bytes(b"Bad\rTitle"));
        assert!(!is_sdp_bytes(&[0xff, 0xfe]));
    }
}
