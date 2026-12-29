//! Pure-Rust port of `videolan/vlc` `src/input/mrl_helpers.h`.
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// RFC 3986 `sub-delims` character set.
pub const RFC3986_SUBDELIMS: &str = "!$&'()*+,;=";
/// RFC 3986 `ALPHA` character set.
pub const RFC3986_ALPHA: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// RFC 3986 `DIGIT` character set.
pub const RFC3986_DIGIT: &str = "0123456789";
/// RFC 3986 `unreserved` character set.
pub const RFC3986_UNRESERVED: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~";
/// RFC 3986 `pchar` character set.
pub const RFC3986_PCHAR: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~!$&'()*+,;=:@";
/// RFC 3986 `fragment` character set.
pub const RFC3986_FRAGMENT: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~!$&'()*+,;=:@/?";

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Parsed components of an MRL fragment (`struct mrl_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrlInfo {
    /// Decoded `!/...` sub-item identifiers.
    pub identifiers: Vec<String>,
    /// Decoded `!+...` volume identifiers.
    pub volumes: Vec<String>,
    /// Remaining fragment/query data after identifiers and volumes.
    pub extra: Option<String>,
}

impl MrlInfo {
    /// Creates an empty `MrlInfo` (mirrors `mrl_info_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all parsed identifiers, volumes, and trailing extra data
    /// (mirrors `mrl_info_Clean`).
    pub fn clean(&mut self) {
        self.identifiers.clear();
        self.volumes.clear();
        self.extra = None;
    }

    /// Convenience helper that initializes a fresh `MrlInfo` and parses `payload`
    /// via [`mrl_fragment_split`].
    pub fn split(payload: &str) -> VlcResult<Self> {
        let mut info = Self::new();
        mrl_fragment_split(&mut info, payload)?;
        Ok(info)
    }
}

fn is_fragment_unencoded(byte: u8) -> bool {
    byte != b'!' && byte != b'?' && RFC3986_FRAGMENT.as_bytes().contains(&byte)
}

/// Escapes a fragment identifier for use within an MRL
/// (mirrors `mrl_EscapeFragmentIdentifier`).
///
/// All bytes outside `RFC3986_FRAGMENT`, as well as `'!'` and `'?'` (which act
/// as MRL fragment delimiters), are percent-encoded using lowercase hexadecimal.
pub fn mrl_escape_fragment_identifier(payload: &str) -> String {
    let mut out = String::with_capacity(payload.len());
    for byte in payload.bytes() {
        if is_fragment_unencoded(byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX_LOWER[(byte >> 4) as usize] as char);
            out.push(HEX_LOWER[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

/// Appends an escaped `!+<payload>` volume fragment onto `anchor`
/// (mirrors `mrl_AppendAnchorFragment`).
///
/// When `anchor` is `None`, `'#'` is used as the initial anchor prefix.
pub fn mrl_append_anchor_fragment(anchor: Option<&str>, payload: &str) -> String {
    let escaped = mrl_escape_fragment_identifier(payload);
    let prefix = anchor.unwrap_or("#");
    let mut out = String::with_capacity(prefix.len() + 2 + escaped.len());
    out.push_str(prefix);
    out.push_str("!+");
    out.push_str(&escaped);
    out
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::Generic(
                    "truncated percent-encoding in MRL fragment".into(),
                ));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::Generic("invalid hex digit in MRL fragment percent-encoding".into())
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::Generic("invalid hex digit in MRL fragment percent-encoding".into())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|e| VlcError::Generic(format!("invalid UTF-8 in decoded MRL fragment: {e}")))
}

fn parse_prefixed_segments<'a>(
    mut rest: &'a str,
    prefix: &str,
    out: &mut Vec<String>,
) -> VlcResult<&'a str> {
    while let Some(after_prefix) = rest.strip_prefix(prefix) {
        let len = after_prefix.find(['!', '?']).unwrap_or(after_prefix.len());
        let (segment, tail) = after_prefix.split_at(len);
        let decoded = uri_decode(segment)?;
        out.push(decoded);
        rest = tail;
    }
    Ok(rest)
}

/// Splits an MRL fragment payload into `identifiers`, `volumes`, and trailing `extra`
/// (mirrors `mrl_FragmentSplit`).
pub fn mrl_fragment_split(mrli: &mut MrlInfo, payload: &str) -> VlcResult<()> {
    let rest = parse_prefixed_segments(payload, "!/", &mut mrli.identifiers)?;
    let rest = parse_prefixed_segments(rest, "!+", &mut mrli.volumes)?;

    if !rest.is_empty() {
        if rest.starts_with('!') {
            return Err(VlcError::Generic(format!(
                "invalid trailing MRL fragment directive: {rest}"
            )));
        }

        let extra = if rest.starts_with('?') && !mrli.identifiers.is_empty() {
            &rest[1..]
        } else {
            rest
        };
        mrli.extra = Some(extra.to_owned());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_fragment_identifier_preserves_pchar_and_escapes_delims() {
        assert_eq!(mrl_escape_fragment_identifier("dir/file-1_~:@"), "dir/file-1_~:@");
        assert_eq!(mrl_escape_fragment_identifier("what?! a%b"), "what%3f%21%20a%25b");
        assert_eq!(mrl_escape_fragment_identifier("café"), "caf%c3%a9");
    }

    #[test]
    fn append_anchor_fragment_handles_none_and_some_anchors() {
        assert_eq!(mrl_append_anchor_fragment(None, "part 1!"), "#!+part%201%21");
        assert_eq!(
            mrl_append_anchor_fragment(Some("#!/archive.rar"), "vol?2"),
            "#!/archive.rar!+vol%3f2"
        );
        assert_eq!(mrl_append_anchor_fragment(Some(""), "a"), "!+a");
    }

    #[test]
    fn fragment_split_parses_identifiers_volumes_and_extra() {
        let info = MrlInfo::split("!/sub%201!/sub%212!+vol%3f1!+vol2?t=42").unwrap();
        assert_eq!(info.identifiers, vec!["sub 1", "sub!2"]);
        assert_eq!(info.volumes, vec!["vol?1", "vol2"]);
        assert_eq!(info.extra.as_deref(), Some("t=42"));

        // '?' is only stripped when at least one identifier was parsed.
        let no_id = MrlInfo::split("!+vol1?t=42").unwrap();
        assert!(no_id.identifiers.is_empty());
        assert_eq!(no_id.volumes, vec!["vol1"]);
        assert_eq!(no_id.extra.as_deref(), Some("?t=42"));

        // Plain extra without '!' prefixes passes through unchanged.
        let plain_extra = MrlInfo::split("t=10&x=2").unwrap();
        assert!(plain_extra.identifiers.is_empty());
        assert!(plain_extra.volumes.is_empty());
        assert_eq!(plain_extra.extra.as_deref(), Some("t=10&x=2"));
    }

    #[test]
    fn fragment_split_rejects_invalid_directives_and_bad_percent_escapes() {
        let mut info = MrlInfo::new();
        // Identifier after volume is rejected because trailing starts with '!'.
        assert!(mrl_fragment_split(&mut info, "!+vol!/late").is_err());

        info.clean();
        assert!(info.identifiers.is_empty());
        assert!(info.volumes.is_empty());
        assert!(info.extra.is_none());

        assert!(MrlInfo::split("!/bad%2g").is_err());
        assert!(MrlInfo::split("!/trunc%2").is_err());
    }
}
