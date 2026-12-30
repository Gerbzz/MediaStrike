//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/ustring.cpp`
//! (and corresponding interface in `modules/gui/skins2/utils/ustring.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;
use std::ops::{Add, AddAssign};
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel index returned by [`UString::find`] when no match is found
/// (`UString::npos` in upstream C++).
pub const USTRING_NPOS: u32 = 0xffff_ffff;

/// Reference-counted handle to a [`UString`] (`UStringPtr` / `CountedPtr<UString>`).
pub type UStringPtr = Arc<UString>;

/// Unicode (UTF-32 codepoint) string used by the VLC `skins2` GUI subsystem.
///
/// Mirrors `UString` from `modules/gui/skins2/utils/ustring.cpp`:
/// - Stores Unicode codepoints as `u32` elements (`u_str()`).
/// - Decodes 1..=6-byte UTF-8 sequences (RFC 2279 / upstream VLC bit-unpacking)
///   with full bounds and continuation-byte validation.
/// - Provides lexicographical ordering, concatenation, substring search (`find`),
///   slicing (`substr`), in-place replacement (`replace`), and integer formatting
///   (`from_int`).
#[derive(Debug, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct UString {
    chars: Vec<u32>,
}

impl UString {
    /// Sentinel value indicating "not found" or "until end of string".
    pub const NPOS: u32 = USTRING_NPOS;

    /// Creates an empty [`UString`].
    pub fn new() -> Self {
        Self { chars: Vec::new() }
    }

    /// Creates a [`UString`] from a valid Rust UTF-8 string slice.
    pub fn from_utf8(s: &str) -> Self {
        let chars = s.chars().map(|c| c as u32).collect();
        Self { chars }
    }

    /// Decodes a UTF-8 byte slice into Unicode codepoints using the upstream
    /// 1..=6-byte lead-byte length & bit-mask rules from `ustring.cpp`.
    ///
    /// Returns [`VlcError::InvalidArg`] if the byte slice contains a truncated
    /// sequence, an unexpected continuation byte (`0x80..=0xBF`), or an invalid
    /// continuation byte (`(b & 0xC0) != 0x80`).
    pub fn from_utf8_bytes(bytes: &[u8]) -> VlcResult<Self> {
        // Pass 1: validate sequence boundaries and compute codepoint length,
        // matching the two-pass structure of upstream `UString::UString`.
        let mut pos = 0usize;
        let mut length = 0usize;
        while pos < bytes.len() {
            let lead = bytes[pos];
            let seq_len = utf8_sequence_len(lead)?;
            if pos + seq_len > bytes.len() {
                return Err(VlcError::InvalidArg(
                    "invalid UTF8 string: truncated multibyte sequence".to_string(),
                ));
            }
            for &cont in &bytes[pos + 1..pos + seq_len] {
                if (cont & 0xc0) != 0x80 {
                    return Err(VlcError::InvalidArg(
                        "invalid UTF8 string: malformed continuation byte".to_string(),
                    ));
                }
            }
            pos += seq_len;
            length += 1;
        }

        // Pass 2: decode each sequence into UTF-32 codepoints.
        let mut chars = Vec::with_capacity(length);
        let mut cur = 0usize;
        while cur < bytes.len() {
            let lead = bytes[cur];
            let (mut a_char, remaining) = if (lead & 0xfc) == 0xfc {
                ((lead & 0x01) as u32, 5usize)
            } else if (lead & 0xf8) == 0xf8 {
                ((lead & 0x03) as u32, 4usize)
            } else if (lead & 0xf0) == 0xf0 {
                ((lead & 0x07) as u32, 3usize)
            } else if (lead & 0xe0) == 0xe0 {
                ((lead & 0x0f) as u32, 2usize)
            } else if (lead & 0xc0) == 0xc0 {
                ((lead & 0x1f) as u32, 1usize)
            } else {
                (lead as u32, 0usize)
            };

            for offset in 1..=remaining {
                let cont = bytes[cur + offset];
                a_char = (a_char << 6) | ((cont & 0x3f) as u32);
            }
            chars.push(a_char);
            cur += 1 + remaining;
        }

        Ok(Self { chars })
    }

