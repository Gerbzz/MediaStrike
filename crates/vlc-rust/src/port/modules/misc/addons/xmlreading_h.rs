//! Pure-Rust port of `videolan/vlc` `modules/misc/addons/xmlreading.h`.
//!
//! Videolan.org's Addons XML readers helper.
//!
//! # Provenance & License
//! Ported from `modules/misc/addons/xmlreading.h` in `videolan/vlc`
//! (Copyright (C) 2014 VLC authors and VideoLAN), distributed under the
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;
use std::fmt;

/// Addon type constants matching `addon_type_t` in `include/vlc_addons.h`.
pub const ADDON_UNKNOWN: i32 = 0;
pub const ADDON_EXTENSION: i32 = 1;
pub const ADDON_PLAYLIST_PARSER: i32 = 2;
pub const ADDON_SERVICE_DISCOVERY: i32 = 3;
pub const ADDON_SKIN2: i32 = 4;
pub const ADDON_PLUGIN: i32 = 5;
pub const ADDON_INTERFACE: i32 = 6;
pub const ADDON_META: i32 = 7;
pub const ADDON_OTHER: i32 = 8;

/// Strongly typed addon classification matching `addon_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AddonType {
    #[default]
    Unknown = ADDON_UNKNOWN,
    Extension = ADDON_EXTENSION,
    PlaylistParser = ADDON_PLAYLIST_PARSER,
    ServiceDiscovery = ADDON_SERVICE_DISCOVERY,
    Skin2 = ADDON_SKIN2,
    Plugin = ADDON_PLUGIN,
    Interface = ADDON_INTERFACE,
    Meta = ADDON_META,
    Other = ADDON_OTHER,
}

impl AddonType {
    /// Converts a raw C `addon_type_t` integer discriminant into [`AddonType`].
    pub const fn from_i32(value: i32) -> Self {
        match value {
            ADDON_EXTENSION => Self::Extension,
            ADDON_PLAYLIST_PARSER => Self::PlaylistParser,
            ADDON_SERVICE_DISCOVERY => Self::ServiceDiscovery,
            ADDON_SKIN2 => Self::Skin2,
            ADDON_PLUGIN => Self::Plugin,
            ADDON_INTERFACE => Self::Interface,
            ADDON_META => Self::Meta,
            ADDON_OTHER => Self::Other,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer discriminant matching `addon_type_t`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Parses an XML addon type string into [`AddonType`], mirroring `ReadType()`.
    pub fn from_xml_str(value: &str) -> Self {
        match value {
            "playlist" => Self::PlaylistParser,
            "skin" => Self::Skin2,
            "discovery" => Self::ServiceDiscovery,
            "extension" => Self::Extension,
            "interface" => Self::Interface,
            "meta" => Self::Meta,
            _ => Self::Unknown,
        }
    }

    /// Returns the XML string representation, mirroring `getTypePsz()`.
    pub const fn as_xml_str(self) -> &'static str {
        match self {
            Self::PlaylistParser => "playlist",
            Self::Skin2 => "skin",
            Self::ServiceDiscovery => "discovery",
            Self::Extension => "extension",
            Self::Interface => "interface",
            Self::Meta => "meta",
            Self::Unknown | Self::Plugin | Self::Other => "unknown",
        }
    }
}

impl fmt::Display for AddonType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_xml_str())
    }
}

/// Port of upstream `ReadType(const char *value)`.
///
/// Maps an XML type attribute string to its `ADDON_*` integer constant.
pub fn read_type(value: &str) -> i32 {
    AddonType::from_xml_str(value).as_i32()
}

/// Port of upstream `getTypePsz(int i_type)`.
///
/// Maps an `ADDON_*` integer constant back to its XML string name.
pub const fn get_type_psz(i_type: i32) -> &'static str {
    AddonType::from_i32(i_type).as_xml_str()
}

/// Binding data type matching `data_pointer.e_type` in `xmlreading.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum XmlDataType {
    #[default]
    None = 0,
    String = 1,
    Integer = 2,
    Long = 3,
}

pub const TYPE_NONE: XmlDataType = XmlDataType::None;
pub const TYPE_STRING: XmlDataType = XmlDataType::String;
pub const TYPE_INTEGER: XmlDataType = XmlDataType::Integer;
pub const TYPE_LONG: XmlDataType = XmlDataType::Long;

