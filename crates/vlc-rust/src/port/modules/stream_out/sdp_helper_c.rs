//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdp_helper.c`
//! (and its public declaration from `modules/stream_out/sdp_helper.h`).
//!
//! Original upstream file: `modules/stream_out/sdp_helper.c`
//! Copyright (C) 2007 Rémi Denis-Courmont, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Provides helpers to construct RFC 4566 Session Description Protocol (SDP)
//! session headers for VLC stream output modules (`sout`).

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Maximum SDP connection address buffer size (`MAXSDPADDRESS` in upstream).
pub const MAX_SDP_ADDRESS: usize = 47;

/// Maximum length (exclusive) for `cfgpref` in `vlc_sdp_start` (`cfglen >= 128`).
pub const MAX_CFG_PREFIX_LEN: usize = 128;

/// Default tool identifier emitted in `a=tool:...`.
pub const PACKAGE_STRING: &str = "VLC";

/// Seconds between the NTP epoch (1900-01-01) and the Unix epoch (1970-01-01).
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 2_208_988_800;

/// Lightweight safe Rust equivalent of `struct vlc_memstream` for accumulating
/// SDP output lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMemstream {
    buf: String,
    open: bool,
}

impl VlcMemstream {
    /// Creates a new closed memory stream.
    pub fn new() -> Self {
        Self {
            buf: String::new(),
            open: false,
        }
    }

    /// Opens (and clears) the stream for writing (`vlc_memstream_open`).
    pub fn open(&mut self) {
        self.buf.clear();
        self.open = true;
    }

    /// Returns `true` if the stream is currently open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Appends a string slice (`vlc_memstream_puts`).
    pub fn puts(&mut self, s: &str) -> VlcResult<()> {
        if !self.open {
            return Err(VlcError::InvalidArg("memstream is not open".to_string()));
        }
        self.buf.push_str(s);
        Ok(())
    }

    /// Appends formatted arguments (`vlc_memstream_printf`).
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> VlcResult<()> {
        if !self.open {
            return Err(VlcError::InvalidArg("memstream is not open".to_string()));
        }
        self.buf
            .write_fmt(args)
            .map_err(|e| VlcError::Generic(format!("memstream format error: {e}")))
    }

    /// Closes the stream and discards buffered contents on error cleanup.
    pub fn discard(&mut self) {
        self.buf.clear();
        self.open = false;
    }

    /// Closes the stream and returns the accumulated SDP string (`vlc_memstream_close`).
    pub fn close(&mut self) -> VlcResult<String> {
        if !self.open {
            return Err(VlcError::InvalidArg("memstream is not open".to_string()));
        }
        self.open = false;
        Ok(std::mem::take(&mut self.buf))
    }

    /// Returns the currently buffered text.
    pub fn as_str(&self) -> &str {
        &self.buf
    }

    /// Consumes the stream and returns the accumulated string.
    pub fn into_string(self) -> String {
        self.buf
    }
}

/// Trait abstracting `var_GetNonEmptyString(obj, varname)` lookups on a VLC object.
pub trait SdpVarSource {
    /// Returns the non-empty string value of variable `name`, or `None` if
    /// missing, non-string, or empty.
    fn get_non_empty_string(&self, name: &str) -> Option<&str>;
}

impl SdpVarSource for HashMap<String, String> {
    fn get_non_empty_string(&self, name: &str) -> Option<&str> {
        self.get(name).map(String::as_str).filter(|s| !s.is_empty())
    }
}

impl SdpVarSource for HashMap<String, VlcValue> {
    fn get_non_empty_string(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }
}

impl SdpVarSource for VlcMeta {
    fn get_non_empty_string(&self, name: &str) -> Option<&str> {
        self.get(name).filter(|s| !s.is_empty())
    }
}

/// Optional environment overrides for `vlc_sdp_start` so callers and tests
/// can supply deterministic NTP timestamps, hostnames, or tool strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SdpStartOptions {
    /// Override for `vlc_ntp_time()` in the `o=` origin line.
    pub ntp_time: Option<u64>,
    /// Override for `gethostname()` in the `o=` origin line.
    pub hostname: Option<String>,
    /// Override for `PACKAGE_STRING` in `a=tool:...`.
    pub tool: Option<String>,
}

