//! Pure-Rust port of `videolan/vlc` `src/test/utf8.c`.
//!
//! Upstream source: `src/test/utf8.c` (UTF-8 encoding/decoding, validation,
//! sanitization, and case-insensitive substring search test suite).
//! Copyright (C) 2006 Rémi Denis-Courmont, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::{VlcError, VlcResult};

/// Returns the slice up to the first NUL byte (`0x00`), matching C string
/// termination semantics tested by `src/test/utf8.c`.
fn c_str_prefix(input: &[u8]) -> &[u8] {
    match input.iter().position(|&b| b == 0) {
        Some(idx) => &input[..idx],
        None => input,
    }
}

/// Decodes the first UTF-8 code point from `input` (stopping at NUL or slice end).
///
/// Mirrors `vlc_towc(const char *str, uint32_t *pwc)` from `src/text/unicode.c`:
/// - `0`: NUL terminator / empty input (`code_point = 0`)
/// - `1..=4`: byte length of the valid UTF-8 sequence and decoded scalar value
/// - `-1`: invalid or overlong UTF-8 sequence, surrogate, or out-of-range scalar
pub fn vlc_towc(input: &[u8]) -> (isize, u32) {
    let c0 = *input.first().unwrap_or(&0);

    if (c0 & 0x80) == 0 {
        return (if c0 != 0 { 1 } else { 0 }, u32::from(c0));
    }

    if (c0 & 0x40) == 0 {
        return (-1, 0);
    }

    let c1 = *input.get(1).unwrap_or(&0);
    let mut cp = u32::from(c1 & 0x3F);
    if (c1 >> 6) != 2 {
        return (-1, 0);
    }

    if (c0 & 0x20) == 0 {
        cp |= u32::from(c0 & 0x1F) << 6;
        if cp < 0x80 {
            return (-1, cp);
        }
        return (2, cp);
    }

    let c2 = *input.get(2).unwrap_or(&0);
    cp = (cp << 6) | u32::from(c2 & 0x3F);
    if (c2 >> 6) != 2 {
        return (-1, 0);
    }

    if (c0 & 0x10) == 0 {
        cp |= u32::from(c0 & 0x0F) << 12;
        if cp < 0x800 || (0xD800..0xE000).contains(&cp) {
            return (-1, cp);
        }
        return (3, cp);
    }

    if (c0 & 0x08) == 0 {
        let c3 = *input.get(3).unwrap_or(&0);
        cp = (cp << 6) | u32::from(c3 & 0x3F);
        if (c3 >> 6) != 2 {
            return (-1, 0);
        }
        cp |= u32::from(c0 & 0x07) << 18;
        if !(0x10000..0x110000).contains(&cp) {
            return (-1, cp);
        }
        return (4, cp);
    }

    (-1, 0)
}

/// Checks whether a NUL-terminated byte slice is valid UTF-8.
///
/// Mirrors `IsUTF8()` from `include/vlc_charset.h`: returns `Some(prefix)` when
/// valid up to the first NUL byte (or end of slice), or `None` on invalid UTF-8.
pub fn is_utf8(input: &[u8]) -> Option<&[u8]> {
    let prefix = c_str_prefix(input);
    let mut offset = 0usize;

    loop {
        let (n, _) = vlc_towc(&prefix[offset..]);
        if n == 0 {
            return Some(prefix);
        }
        if n < 0 {
            return None;
        }
        offset += n as usize;
    }
}

/// Replaces invalid or overlong UTF-8 bytes in-place with `b'?'`.
///
/// Mirrors `EnsureUTF8()` from `include/vlc_charset.h`. Operates up to the
/// first NUL byte (or end of slice) and returns `true` iff no edits were made.
pub fn ensure_utf8(buf: &mut [u8]) -> bool {
    let end = c_str_prefix(buf).len();
    let mut valid = true;
    let mut offset = 0usize;

    while offset < end {
        let (n, _) = vlc_towc(&buf[offset..end]);
        if n == 0 {
            break;
        }
        if n < 0 {
            buf[offset] = b'?';
            offset += 1;
            valid = false;
        } else {
            offset += n as usize;
        }
    }

    valid
}