    /// Decodes a NUL-terminated C byte buffer (`const char *`) up to the first
    /// `0x00` byte (or the end of the slice if no NUL is present).
    pub fn from_c_bytes(bytes: &[u8]) -> VlcResult<Self> {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Self::from_utf8_bytes(&bytes[..end])
    }

    /// Constructs a [`UString`] directly from a slice of Unicode codepoints.
    pub fn from_codepoints(codepoints: &[u32]) -> Self {
        Self {
            chars: codepoints.to_vec(),
        }
    }

    /// Builds a [`UString`] from a signed decimal integer (`UString::fromInt`).
    pub fn from_int(number: i32) -> Self {
        Self::from_utf8(&number.to_string())
    }

    /// Returns the Unicode codepoints slice (`UString::u_str()`).
    pub fn u_str(&self) -> &[u32] {
        &self.chars
    }

    /// Returns a NUL-terminated `Vec<u32>` matching C++ `m_pString[m_length] = 0`.
    pub fn u_str_nul(&self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.chars.len() + 1);
        out.extend_from_slice(&self.chars);
        out.push(0);
        out
    }

    /// Returns the number of Unicode characters (`UString::length()`).
    pub fn length(&self) -> u32 {
        self.chars.len() as u32
    }

    /// Returns the number of Unicode characters (`UString::size()`).
    pub fn size(&self) -> u32 {
        self.chars.len() as u32
    }

    /// Returns `true` if the string contains zero characters.
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// Converts the codepoints to a UTF-8 `String` (replacing any out-of-range
    /// or surrogate codepoints with `U+FFFD`).
    pub fn to_utf8(&self) -> String {
        self.chars
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }

    /// Appends `other` in place (`operator +=`).
    pub fn append(&mut self, other: &UString) {
        self.chars.extend_from_slice(&other.chars);
    }

    /// Returns a new [`UString`] containing `self` followed by `other` (`operator +`).
    pub fn concat(&self, other: &UString) -> UString {
        let mut chars = Vec::with_capacity(self.chars.len() + other.chars.len());
        chars.extend_from_slice(&self.chars);
        chars.extend_from_slice(&other.chars);
        UString { chars }
    }

    /// Searches for the first occurrence of `needle` starting at `position`.
    ///
    /// Returns the starting character index, or [`UString::NPOS`] if not found.
    pub fn find(&self, needle: &UString, position: u32) -> u32 {
        let start = position as usize;
        let hay_len = self.chars.len();
        let needle_len = needle.chars.len();
        if start > hay_len || needle_len > hay_len - start {
            return Self::NPOS;
        }
        for pos in start..=(hay_len - needle_len) {
            if self.chars[pos..pos + needle_len] == needle.chars[..] {
                return pos as u32;
            }
        }
        Self::NPOS
    }

    /// Searches for the first occurrence of UTF-8 `needle` starting at `position`.
    pub fn find_str(&self, needle: &str, position: u32) -> u32 {
        self.find(&UString::from_utf8(needle), position)
    }

    /// Replaces `n1` characters starting at `position` with `replacement`
    /// (`UString::replace`).
    pub fn replace(&mut self, position: u32, n1: u32, replacement: &UString) {
        let start = self.substr(0, position);
        let end = self.substr(position.saturating_add(n1), Self::NPOS);
        let mut chars =
            Vec::with_capacity(start.chars.len() + replacement.chars.len() + end.chars.len());
        chars.extend_from_slice(&start.chars);
        chars.extend_from_slice(&replacement.chars);
        chars.extend_from_slice(&end.chars);
        self.chars = chars;
    }

    /// Replaces `n1` characters starting at `position` with UTF-8 `replacement`.
    pub fn replace_str(&mut self, position: u32, n1: u32, replacement: &str) {
        self.replace(position, n1, &UString::from_utf8(replacement));
    }

    /// Returns a substring of at most `n` characters starting at `position`.
    ///
    /// Mirrors upstream `UString::substr`: returns an empty [`UString`] when
    /// `position > self.size()`.
    pub fn substr(&self, position: u32, n: u32) -> UString {
        self.try_substr(position, n).unwrap_or_default()
    }

    /// Checked variant of [`UString::substr`] returning [`VlcError::InvalidArg`]
    /// when `position > self.size()`.
    pub fn try_substr(&self, position: u32, n: u32) -> VlcResult<UString> {
        let start = position as usize;
        if start > self.chars.len() {
            return Err(VlcError::InvalidArg(format!(
                "invalid position {position} in UString::substr() (len={})",
                self.chars.len()
            )));
        }
        let available = self.chars.len() - start;
        let count = (n as usize).min(available);
        Ok(UString {
            chars: self.chars[start..start + count].to_vec(),
        })
    }
}

