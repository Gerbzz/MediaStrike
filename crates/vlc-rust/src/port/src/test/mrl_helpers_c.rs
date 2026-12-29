//! Pure-Rust port of `videolan/vlc` `src/test/mrl_helpers.c` (and its tested
//! `src/input/mrl_helpers.h` MRL fragment parsing/escaping helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/test/mrl_helpers.c` (Copyright (C) 2016 VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use crate::prelude::*;

/// Maximum number of expected fragment results in a single [`TestCase`],
/// mirroring `#define MAX_RESULT 10` in `src/test/mrl_helpers.c`.
pub const MAX_RESULT: usize = 10;

/// Parsed MRL fragment metadata (`struct mrl_info` in `src/input/mrl_helpers.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrlInfo<'a> {
    pub identifiers: Vec<String>,
    pub volumes: Vec<String>,
    pub extra: Option<&'a str>,
}

impl<'a> MrlInfo<'a> {
    /// Initializes an empty `MrlInfo` (`mrl_info_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets parsed identifiers, volumes, and trailing extra data (`mrl_info_Clean`).
    pub fn clean(&mut self) {
        self.identifiers.clear();
        self.volumes.clear();
        self.extra = None;
    }
}

/// Decodes percent-encoded bytes in a URI fragment component (`vlc_uri_decode`).
pub fn vlc_uri_decode(input: &str) -> VlcResult<String> {
    fn hex_to_u8(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }

    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "incomplete percent-encoding in URI fragment".to_string(),
                ));
            }
            let hi = hex_to_u8(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoding".to_string())
            })?;
            let lo = hex_to_u8(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoding".to_string())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out)
        .map_err(|_| VlcError::InvalidArg("decoded MRL fragment is not valid UTF-8".to_string()))
}

fn is_unescaped_mrl_fragment_byte(b: u8) -> bool {
    if b == b'!' || b == b'?' {
        return false;
    }
    matches!(
        b,
        b'a'..=b'z'
            | b'A'..=b'Z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
            | b'/'
    )
}

/// Escapes a fragment identifier for use within an MRL (`mrl_EscapeFragmentIdentifier`).
///
/// Preserves RFC 3986 fragment characters except `'!'` and `'?'`, percent-encoding
/// all other bytes using lowercase hexadecimal (`%xx`).
pub fn mrl_escape_fragment_identifier(payload: &str) -> String {
    const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(payload.len());

    for &b in payload.as_bytes() {
        if is_unescaped_mrl_fragment_byte(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX_LOWER[(b >> 4) as usize] as char);
            out.push(HEX_LOWER[(b & 0x0f) as usize] as char);
        }
    }

    out
}

/// Appends an escaped volume anchor fragment (`!+<escaped>`) to `anchor` or `'#'`
/// (`mrl_AppendAnchorFragment`).
pub fn mrl_append_anchor_fragment(anchor: Option<&str>, payload: &str) -> String {
    let prefix = anchor.unwrap_or("#");
    let escaped = mrl_escape_fragment_identifier(payload);
    let mut out = String::with_capacity(prefix.len() + 2 + escaped.len());
    out.push_str(prefix);
    out.push_str("!+");
    out.push_str(&escaped);
    out
}

/// Splits an MRL fragment payload into `identifiers`, `volumes`, and trailing `extra`
/// (`mrl_FragmentSplit`).
pub fn mrl_fragment_split<'a>(mrli: &mut MrlInfo<'a>, mut payload: &'a str) -> VlcResult<()> {
    while let Some(rest) = payload.strip_prefix("!/") {
        let len = rest.find(['!', '?']).unwrap_or(rest.len());
        let decoded = vlc_uri_decode(&rest[..len])?;
        mrli.identifiers.push(decoded);
        payload = &rest[len..];
    }

    while let Some(rest) = payload.strip_prefix("!+") {
        let len = rest.find(['!', '?']).unwrap_or(rest.len());
        let decoded = vlc_uri_decode(&rest[..len])?;
        mrli.volumes.push(decoded);
        payload = &rest[len..];
    }

    if !payload.is_empty() {
        if payload.starts_with('!') {
            return Err(VlcError::Generic(
                "unexpected '!' delimiter in MRL fragment".to_string(),
            ));
        }

        if !mrli.identifiers.is_empty() {
            if let Some(after_q) = payload.strip_prefix('?') {
                payload = after_q;
            }
        }

        mrli.extra = Some(payload);
    }

    Ok(())
}

/// Single test vector entry from `testcase[]` in `src/test/mrl_helpers.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestCase {
    pub payload: &'static str,
    pub results: &'static [&'static str],
    pub extra: Option<&'static str>,
    pub success: bool,
}