/// Case-insensitive UTF-8 substring search returning the matching byte offset.
///
/// Mirrors `vlc_strcasestr(const char *haystack, const char *needle)` from
/// `src/text/unicode.c`.
pub fn vlc_strcasestr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let haystack = c_str_prefix(haystack);
    let needle = c_str_prefix(needle);
    let mut h_start = 0usize;

    loop {
        let mut h = h_start;
        let mut n = 0usize;

        loop {
            let (sn, cpn) = vlc_towc(&needle[n..]);
            if sn == 0 {
                return Some(h_start);
            }
            if sn < 0 {
                return None;
            }
            n += sn as usize;

            let (sh, cph) = vlc_towc(&haystack[h..]);
            if sh <= 0 {
                break;
            }
            let Some(ch_h) = char::from_u32(cph) else {
                break;
            };
            let Some(ch_n) = char::from_u32(cpn) else {
                return None;
            };
            if !ch_h.to_lowercase().eq(ch_n.to_lowercase()) {
                break;
            }
            h += sh as usize;
        }

        let (step, _) = vlc_towc(&haystack[h_start..]);
        if step <= 0 {
            return None;
        }
        h_start += step as usize;
    }
}

/// Port of `test_towc()` from `src/test/utf8.c`.
pub fn test_towc(input: &[u8], want_len: isize, want_cp: u32) -> VlcResult<()> {
    let (len, cp) = vlc_towc(input);

    if len != want_len {
        return Err(VlcError::Generic(format!(
            "vlc_towc length mismatch for {input:?}: got {len}, expected {want_len}"
        )));
    }

    if len != -1 && want_cp != cp {
        return Err(VlcError::Generic(format!(
            "vlc_towc code point mismatch for {input:?}: got U+{cp:04X}, expected U+{want_cp:04X}"
        )));
    }

    Ok(())
}

/// Port of `test()` from `src/test/utf8.c`.
pub fn test_utf8_roundtrip(input: &[u8], expected_out: &[u8]) -> VlcResult<()> {
    let prefix = c_str_prefix(input);
    let expected_is_utf8 = prefix == expected_out;
    let mut buf = prefix.to_vec();

    if is_utf8(input).is_some() != expected_is_utf8 {
        return Err(VlcError::Generic(format!(
            "IsUTF8({input:?}) did not match expected={expected_is_utf8}"
        )));
    }

    if ensure_utf8(&mut buf) != expected_is_utf8 {
        return Err(VlcError::Generic(format!(
            "EnsureUTF8({input:?}) did not match expected={expected_is_utf8}"
        )));
    }

    if buf.as_slice() != expected_out {
        return Err(VlcError::Generic(format!(
            "EnsureUTF8({input:?}) produced {buf:?}, expected {expected_out:?}"
        )));
    }

    if !ensure_utf8(&mut buf) || is_utf8(&buf).is_none() {
        return Err(VlcError::Generic(format!(
            "sanitized EnsureUTF8({input:?}) output {buf:?} is not valid UTF-8"
        )));
    }

    Ok(())
}

/// Port of `test_strcasestr()` from `src/test/utf8.c`.
pub fn test_strcasestr(haystack: &[u8], needle: &[u8], expected_offset: Option<usize>) -> VlcResult<()> {
    let actual = vlc_strcasestr(haystack, needle);
    if actual != expected_offset {
        return Err(VlcError::Generic(format!(
            "vlc_strcasestr({haystack:?}, {needle:?}) = {actual:?}, expected {expected_offset:?}"
        )));
    }
    Ok(())
}