/// Determines the UTF-8 byte sequence length from a lead byte, matching
/// `ustring.cpp` (1..=6 bytes) while rejecting stray continuation bytes (`0x80..=0xBF`)
/// and invalid RFC 2279 prefix bytes (`0xFE`, `0xFF`).
fn utf8_sequence_len(lead: u8) -> VlcResult<usize> {
    if (lead & 0xfe) == 0xfe {
        Err(VlcError::InvalidArg(format!(
            "invalid UTF8 lead byte: 0x{lead:02x}"
        )))
    } else if (lead & 0xfc) == 0xfc {
        Ok(6)
    } else if (lead & 0xf8) == 0xf8 {
        Ok(5)
    } else if (lead & 0xf0) == 0xf0 {
        Ok(4)
    } else if (lead & 0xe0) == 0xe0 {
        Ok(3)
    } else if (lead & 0xc0) == 0xc0 {
        Ok(2)
    } else if (lead & 0x80) != 0 {
        Err(VlcError::InvalidArg(format!(
            "unexpected UTF8 continuation byte: 0x{lead:02x}"
        )))
    } else {
        Ok(1)
    }
}

impl From<&str> for UString {
    fn from(s: &str) -> Self {
        Self::from_utf8(s)
    }
}

impl From<String> for UString {
    fn from(s: String) -> Self {
        Self::from_utf8(&s)
    }
}

impl From<&[u32]> for UString {
    fn from(codepoints: &[u32]) -> Self {
        Self::from_codepoints(codepoints)
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_utf8())
    }
}

impl Add<&UString> for &UString {
    type Output = UString;

    fn add(self, rhs: &UString) -> UString {
        self.concat(rhs)
    }
}

impl Add<UString> for UString {
    type Output = UString;

    fn add(mut self, rhs: UString) -> UString {
        self.append(&rhs);
        self
    }
}

impl Add<&UString> for UString {
    type Output = UString;

    fn add(mut self, rhs: &UString) -> UString {
        self.append(rhs);
        self
    }
}

impl Add<&str> for UString {
    type Output = UString;

    fn add(mut self, rhs: &str) -> UString {
        self.append(&UString::from_utf8(rhs));
        self
    }
}

impl Add<&str> for &UString {
    type Output = UString;

    fn add(self, rhs: &str) -> UString {
        self.concat(&UString::from_utf8(rhs))
    }
}

impl AddAssign<&UString> for UString {
    fn add_assign(&mut self, rhs: &UString) {
        self.append(rhs);
    }
}

impl AddAssign<UString> for UString {
    fn add_assign(&mut self, rhs: UString) {
        self.append(&rhs);
    }
}

