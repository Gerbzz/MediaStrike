//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/ustring.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/ustring.hpp` (and companion `ustring.cpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VideoLAN VLC)

#![allow(dead_code)]

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, AddAssign};
use std::sync::Arc;

#[allow(unused_imports)]
use crate::prelude::*;

/// Reference-counted pointer to a [`UString`] (`typedef CountedPtr<UString> UStringPtr`).
pub type UStringPtr = Arc<UString>;

/// Unicode string class used by the `skins2` module (`class UString : public SkinObject`).
///
/// Internally stores Unicode code points as `u32` values (matching `uint32_t *m_pString`)
/// along with an optional opaque skin interface identifier from `SkinObject`.
#[derive(Debug, Clone, Default)]
pub struct UString {
    /// Unicode code points (`m_pString` / `m_length`).
    codepoints: Vec<u32>,
    /// Opaque `intf_thread_t*` identifier inherited from `SkinObject`.
    intf_id: usize,
}

impl UString {
    /// Sentinel value returned when a substring is not found (`UString::npos`).
    pub const NPOS: u32 = u32::MAX;

    /// Upstream lowercase alias for [`UString::NPOS`] (`static const uint32_t npos`).
    #[allow(non_upper_case_globals)]
    pub const npos: u32 = Self::NPOS;

    /// Create a new empty [`UString`].
    pub fn empty() -> Self {
        Self {
            codepoints: Vec::new(),
            intf_id: 0,
        }
    }

    /// Create a new Unicode string from a UTF-8 string slice (`UString(intf_thread_t *, const char *)`).
    pub fn new(utf8: &str) -> Self {
        Self::with_intf(0, utf8)
    }

    /// Create a new Unicode string associated with an interface handle from a UTF-8 string slice.
    pub fn with_intf(intf_id: usize, utf8: &str) -> Self {
        Self {
            codepoints: utf8.chars().map(|c| c as u32).collect(),
            intf_id,
        }
    }

    /// Create a new Unicode string from raw UTF-8 bytes, returning [`VlcError::InvalidArg`]
    /// if `bytes` is not valid UTF-8.
    pub fn try_from_utf8(bytes: &[u8]) -> VlcResult<Self> {
        let s = std::str::from_utf8(bytes)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF8 string: {e}")))?;
        Ok(Self::new(s))
    }

    /// Create a [`UString`] directly from a vector of Unicode code points.
    pub fn from_codepoints(codepoints: Vec<u32>) -> Self {
        Self {
            codepoints,
            intf_id: 0,
        }
    }

    /// Build a string from an integer (`static UString fromInt(intf_thread_t *pIntf, int number)`).
    pub fn from_int(number: i32) -> Self {
        Self::new(&number.to_string())
    }

    /// Build a string from an integer with an interface handle (`UString::fromInt`).
    pub fn from_int_with_intf(intf_id: usize, number: i32) -> Self {
        Self::with_intf(intf_id, &number.to_string())
    }

    /// Get the opaque interface handle inherited from `SkinObject::getIntf()`.
    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Get the underlying Unicode code points (`const uint32_t *u_str() const`).
    pub fn u_str(&self) -> &[u32] {
        &self.codepoints
    }

    /// Get the length of the string in Unicode characters (`uint32_t length() const`).
    pub fn length(&self) -> u32 {
        self.codepoints.len() as u32
    }

    /// Get the length of the string in Unicode characters (`uint32_t size() const`).
    pub fn size(&self) -> u32 {
        self.codepoints.len() as u32
    }

    /// Return `true` if the string has length 0.
    pub fn is_empty(&self) -> bool {
        self.codepoints.is_empty()
    }

    /// Convert the Unicode code points into a UTF-8 `String`.
    pub fn to_utf8(&self) -> String {
        self.codepoints
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }

    /// Append another [`UString`] in place (`operator +=`).
    pub fn push_ustring(&mut self, other: &UString) {
        self.codepoints.extend_from_slice(&other.codepoints);
    }

    /// Append a UTF-8 `&str` in place.
    pub fn push_str(&mut self, s: &str) {
        self.codepoints.extend(s.chars().map(|c| c as u32));
    }

    /// Concatenate this string with another [`UString`] (`operator +`).
    pub fn concat(&self, other: &UString) -> UString {
        let mut out = self.clone();
        out.push_ustring(other);
        out
    }

    /// Concatenate this string with a UTF-8 `&str` (`operator +(const char *)`).
    pub fn concat_str(&self, s: &str) -> UString {
        let mut out = self.clone();
        out.push_str(s);
        out
    }

    /// Search for the first occurrence of `needle` starting at `position`.
    ///
    /// Returns the character index of the first matching code point, or [`UString::NPOS`]
    /// if not found (`uint32_t find(const UString &str, uint32_t position = 0) const`).
    pub fn find(&self, needle: &UString, position: u32) -> u32 {
        let start = position as usize;
        let hay = &self.codepoints;
        let pat = &needle.codepoints;

        if start > hay.len() {
            return Self::NPOS;
        }
        if pat.is_empty() {
            return position;
        }
        if pat.len() > hay.len() - start {
            return Self::NPOS;
        }

        let last_start = hay.len() - pat.len();
        for pos in start..=last_start {
            if &hay[pos..pos + pat.len()] == pat.as_slice() {
                return pos as u32;
            }
        }

        Self::NPOS
    }