/// Formats an [`IpAddr`] into an SDP connection address string (`AddressToSDP`):
/// - IPv4 unicast: `"IN IP4 <addr>"`
/// - IPv4 multicast: `"IN IP4 <addr>/255"` (obsolete RFC 4566 TTL dummy value)
/// - IPv6: `"IN IP6 <addr>"` (without scope ID)
pub fn ip_to_sdp(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => ipv4_to_sdp(v4),
        IpAddr::V6(v6) => ipv6_to_sdp(v6),
    }
}

/// Formats a [`SocketAddr`] into an SDP connection address string (`AddressToSDP`),
/// discarding port and IPv6 scope ID.
pub fn address_to_sdp(addr: SocketAddr) -> String {
    match addr {
        SocketAddr::V4(v4) => ipv4_to_sdp(*v4.ip()),
        SocketAddr::V6(v6) => ipv6_to_sdp(*v6.ip()),
    }
}

fn ipv4_to_sdp(v4: Ipv4Addr) -> String {
    if v4.is_multicast() {
        format!("IN IP4 {v4}/255")
    } else {
        format!("IN IP4 {v4}")
    }
}

fn ipv6_to_sdp(v6: Ipv6Addr) -> String {
    // `Ipv6Addr` does not carry a `%scope_id`; strip any scope suffix defensively
    // if formatted from another source, matching upstream `strchr(buf, '%')`.
    let raw = v6.to_string();
    let stripped = raw.split('%').next().unwrap_or(&raw);
    format!("IN IP6 {stripped}")
}

/// Extracts the IP version character (`'4'` or `'6'`) and address portion
/// from an SDP connection string produced by [`ip_to_sdp`] / [`address_to_sdp`].
fn split_sdp_connection(conn: &str) -> VlcResult<(char, &str)> {
    if let Some(rest) = conn.strip_prefix("IN IP4 ") {
        Ok(('4', rest))
    } else if let Some(rest) = conn.strip_prefix("IN IP6 ") {
        Ok(('6', rest))
    } else {
        Err(VlcError::InvalidArg(format!("invalid SDP connection string: {conn}")))
    }
}

/// Checks whether a string is valid for inclusion in an SDP line (`IsSDPString`):
/// must be valid UTF-8 (guaranteed by `&str`) and contain neither `\r` nor `\n`.
pub fn is_sdp_string(s: &str) -> bool {
    !s.contains('\r') && !s.contains('\n')
}

/// Byte-slice variant of [`is_sdp_string`] that also validates UTF-8 (`IsUTF8`).
pub fn is_sdp_bytes(bytes: &[u8]) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(s) => is_sdp_string(s),
        Err(_) => false,
    }
}

/// Returns the current NTP timestamp in seconds since 1900-01-01 (`vlc_ntp_time`).
pub fn vlc_ntp_time() -> u64 {
    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    unix_secs.saturating_add(NTP_UNIX_EPOCH_OFFSET)
}

/// Resolves the local hostname from environment variables, falling back to `"localhost"`.
fn default_hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|h| !h.is_empty() && is_sdp_string(h))
        .unwrap_or_else(|| "localhost".to_string())
}

/// Builds an SDP session header into `stream` (`vlc_sdp_Start` in `sdp_helper.c`).
///
/// On error, `stream` is discarded/cleared so partial SDP data is never retained.
pub fn vlc_sdp_start_stream(
    stream: &mut VlcMemstream,
    vars: &dyn SdpVarSource,
    cfgpref: &str,
    src: Option<IpAddr>,
    addr: IpAddr,
    options: &SdpStartOptions,
) -> VlcResult<()> {
    if cfgpref.len() >= MAX_CFG_PREFIX_LEN {
        return Err(VlcError::InvalidArg(format!(
            "cfgpref length {} exceeds maximum {}",
            cfgpref.len(),
            MAX_CFG_PREFIX_LEN - 1
        )));
    }

    stream.open();

    let result = write_sdp_header(stream, vars, cfgpref, src, addr, options);
    if result.is_err() {
        stream.discard();
    }
    result
}