impl AddAssign<&str> for UString {
    fn add_assign(&mut self, rhs: &str) {
        self.append(&UString::from_utf8(rhs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_decoding_and_validation() {
        let sample = "Aé€𝄞";
        let u = UString::from_utf8_bytes(sample.as_bytes()).expect("valid UTF-8");
        assert_eq!(u.length(), 4);
        assert_eq!(u.size(), 4);
        assert_eq!(u.u_str(), &[0x41, 0xE9, 0x20AC, 0x1D11E]);
        assert_eq!(u.u_str_nul(), &[0x41, 0xE9, 0x20AC, 0x1D11E, 0]);
        assert_eq!(u.to_utf8(), sample);
        assert_eq!(u, UString::from_utf8(sample));

        // Legacy 5-byte / 6-byte sequences supported by upstream bit-unpacking
        let five_byte = [0xF8, 0x88, 0x80, 0x80, 0x81]; // 0x0020_0001
        let decoded5 = UString::from_utf8_bytes(&five_byte).expect("5-byte RFC2279");
        assert_eq!(decoded5.u_str(), &[0x0020_0001]);

        let six_byte = [0xFC, 0x84, 0x80, 0x80, 0x80, 0x82]; // 0x0400_0002
        let decoded6 = UString::from_utf8_bytes(&six_byte).expect("6-byte RFC2279");
        assert_eq!(decoded6.u_str(), &[0x0400_0002]);

        // NUL-terminated C buffer stops at first NUL, rejecting truncated seq before NUL
        let c_buf = b"hi\0ignored";
        assert_eq!(UString::from_c_bytes(c_buf).unwrap().to_utf8(), "hi");
        assert!(UString::from_c_bytes(&[0xE2, 0x82, 0x00]).is_err());

        // Truncated and malformed sequences must fail cleanly
        assert!(UString::from_utf8_bytes(&[0xE2, 0x82]).is_err());
        assert!(UString::from_utf8_bytes(&[0x80]).is_err());
        assert!(UString::from_utf8_bytes(&[0xC3, 0x28]).is_err());
    }

    #[test]
    fn comparisons_concat_and_from_int() {
        let a = UString::from_utf8("ab");
        let b = UString::from_utf8("abc");
        let c = UString::from_utf8("abd");
        assert!(a < b);
        assert!(b < c);
        assert!(a <= a && a >= a && b > a && a != b);

        let mut s = UString::from_utf8("VLC ");
        s += &UString::from_int(4);
        s += "!";
        assert_eq!(s.to_utf8(), "VLC 4!");
        assert_eq!((&UString::from_int(-42) + "px").to_utf8(), "-42px");
        assert_eq!(UString::from_int(0).to_utf8(), "0");
    }

    #[test]
    fn find_substr_and_replace_edge_cases() {
        let hay = UString::from_utf8("alpha-beta-alpha");
        assert_eq!(hay.find_str("alpha", 0), 0);
        assert_eq!(hay.find_str("alpha", 1), 11);
        assert_eq!(hay.find_str("gamma", 0), UString::NPOS);
        assert_eq!(hay.find_str("", 5), 5);
        assert_eq!(hay.find_str("", hay.size() + 1), UString::NPOS);
        assert_eq!(hay.find_str("a", UString::NPOS), UString::NPOS);

        assert_eq!(hay.substr(6, 4).to_utf8(), "beta");
        assert_eq!(hay.substr(11, UString::NPOS).to_utf8(), "alpha");
        assert_eq!(hay.substr(99, 3).to_utf8(), "");
        assert!(hay.try_substr(99, 3).is_err());

        let mut s = UString::from_utf8("abcdef");
        s.replace_str(2, 3, "XY");
        assert_eq!(s.to_utf8(), "abXYf");

        // Pure insert (n1 = 0) and replace beyond end
        s.replace_str(2, 0, "_");
        assert_eq!(s.to_utf8(), "ab_XYf");
        s.replace_str(100, 5, "!");
        assert_eq!(s.to_utf8(), "ab_XYf!");
    }
}
