//! SDP format parameters (`fmtp`) helpers.
//!
//! Pure-Rust port of `videolan/vlc` [`modules/access/rtp/fmtp.h`].
//!
//! Upstream copyright and license provenance:
//! - Copyright © 2022 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use crate::prelude::*;

/// Payload type mapping (`struct vlc_sdp_pt` from `modules/access/rtp/rtp.h`).
///
/// Represents an RTP payload type mapping for an RTP payload format extracted
/// from an SDP description, carrying the `a=fmtp` parameter string inspected by
/// the helpers in this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcSdpPt<'a> {
    /// RTP payload format name, i.e. MIME subtype.
    pub name: &'a str,
    /// RTP clock rate in Hertz.
    pub clock_rate: u32,
    /// Number of channels (`0` if unspecified).
    pub channel_count: u8,
    /// Format parameters from the `a=fmtp` line, or `None` if absent.
    pub parameters: Option<&'a str>,
}

impl<'a> VlcSdpPt<'a> {
    /// Creates a payload type descriptor with the given `a=fmtp` parameters.
    pub const fn from_parameters(parameters: Option<&'a str>) -> Self {
        Self {
            name: "",
            clock_rate: 0,
            channel_count: 0,
            parameters,
        }
    }
}

/// Looks up a named SDP `a=fmtp` parameter string (`vlc_sdp_fmtp_get_str`).
///
/// Parameters in `desc.parameters` are separated by `';'` with optional
/// leading ASCII spaces (`' '`) before each parameter name. Parameter name
/// matching is ASCII case-insensitive and requires an immediate `'='` after
/// `name`. Returns the raw value slice up to the next `';'` (or end of string),
/// or `None` if `parameters` is absent or `name` is not found.
pub fn vlc_sdp_fmtp_get_str<'a>(desc: &VlcSdpPt<'a>, name: &str) -> Option<&'a str> {
    let mut p = desc.parameters?;
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len();

    loop {
        p = p.trim_start_matches(' ');
        let p_bytes = p.as_bytes();

        if p_bytes.len() > name_len
            && p_bytes[..name_len].eq_ignore_ascii_case(name_bytes)
            && p_bytes[name_len] == b'='
        {
            let rest = &p[name_len + 1..];
            return Some(match rest.find(';') {
                Some(semi) => &rest[..semi],
                None => rest,
            });
        }

        match p.find(';') {
            Some(semi) => p = &p[semi + 1..],
            None => return None,
        }
    }
}

/// Parses an unsigned base-10 64-bit integer from an SDP `a=fmtp` parameter
/// (`vlc_sdp_fmtp_get_ull`).
///
/// Maps missing parameters (`-ENOENT`) to [`VlcError::NotFound`] and empty,
/// non-numeric, or overflowing values (`-EINVAL` / `-ERANGE`) to
/// [`VlcError::InvalidArg`].
pub fn vlc_sdp_fmtp_get_ull(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<u64> {
    let raw = vlc_sdp_fmtp_get_str(desc, name)
        .ok_or_else(|| VlcError::NotFound(format!("fmtp parameter '{name}' not found")))?;

    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::InvalidArg(format!(
            "fmtp parameter '{name}' has invalid unsigned integer value {raw:?}"
        )));
    }

    raw.parse::<u64>().map_err(|e| {
        VlcError::InvalidArg(format!(
            "fmtp parameter '{name}' value {raw:?} out of u64 range: {e}"
        ))
    })
}