/// Convenience wrapper over [`vlc_sdp_start_stream`] returning the formatted SDP
/// session header string directly.
pub fn vlc_sdp_start(
    vars: &dyn SdpVarSource,
    cfgpref: &str,
    src: Option<IpAddr>,
    addr: IpAddr,
) -> VlcResult<String> {
    vlc_sdp_start_with_options(vars, cfgpref, src, addr, &SdpStartOptions::default())
}

/// Convenience wrapper over [`vlc_sdp_start_stream`] with explicit [`SdpStartOptions`].
pub fn vlc_sdp_start_with_options(
    vars: &dyn SdpVarSource,
    cfgpref: &str,
    src: Option<IpAddr>,
    addr: IpAddr,
    options: &SdpStartOptions,
) -> VlcResult<String> {
    let mut stream = VlcMemstream::new();
    vlc_sdp_start_stream(&mut stream, vars, cfgpref, src, addr, options)?;
    stream.close()
}

fn write_sdp_header(
    stream: &mut VlcMemstream,
    vars: &dyn SdpVarSource,
    cfgpref: &str,
    src: Option<IpAddr>,
    addr: IpAddr,
    options: &SdpStartOptions,
) -> VlcResult<()> {
    stream.puts("v=0\r\n")?;

    let connection = ip_to_sdp(addr);
    let (ip_ver, _) = split_sdp_connection(&connection)?;

    let now = options.ntp_time.unwrap_or_else(vlc_ntp_time);
    let hostname = options
        .hostname
        .as_deref()
        .filter(|h| !h.is_empty() && is_sdp_string(h))
        .map(str::to_string)
        .unwrap_or_else(default_hostname);

    stream.write_fmt(format_args!(
        "o=- {now} {now} IN IP{ip_ver} {hostname}\r\n"
    ))?;

    let name_key = format!("{cfgpref}name");
    if let Some(name) = vars.get_non_empty_string(&name_key) {
        if !is_sdp_string(name) {
            return Err(VlcError::InvalidArg(
                "SDP session name contains CR or LF".to_string(),
            ));
        }
        stream.write_fmt(format_args!("s={name}\r\n"))?;
    } else {
        stream.puts("s=Unnamed\r\n")?;
    }

    let desc_key = format!("{cfgpref}description");
    if let Some(desc) = vars.get_non_empty_string(&desc_key) {
        if !is_sdp_string(desc) {
            return Err(VlcError::InvalidArg(
                "SDP session description contains CR or LF".to_string(),
            ));
        }
        stream.write_fmt(format_args!("i={desc}\r\n"))?;
    }

    // no URL, email, no phone (useless)
    stream.write_fmt(format_args!("c={connection}\r\n"))?;
    // bandwidth not specified
    stream.puts("t=0 0\r\n")?; // one dummy time span
    // no repeating, no time zone adjustment, no encryption key

    let tool = options.tool.as_deref().unwrap_or(PACKAGE_STRING);
    if !is_sdp_string(tool) {
        return Err(VlcError::InvalidArg(
            "SDP tool string contains CR or LF".to_string(),
        ));
    }
    stream.write_fmt(format_args!("a=tool:{tool}\r\n"))?;
    stream.puts("a=recvonly\r\n")?;
    stream.puts("a=type:broadcast\r\n")?;
    stream.puts("a=charset:UTF-8\r\n")?;

    if let Some(src_ip) = src {
        let machine = ip_to_sdp(src_ip);
        if let Ok((src_ver, src_addr)) = split_sdp_connection(&machine) {
            stream.write_fmt(format_args!(
                "a=source-filter: incl IN IP{src_ver} * {src_addr}\r\n"
            ))?;
        }
    }

    let cat_key = format!("{cfgpref}cat");
    if let Some(cat) = vars.get_non_empty_string(&cat_key) {
        // Reject CR/LF consistently with `name` and `description` to prevent
        // SDP line injection (upstream C had an inverted `IsSDPString` typo here).
        if !is_sdp_string(cat) {
            return Err(VlcError::InvalidArg(
                "SDP category contains CR or LF".to_string(),
            ));
        }
        stream.write_fmt(format_args!("a=cat:{cat}\r\n"))?;
        stream.write_fmt(format_args!("a=x-plgroup:{cat}\r\n"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_to_sdp_formats_ipv4_multicast_and_ipv6() {
        let unicast_v4 = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10));
        assert_eq!(ip_to_sdp(unicast_v4), "IN IP4 192.0.2.10");

        let multicast_v4 = IpAddr::V4(Ipv4Addr::new(239, 255, 1, 2));
        assert_eq!(ip_to_sdp(multicast_v4), "IN IP4 239.255.1.2/255");

        let v6_sock = SocketAddr::new(
            IpAddr::V6("2001:db8::1".parse::<Ipv6Addr>().unwrap()),
            5004,
        );
        assert_eq!(address_to_sdp(v6_sock), "IN IP6 2001:db8::1");
    }

    #[test]
    fn is_sdp_string_rejects_crlf_and_invalid_utf8() {
        assert!(is_sdp_string("Live Stream UTF-8 ✓"));
        assert!(!is_sdp_string("bad\rline"));
        assert!(!is_sdp_string("bad\nline"));
        assert!(!is_sdp_bytes(&[0xff, 0xfe, b'a']));
        assert!(is_sdp_bytes(b"clean ascii"));
    }

    #[test]
    fn vlc_sdp_start_builds_expected_rfc4566_header() {
        let mut vars = HashMap::new();
        vars.insert("sout-rtp-name".to_string(), "Test Channel".to_string());
        vars.insert(
            "sout-rtp-description".to_string(),
            "HD Broadcast".to_string(),
        );
        vars.insert("sout-rtp-cat".to_string(), "Music".to_string());

        let opts = SdpStartOptions {
            ntp_time: Some(3_900_000_000),
            hostname: Some("media.example".to_string()),
            tool: Some("VLC 4.0".to_string()),
        };

        let sdp = vlc_sdp_start_with_options(
            &vars,
            "sout-rtp-",
            Some(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1))),
            IpAddr::V4(Ipv4Addr::new(239, 1, 2, 3)),
            &opts,
        )
        .unwrap();

        let expected = concat!(
            "v=0\r\n",
            "o=- 3900000000 3900000000 IN IP4 media.example\r\n",
            "s=Test Channel\r\n",
            "i=HD Broadcast\r\n",
            "c=IN IP4 239.1.2.3/255\r\n",
            "t=0 0\r\n",
            "a=tool:VLC 4.0\r\n",
            "a=recvonly\r\n",
            "a=type:broadcast\r\n",
            "a=charset:UTF-8\r\n",
            "a=source-filter: incl IN IP4 * 198.51.100.1\r\n",
            "a=cat:Music\r\n",
            "a=x-plgroup:Music\r\n",
        );
        assert_eq!(sdp, expected);
    }

    #[test]
    fn vlc_sdp_start_defaults_and_error_cleanup() {
        let vars = VlcMeta::new();
        let opts = SdpStartOptions {
            ntp_time: Some(12345),
            hostname: Some("host.local".to_string()),
            tool: None,
        };
        let sdp = vlc_sdp_start_with_options(
            &vars,
            "sout-",
            None,
            IpAddr::V6("::1".parse().unwrap()),
            &opts,
        )
        .unwrap();
        assert!(sdp.contains("s=Unnamed\r\n"));
        assert!(sdp.contains("c=IN IP6 ::1\r\n"));
        assert!(!sdp.contains("i="));
        assert!(!sdp.contains("a=source-filter:"));

        // Overlong cfgpref fails cleanly
        let long_pref = "x".repeat(MAX_CFG_PREFIX_LEN);
        assert!(matches!(
            vlc_sdp_start(&vars, &long_pref, None, IpAddr::V4(Ipv4Addr::LOCALHOST)),
            Err(VlcError::InvalidArg(_))
        ));

        // Invalid CRLF in variable discards partial stream contents
        let mut bad_vars = HashMap::new();
        bad_vars.insert("p-name".to_string(), "Injected\r\na=evil".to_string());
        let mut stream = VlcMemstream::new();
        let err = vlc_sdp_start_stream(
            &mut stream,
            &bad_vars,
            "p-",
            None,
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            &opts,
        );
        assert!(err.is_err());
        assert!(!stream.is_open());
        assert!(stream.as_str().is_empty());
    }
}