    /// Search for the first occurrence of a UTF-8 substring starting at `position`
    /// (`uint32_t find(const char *pString, uint32_t position = 0) const`).
    pub fn find_str(&self, needle: &str, position: u32) -> u32 {
        let tmp = UString::with_intf(self.intf_id, needle);
        self.find(&tmp, position)
    }

    /// Replace `n1` characters starting at `position` with `replacement`
    /// (`void replace(uint32_t position, uint32_t n1, const UString &str)`).
    pub fn replace(&mut self, position: u32, n1: u32, replacement: &UString) {
        let start = self.substr(0, position);
        let end_pos = position.saturating_add(n1);
        let end = if end_pos <= self.size() {
            self.substr(end_pos, Self::NPOS)
        } else {
            UString::with_intf(self.intf_id, "")
        };
        let mut combined = start;
        combined.push_ustring(replacement);
        combined.push_ustring(&end);
        self.codepoints = combined.codepoints;
    }

    /// Replace `n1` characters starting at `position` with a UTF-8 `&str`
    /// (`void replace(uint32_t position, uint32_t n1, const char *pString)`).
    pub fn replace_str(&mut self, position: u32, n1: u32, replacement: &str) {
        let tmp = UString::with_intf(self.intf_id, replacement);
        self.replace(position, n1, &tmp);
    }

    /// Return a substring containing at most `n` characters starting at `position`
    /// (`UString substr(uint32_t position = 0, uint32_t n = npos) const`).
    ///
    /// If `position > self.size()`, returns an empty string matching upstream behavior.
    pub fn substr(&self, position: u32, n: u32) -> UString {
        let pos = position as usize;
        if pos > self.codepoints.len() {
            return UString::with_intf(self.intf_id, "");
        }
        let avail = self.codepoints.len() - pos;
        let count = (n as usize).min(avail);
        UString {
            codepoints: self.codepoints[pos..pos + count].to_vec(),
            intf_id: self.intf_id,
        }
    }

    /// Checked variant of [`UString::substr`] returning [`VlcError::InvalidArg`]
    /// when `position > self.size()`.
    pub fn try_substr(&self, position: u32, n: u32) -> VlcResult<UString> {
        if (position as usize) > self.codepoints.len() {
            return Err(VlcError::InvalidArg(format!(
                "invalid position {position} in UString::substr() (len={})",
                self.codepoints.len()
            )));
        }
        Ok(self.substr(position, n))
    }
}

impl PartialEq for UString {
    fn eq(&self, other: &Self) -> bool {
        self.codepoints == other.codepoints
    }
}

impl Eq for UString {}

impl PartialOrd for UString {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for UString {
    fn cmp(&self, other: &Self) -> Ordering {
        self.codepoints.cmp(&other.codepoints)
    }
}

impl Add<&UString> for &UString {
    type Output = UString;

    fn add(self, rhs: &UString) -> Self::Output {
        self.concat(rhs)
    }
}

impl Add<UString> for UString {
    type Output = UString;

    fn add(mut self, rhs: UString) -> Self::Output {
        self.push_ustring(&rhs);
        self
    }
}

impl Add<&str> for &UString {
    type Output = UString;

    fn add(self, rhs: &str) -> Self::Output {
        self.concat_str(rhs)
    }
}

impl Add<&str> for UString {
    type Output = UString;

    fn add(mut self, rhs: &str) -> Self::Output {
        self.push_str(rhs);
        self
    }
}

impl AddAssign<&UString> for UString {
    fn add_assign(&mut self, rhs: &UString) {
        self.push_ustring(rhs);
    }
}

impl AddAssign<&str> for UString {
    fn add_assign(&mut self, rhs: &str) {
        self.push_str(rhs);
    }
}

impl From<&str> for UString {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for UString {
    fn from(s: String) -> Self {
        Self::new(&s)
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_utf8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_construction_length_and_roundtrip() {
        let s = UString::new("VLC 🎬 café");
        assert_eq!(s.length(), 10);
        assert_eq!(s.size(), 10);
        assert_eq!(s.u_str()[4], '🎬' as u32);
        assert_eq!(s.to_utf8(), "VLC 🎬 café");

        let invalid = UString::try_from_utf8(&[0xff, 0xfe]);
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn ordering_concat_and_from_int() {
        let a = UString::new("alpha");
        let b = UString::new("alphabet");
        assert!(a < b);
        assert!(b > a);
        assert_eq!(a, UString::from("alpha"));

        let mut c = &a + "bet";
        assert_eq!(c, b);
        c += "!";
        assert_eq!(c.to_utf8(), "alphabet!");

        assert_eq!(UString::from_int(-42).to_utf8(), "-42");
    }

    #[test]
    fn find_substr_and_replace() {
        let mut s = UString::new("hello 🌍 world");
        assert_eq!(s.find_str("🌍", 0), 6);
        assert_eq!(s.find_str("🌍", 7), UString::NPOS);
        assert_eq!(s.find_str("", 3), 3);

        assert_eq!(s.substr(6, 1).to_utf8(), "🌍");
        assert_eq!(s.substr(99, 5).to_utf8(), "");
        assert!(s.try_substr(99, 1).is_err());

        s.replace_str(6, 1, "rust");
        assert_eq!(s.to_utf8(), "hello rust world");

        let ptr: UStringPtr = Arc::new(s);
        assert_eq!(ptr.size(), 16);
    }
}