/// Parses an unsigned 16-bit integer from an SDP `a=fmtp` parameter
/// (`vlc_sdp_fmtp_get_u16`).
///
/// Mirrors the C `ull >> 16` range check (`-ERANGE` mapped to
/// [`VlcError::InvalidArg`]).
pub fn vlc_sdp_fmtp_get_u16(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<u16> {
    let ull = vlc_sdp_fmtp_get_ull(desc, name)?;
    u16::try_from(ull).map_err(|_| {
        VlcError::InvalidArg(format!(
            "fmtp parameter '{name}' value {ull} exceeds u16 range"
        ))
    })
}

/// Parses an unsigned 8-bit integer from an SDP `a=fmtp` parameter
/// (`vlc_sdp_fmtp_get_u8`).
///
/// Mirrors the C `ull >> 8` range check (`-ERANGE` mapped to
/// [`VlcError::InvalidArg`]).
pub fn vlc_sdp_fmtp_get_u8(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<u8> {
    let ull = vlc_sdp_fmtp_get_ull(desc, name)?;
    u8::try_from(ull).map_err(|_| {
        VlcError::InvalidArg(format!(
            "fmtp parameter '{name}' value {ull} exceeds u8 range"
        ))
    })
}

/// Trait implemented by unsigned integer types supported by [`vlc_sdp_fmtp_get`],
/// replacing the C11 `_Generic` macro in `fmtp.h`.
pub trait FmtpUint: Sized {
    /// Parses `name` from `desc` as `Self`.
    fn get_from_fmtp(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<Self>;
}

impl FmtpUint for u8 {
    fn get_from_fmtp(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<Self> {
        vlc_sdp_fmtp_get_u8(desc, name)
    }
}

impl FmtpUint for u16 {
    fn get_from_fmtp(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<Self> {
        vlc_sdp_fmtp_get_u16(desc, name)
    }
}

impl FmtpUint for u64 {
    fn get_from_fmtp(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<Self> {
        vlc_sdp_fmtp_get_ull(desc, name)
    }
}

/// Type-generic SDP `a=fmtp` unsigned integer getter (`vlc_sdp_fmtp_get`).
pub fn vlc_sdp_fmtp_get<T: FmtpUint>(desc: &VlcSdpPt<'_>, name: &str) -> VlcResult<T> {
    T::get_from_fmtp(desc, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmtp_get_str_parses_case_insensitive_and_semicolons() {
        let none_desc = VlcSdpPt::from_parameters(None);
        assert_eq!(vlc_sdp_fmtp_get_str(&none_desc, "mode"), None);

        let desc = VlcSdpPt::from_parameters(Some(
            "foobar=99;   Profile-Level-Id=42e01f; empty=; foo=abc;",
        ));
        assert_eq!(vlc_sdp_fmtp_get_str(&desc, "foo"), Some("abc"));
        assert_eq!(
            vlc_sdp_fmtp_get_str(&desc, "profile-level-id"),
            Some("42e01f")
        );
        assert_eq!(vlc_sdp_fmtp_get_str(&desc, "empty"), Some(""));
        assert_eq!(vlc_sdp_fmtp_get_str(&desc, "missing"), None);
    }

    #[test]
    fn fmtp_get_ull_parses_valid_and_rejects_invalid() {
        let desc = VlcSdpPt::from_parameters(Some(
            "zero=0; max=18446744073709551615; overflow=18446744073709551616; empty=; bad=12px; neg=-1; spaced=12 ",
        ));

        assert_eq!(vlc_sdp_fmtp_get_ull(&desc, "zero"), Ok(0));
        assert_eq!(vlc_sdp_fmtp_get_ull(&desc, "max"), Ok(u64::MAX));
        assert!(matches!(
            vlc_sdp_fmtp_get_ull(&desc, "absent"),
            Err(VlcError::NotFound(_))
        ));
        for key in ["empty", "bad", "neg", "spaced", "overflow"] {
            assert!(
                matches!(vlc_sdp_fmtp_get_ull(&desc, key), Err(VlcError::InvalidArg(_))),
                "expected InvalidArg for {key}"
            );
        }
    }

    #[test]
    fn fmtp_get_u16_and_u8_range_checks() {
        let desc = VlcSdpPt::from_parameters(Some(
            "u8max=255; u8over=256; u16max=65535; u16over=65536",
        ));

        assert_eq!(vlc_sdp_fmtp_get_u8(&desc, "u8max"), Ok(255));
        assert!(matches!(
            vlc_sdp_fmtp_get_u8(&desc, "u8over"),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(vlc_sdp_fmtp_get_u16(&desc, "u16max"), Ok(65535));
        assert!(matches!(
            vlc_sdp_fmtp_get_u16(&desc, "u16over"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_sdp_fmtp_get_u8(&desc, "missing"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn fmtp_get_generic_dispatch() {
        let desc = VlcSdpPt::from_parameters(Some(
            "packetization-mode=1; sizeLength=13; bitrate=64000",
        ));

        let mode: u8 = vlc_sdp_fmtp_get(&desc, "packetization-mode").unwrap();
        let size_len: u16 = vlc_sdp_fmtp_get(&desc, "sizelength").unwrap();
        let bitrate: u64 = vlc_sdp_fmtp_get(&desc, "bitrate").unwrap();

        assert_eq!(mode, 1);
        assert_eq!(size_len, 13);
        assert_eq!(bitrate, 64_000);
    }
}