/// Safe typed target reference corresponding to `data_pointer.u_data`.
#[derive(Debug, Default)]
pub enum XmlDataTarget<'a> {
    #[default]
    None,
    String(&'a mut Option<String>),
    Integer(&'a mut i32),
    Long(&'a mut i64),
}

/// Safe Rust equivalent of `data_pointer` and the `BINDNODE` helper macro.
///
/// Binds an XML element name (`p_node`) to a typed mutable destination slot so
/// subsequent `XML_READER_TEXT` text content can be parsed and stored cleanly.
#[derive(Debug, Default)]
pub struct XmlDataPointer<'a> {
    pub data_type: XmlDataType,
    pub target: XmlDataTarget<'a>,
}

impl<'a> XmlDataPointer<'a> {
    /// Creates an unbound `XmlDataPointer` initialized to `TYPE_NONE`.
    pub fn new() -> Self {
        Self {
            data_type: XmlDataType::None,
            target: XmlDataTarget::None,
        }
    }

    /// Resets the binding back to `TYPE_NONE` (unbound).
    pub fn reset(&mut self) {
        self.data_type = XmlDataType::None;
        self.target = XmlDataTarget::None;
    }

    /// Returns `true` when a destination field is currently bound.
    pub const fn is_bound(&self) -> bool {
        !matches!(self.data_type, XmlDataType::None)
    }

    /// Binds a string destination if `current_node == name` (`BINDNODE(..., TYPE_STRING)`).
    pub fn bind_string(
        &mut self,
        current_node: &str,
        name: &str,
        target: &'a mut Option<String>,
    ) -> bool {
        if current_node == name {
            self.data_type = XmlDataType::String;
            self.target = XmlDataTarget::String(target);
            true
        } else {
            false
        }
    }

    /// Binds a 32-bit integer destination if `current_node == name` (`BINDNODE(..., TYPE_INTEGER)`).
    pub fn bind_integer(
        &mut self,
        current_node: &str,
        name: &str,
        target: &'a mut i32,
    ) -> bool {
        if current_node == name {
            self.data_type = XmlDataType::Integer;
            self.target = XmlDataTarget::Integer(target);
            true
        } else {
            false
        }
    }

    /// Binds a 64-bit/long integer destination if `current_node == name` (`BINDNODE(..., TYPE_LONG)`).
    pub fn bind_long(
        &mut self,
        current_node: &str,
        name: &str,
        target: &'a mut i64,
    ) -> bool {
        if current_node == name {
            self.data_type = XmlDataType::Long;
            self.target = XmlDataTarget::Long(target);
            true
        } else {
            false
        }
    }

    /// Stores XML character text into the bound target, matching `XML_READER_TEXT` handling.
    ///
    /// Returns `Ok(true)` if a bound target was updated, `Ok(false)` if `TYPE_NONE`,
    /// or `Err(VlcError::BadVar)` if the internal target variant disagrees with `data_type`.
    pub fn apply_text(&mut self, text: &str) -> VlcResult<bool> {
        match (&mut self.target, self.data_type) {
            (XmlDataTarget::String(slot), XmlDataType::String) => {
                **slot = Some(text.to_owned());
                Ok(true)
            }
            (XmlDataTarget::Integer(slot), XmlDataType::Integer) => {
                **slot = parse_c_int(text);
                Ok(true)
            }
            (XmlDataTarget::Long(slot), XmlDataType::Long) => {
                **slot = parse_c_long(text);
                Ok(true)
            }
            (XmlDataTarget::None, XmlDataType::None) => Ok(false),
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Lifetime-free node binding tracker for streaming `STARTELEM` / `TEXT` / `ENDELEM` loops.
///
/// Useful when a caller dispatches across multiple struct fields without holding
/// long-lived `&mut` borrows across XML parser loop iterations.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XmlNodeBinding {
    active_node: Option<String>,
    data_type: XmlDataType,
}

impl XmlNodeBinding {
    /// Creates an unbound node tracker (`TYPE_NONE`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the active binding to `TYPE_NONE`.
    pub fn reset(&mut self) {
        self.active_node = None;
        self.data_type = XmlDataType::None;
    }

    /// Returns the currently bound [`XmlDataType`].
    pub const fn data_type(&self) -> XmlDataType {
        self.data_type
    }

    /// Returns the matched node name if bound.
    pub fn active_node(&self) -> Option<&str> {
        self.active_node.as_deref()
    }

    /// Matches `current_node == name` and records `data_type`, returning `true` on match.
    pub fn bind_node(&mut self, current_node: &str, name: &str, data_type: XmlDataType) -> bool {
        if current_node == name {
            self.active_node = Some(name.to_owned());
            self.data_type = data_type;
            true
        } else {
            false
        }
    }

    /// Returns `true` if currently bound to `name`.
    pub fn is_bound_to(&self, name: &str) -> bool {
        self.active_node.as_deref() == Some(name) && self.data_type != XmlDataType::None
    }
}

/// Parses an integer prefix with C `atol` semantics (leading whitespace, optional sign,
/// saturating on overflow, `0` when no digits are present).
pub fn parse_c_long(s: &str) -> i64 {
    let bytes = s.trim_start().as_bytes();
    if bytes.is_empty() {
        return 0;
    }
    let mut idx = 0usize;
    let mut negative = false;
    if bytes[idx] == b'-' {
        negative = true;
        idx += 1;
    } else if bytes[idx] == b'+' {
        idx += 1;
    }
    let start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == start {
        return 0;
    }
    let mut acc: i64 = 0;
    for &b in &bytes[start..idx] {
        let digit = (b - b'0') as i64;
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
    }
    acc
}

/// Parses an integer prefix with C `atoi` semantics (clamped to `i32` bounds).
pub fn parse_c_int(s: &str) -> i32 {
    parse_c_long(s).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_type_and_get_type_psz_roundtrip() {
        let cases = [
            ("playlist", ADDON_PLAYLIST_PARSER),
            ("skin", ADDON_SKIN2),
            ("discovery", ADDON_SERVICE_DISCOVERY),
            ("extension", ADDON_EXTENSION),
            ("interface", ADDON_INTERFACE),
            ("meta", ADDON_META),
            ("unknown", ADDON_UNKNOWN),
        ];

        for (name, expected_id) in cases {
            assert_eq!(read_type(name), expected_id);
            assert_eq!(get_type_psz(expected_id), name);
        }

        assert_eq!(read_type("nonexistent"), ADDON_UNKNOWN);
        assert_eq!(read_type(""), ADDON_UNKNOWN);
        assert_eq!(get_type_psz(ADDON_PLUGIN), "unknown");
        assert_eq!(get_type_psz(ADDON_OTHER), "unknown");
        assert_eq!(get_type_psz(999), "unknown");
    }

    #[test]
    fn data_pointer_binds_and_applies_text() {
        let mut filename: Option<String> = None;
        {
            let mut dp = XmlDataPointer::new();
            assert!(!dp.is_bound());
            assert_eq!(dp.apply_text("ignored"), Ok(false));

            assert!(!dp.bind_string("other", "resource", &mut filename));
            assert!(!dp.is_bound());
        }
        {
            let mut dp = XmlDataPointer::new();
            assert!(dp.bind_string("resource", "resource", &mut filename));
            assert!(dp.is_bound());
            assert_eq!(dp.data_type, TYPE_STRING);
            assert_eq!(dp.apply_text("scripts/my_addon.lua"), Ok(true));

            dp.reset();
            assert!(!dp.is_bound());
        }
        assert_eq!(filename.as_deref(), Some("scripts/my_addon.lua"));

        let mut score: i32 = -1;
        {
            let mut dp = XmlDataPointer::new();
            assert!(dp.bind_integer("score", "score", &mut score));
            assert_eq!(dp.data_type, TYPE_INTEGER);
            assert_eq!(dp.apply_text(" 450pts"), Ok(true));
        }
        assert_eq!(score, 450);

        let mut downloads: i64 = 0;
        {
            let mut dp = XmlDataPointer::new();
            assert!(dp.bind_long("downloads", "downloads", &mut downloads));
            assert_eq!(dp.data_type, TYPE_LONG);
            assert_eq!(dp.apply_text("123456789012"), Ok(true));
        }
        assert_eq!(downloads, 123_456_789_012);
    }

    #[test]
    fn node_binding_and_c_integer_parsing_edge_cases() {
        let mut binding = XmlNodeBinding::new();
        assert_eq!(binding.data_type(), TYPE_NONE);

        assert!(!binding.bind_node("author", "name", TYPE_STRING));
        assert!(binding.bind_node("author", "author", TYPE_STRING));
        assert!(binding.is_bound_to("author"));
        assert_eq!(binding.active_node(), Some("author"));

        binding.reset();
        assert_eq!(binding.data_type(), TYPE_NONE);
        assert_eq!(binding.active_node(), None);

        assert_eq!(parse_c_long(""), 0);
        assert_eq!(parse_c_long("   abc"), 0);
        assert_eq!(parse_c_long("  -42px"), -42);
        assert_eq!(parse_c_long("+99"), 99);
        assert_eq!(parse_c_long("-9223372036854775808"), i64::MIN);
        assert_eq!(parse_c_int("99999999999999"), i32::MAX);
    }
}