/// Executes all test vectors from upstream `src/test/utf8.c` `main()`.
pub fn run_utf8_tests() -> VlcResult<()> {
    // Valid sequences
    test_towc(b"", 0, 0)?;
    test_towc(b"\n", 1, b'\n' as u32)?;
    test_towc(b"\x7F", 1, 0x7F)?;
    test_towc(b"\xC3\xA9", 2, 0xE9)?;
    test_towc(b"\xDF\xBF", 2, 0x7FF)?;
    test_towc(b"\xE2\x82\xAC", 3, 0x20AC)?;
    test_towc(b"\xEF\xBF\xBF", 3, 0xFFFF)?;
    test_towc(b"\xF0\x90\x80\x81", 4, 0x10001)?;
    test_towc(b"\xF4\x80\x80\x81", 4, 0x100001)?;
    test_towc(b"\xF4\x8F\xBF\xBF", 4, 0x10FFFF)?;

    // Overlongs
    test_towc(b"\xC0\x80", -1, 0)?;
    test_towc(b"\xC1\xBF", -1, 0x7F)?;
    test_towc(b"\xE0\x80\x80", -1, 0)?;
    test_towc(b"\xE0\x9F\xBF", -1, 0x7FF)?;
    test_towc(b"\xF0\x80\x80\x80", -1, 0)?;
    test_towc(b"\xF0\x8F\xBF\xBF", -1, 0xFFFF)?;

    // Out of range
    test_towc(b"\xF4\x90\x80\x80", -1, 0x110000)?;
    test_towc(b"\xF7\xBF\xBF\xBF", -1, 0x1FFFFF)?;

    // Surrogates
    test_towc(b"\xED\x9F\xBF", 3, 0xD7FF)?;
    test_towc(b"\xED\xA0\x80", -1, 0xD800)?;
    test_towc(b"\xED\xBF\xBF", -1, 0xDFFF)?;
    test_towc(b"\xEE\x80\x80", 3, 0xE000)?;

    // Overlong surrogates
    test_towc(b"\xF0\x8D\x88\x80", -1, 0xD800)?;
    test_towc(b"\xF0\x8D\xBF\xBF", -1, 0xDFFF)?;

    // Spurious continuation bytes
    test_towc(b"\x80", -1, 0)?;
    test_towc(b"\xBF", -1, 0)?;

    // Missing continuation bytes
    test_towc(b"\xDF", -1, 0x7FF)?;
    test_towc(b"\xEF", -1, 0xFFFF)?;
    test_towc(b"\xF4", -1, 0x10FFFF)?;
    test_towc(b"\xEF\xBF", -1, 0xFFFF)?;
    test_towc(b"\xF4\xBF\xBF", -1, 0x10FFFF)?;

    // IsUTF8 / EnsureUTF8 tests
    test_utf8_roundtrip(b"", b"")?;
    test_utf8_roundtrip(
        b"this_should_not_be_modified_1234",
        b"this_should_not_be_modified_1234",
    )?;
    test_utf8_roundtrip(b"\xFF", b"?")?;
    test_utf8_roundtrip(b"\xEF\xBB\xBFHello", b"\xEF\xBB\xBFHello")?;
    test_utf8_roundtrip(b"\x00\xE9", b"")?;
    test_utf8_roundtrip(
        b"T\xC3\xA9l\xC3\xA9vision \xE2\x82\xAC",
        "Télévision €".as_bytes(),
    )?;
    test_utf8_roundtrip(b"T\xE9l\xE9vision", b"T?l?vision")?;
    test_utf8_roundtrip(
        b"\xC1\x94\xC3\xa9l\xC3\xA9vision",
        "??élévision".as_bytes(),
    )?;
    test_utf8_roundtrip(b"Hel\xF0\x83\x85\x87lo", b"Hel????lo")?;

    // vlc_strcasestr tests
    test_strcasestr(b"", b"", Some(0))?;
    test_strcasestr(b"", b"a", None)?;
    test_strcasestr(b"a", b"", Some(0))?;
    test_strcasestr(b"heLLo", b"l", Some(2))?;
    test_strcasestr(b"heLLo", b"lo", Some(3))?;
    test_strcasestr(b"heLLo", b"llo", Some(2))?;
    test_strcasestr(b"heLLo", b"la", None)?;
    test_strcasestr(b"heLLo", b"oa", None)?;
    test_strcasestr("Télé".as_bytes(), "é".as_bytes(), Some(1))?;
    test_strcasestr("Télé".as_bytes(), "élé".as_bytes(), Some(1))?;
    test_strcasestr("Télé".as_bytes(), "léé".as_bytes(), None)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_utf8_suite() {
        run_utf8_tests().expect("all upstream src/test/utf8.c cases must pass");
    }

    #[test]
    fn test_towc_boundaries_and_invalid_sequences() {
        assert_eq!(vlc_towc(b""), (0, 0));
        assert_eq!(vlc_towc(b"\x00\xC3\xA9"), (0, 0));
        assert_eq!(vlc_towc(b"\xF4\x8F\xBF\xBF"), (4, 0x10FFFF));
        assert_eq!(vlc_towc(b"\xF4\x90\x80\x80").0, -1);
        assert_eq!(vlc_towc(b"\xED\xA0\x80").0, -1);
        assert_eq!(vlc_towc(b"\xF8\x88\x80\x80\x80"), (-1, 0));
    }

    #[test]
    fn test_ensure_utf8_and_strcasestr_edge_cases() {
        let mut buf = *b"Hel\xF0\x83\x85\x87lo";
        assert!(!ensure_utf8(&mut buf));
        assert_eq!(&buf, b"Hel????lo");
        assert!(is_utf8(&buf).is_some());

        assert_eq!(vlc_strcasestr("TÉLÉ".as_bytes(), "élé".as_bytes()), Some(1));
        assert_eq!(vlc_strcasestr(b"abc", b"\xFF"), None);
        assert_eq!(vlc_strcasestr(b"\xFFabc", b"a"), None);
    }
}