/// Upstream `testcase[]` vectors from `src/test/mrl_helpers.c`.
pub const TESTCASES: &[TestCase] = &[
    /* successful tests: */
    TestCase {
        payload: "!/hello.zip!/goodbye.rar",
        results: &["hello.zip", "goodbye.rar"],
        extra: None,
        success: true,
    },
    TestCase {
        payload: "!/hello.zip!/goodbye.rar?t=0&s=0",
        results: &["hello.zip", "goodbye.rar"],
        extra: Some("t=0&s=0"),
        success: true,
    },
    TestCase {
        payload: "!/hello.zip!/goodbye.rar?",
        results: &["hello.zip", "goodbye.rar"],
        extra: Some(""),
        success: true,
    },
    TestCase {
        payload: "!/he%20%25llo.zip!/good%2520bye.rar",
        results: &["he %llo.zip", "good%20bye.rar"],
        extra: None,
        success: true,
    },
    TestCase {
        payload: "",
        results: &[],
        extra: None,
        success: true,
    },
    TestCase {
        payload: "?extra",
        results: &[],
        extra: Some("?extra"),
        success: true,
    },
    /* failing tests: */
    TestCase {
        payload: "!/he!llo.zip!/goodbye.rar",
        results: &[],
        extra: None,
        success: false,
    },
    TestCase {
        payload: "!/hello.zip!/!",
        results: &[],
        extra: None,
        success: false,
    },
];

/// Runs the upstream `main()` test harness from `src/test/mrl_helpers.c` across [`TESTCASES`].
pub fn run_mrl_helpers_tests() -> VlcResult<()> {
    for (idx, tc) in TESTCASES.iter().enumerate() {
        let mut mrli = MrlInfo::new();
        let res = mrl_fragment_split(&mut mrli, tc.payload);

        if tc.success {
            if let Err(err) = res {
                return Err(VlcError::Generic(format!(
                    "testcase[{idx}] expected success, got error: {err}"
                )));
            }

            if mrli.extra != tc.extra {
                return Err(VlcError::Generic(format!(
                    "testcase[{idx}] extra mismatch: expected {:?}, got {:?}",
                    tc.extra, mrli.extra
                )));
            }

            let mut offset = 2usize;
            for (j, &expected) in tc.results.iter().enumerate() {
                if j >= mrli.identifiers.len() || j >= MAX_RESULT {
                    return Err(VlcError::Generic(format!(
                        "testcase[{idx}] identifier index {j} out of bounds (len={}, MAX_RESULT={MAX_RESULT})",
                        mrli.identifiers.len()
                    )));
                }

                let actual = &mrli.identifiers[j];
                if actual != expected {
                    return Err(VlcError::Generic(format!(
                        "testcase[{idx}].results[{j}] mismatch: expected {expected:?}, got {actual:?}"
                    )));
                }

                let escaped = mrl_escape_fragment_identifier(actual);
                let tail = tc.payload.get(offset..).ok_or_else(|| {
                    VlcError::Generic(format!(
                        "testcase[{idx}] payload offset {offset} out of bounds"
                    ))
                })?;

                if !tail.starts_with(&escaped) {
                    return Err(VlcError::Generic(format!(
                        "testcase[{idx}].results[{j}] re-escaped {escaped:?} does not match payload tail {tail:?}"
                    )));
                }

                offset += escaped.len() + 2;
            }
        } else if res.is_ok() {
            return Err(VlcError::Generic(format!(
                "testcase[{idx}] expected failure, got success"
            )));
        }

        mrli.clean();
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_mrl_helpers_testcase_suite() {
        assert_eq!(TESTCASES.len(), 8);
        assert_eq!(run_mrl_helpers_tests(), Ok(()));
    }

    #[test]
    fn escape_fragment_identifier_rfc3986_rules() {
        assert_eq!(
            mrl_escape_fragment_identifier("he %llo.zip"),
            "he%20%25llo.zip"
        );
        assert_eq!(
            mrl_escape_fragment_identifier("good%20bye.rar"),
            "good%2520bye.rar"
        );
        assert_eq!(
            mrl_escape_fragment_identifier("aZ09-._~$&'()*+,;=:@/!?"),
            "aZ09-._~$&'()*+,;=:@/%21%3f"
        );
    }

    #[test]
    fn fragment_split_volumes_and_append_anchor() {
        let mut mrli = MrlInfo::new();
        mrl_fragment_split(&mut mrli, "!/archive.zip!+vol%201!+vol2?k=v").unwrap();
        assert_eq!(mrli.identifiers, vec!["archive.zip"]);
        assert_eq!(mrli.volumes, vec!["vol 1", "vol2"]);
        assert_eq!(mrli.extra, Some("k=v"));

        mrli.clean();
        assert!(mrli.identifiers.is_empty());
        assert!(mrli.volumes.is_empty());
        assert_eq!(mrli.extra, None);

        assert_eq!(
            mrl_append_anchor_fragment(None, "part 1!"),
            "#!+part%201%21"
        );
        assert_eq!(
            mrl_append_anchor_fragment(Some("file:///media.iso#"), "track/1?"),
            "file:///media.iso#!+track/1%3f"
        );
    }

    #[test]
    fn fragment_split_rejects_invalid_percent_escapes() {
        for bad in ["!/bad%2", "!/bad%2g", "!/%"] {
            let mut mrli = MrlInfo::new();
            assert!(mrl_fragment_split(&mut mrli, bad).is_err());
        }
    }
}
