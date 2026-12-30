//! Pure-Rust port of `modules/text_renderer/freetype/fonts/win32.c` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/text_renderer/freetype/fonts/win32.c`
//! - Copyright (C) 2002 - 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements Win32 font discovery helpers: registry font-name-to-file matching,
//! concatenated TTC family index resolution, SFNT `name` table parsing for English
//! full names, SystemLink `REG_MULTI_SZ` parsing, GDI font enumeration callbacks,
//! Windows Fonts directory path construction, and progressive Uniscribe fallback caching.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Windows registry key storing installed font face names and filenames.
pub const FONT_DIR_NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";

/// Windows registry key storing linked fallback fonts (`REG_MULTI_SZ`).
pub const FONT_LINKING_NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontLink\SystemLink";

/// Directory separator on Windows (`DIR_SEP` / `DIR_SEP_CHAR`).
pub const DIR_SEP_CHAR: char = '\\';
pub const DIR_SEP: &str = "\\";

/// Font style flags mirrored from `platform_fonts.h`.
pub const VLC_FONT_FLAG_BOLD: u32 = 1 << 0;
pub const VLC_FONT_FLAG_ITALIC: u32 = 1 << 1;

/// Win32 GDI constants used during enumeration and Uniscribe metafile inspection.
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: u8 = 1;
pub const RASTER_FONTTYPE: u32 = 0x0001;
pub const LF_FACESIZE: usize = 32;
pub const LF_FULLFACESIZE: usize = 64;
pub const EMR_EXTCREATEFONTINDIRECTW: u32 = 82;

/// OpenType/TrueType `name` table tag (`'name'`).
pub const SFNT_NAME_TAG: u32 = u32::from_be_bytes(*b"name");

/// Microsoft platform, Unicode BMP encoding, Full font name, US English (`0x0409`).
pub const SFNT_PLATFORM_MICROSOFT: u16 = 3;
pub const SFNT_ENCODING_UNICODE_BMP: u16 = 1;
pub const SFNT_NAME_ID_FULL_NAME: u16 = 4;
pub const SFNT_LANG_EN_US: u16 = 0x0409;

/// UTF-8 link icon prefix (`"\xF0\x9F\x94\x97"` / U+1F517) used in `fontlinking_map`.
pub const LINKED_FAMILY_PREFIX: &str = "\u{1F517}";

/// Unicode codepoint type (`uni_char_t`).
pub type UniChar = u32;

/// Representation of a single font face (`vlc_font_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFont {
    pub fontfile: String,
    pub index: i32,
    pub flags: u32,
}

impl VlcFont {
    /// Creates a new font descriptor (`NewFont`).
    pub fn new(fontfile: impl Into<String>, index: i32, flags: u32) -> Self {
        Self {
            fontfile: fontfile.into(),
            index,
            flags,
        }
    }
}

/// Representation of a font family and its associated faces (`vlc_family_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<VlcFont>,
}

impl VlcFamily {
    /// Creates a new family (`NewFamily`).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fonts: Vec::new(),
        }
    }

    /// Appends a font face to this family.
    pub fn push_font(&mut self, font: VlcFont) {
        self.fonts.push(font);
    }
}

/// Decoded SFNT `name` table record (`FT_SfntName`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SfntName<'a> {
    pub platform_id: u16,
    pub encoding_id: u16,
    pub language_id: u16,
    pub name_id: u16,
    pub string: &'a [u8],
}

/// Logical font enumeration payload (`ENUMLOGFONTEXW` + `EnumFontCallback` type flags).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32EnumFont {
    pub elf_full_name: String,
    pub lf_face_name: String,
    pub lf_weight: i32,
    pub lf_italic: u8,
    pub lf_charset: u8,
    pub font_type: u32,
    pub sfnt_name_table: Option<Vec<u8>>,
}

impl Default for Win32EnumFont {
    fn default() -> Self {
        Self {
            elf_full_name: String::new(),
            lf_face_name: String::new(),
            lf_weight: 400,
            lf_italic: 0,
            lf_charset: DEFAULT_CHARSET,
            font_type: 0,
            sfnt_name_table: None,
        }
    }
}

/// Trims leading and trailing ASCII space (`' '`) characters, mirroring `Trim()` in `win32.c`.
pub fn trim_spaces(text: &str) -> &str {
    text.trim_matches(' ')
}

/// Strips any trailing `(...)` font format qualifier such as `" (TrueType)"` from a registry
/// value name, matching `GetFileFontByName()` (`if (s != NULL && s != psz_value) s[-1] = '\0'`).
pub fn strip_font_type_suffix(value_name: &str) -> &str {
    match value_name.find('(') {
        Some(idx) if idx > 0 && value_name.is_char_boundary(idx - 1) => &value_name[..idx - 1],
        Some(idx) if idx > 0 => &value_name[..idx],
        _ => value_name,
    }
}

/// Resolves the 0-based sub-font index of `needle` within an `'&'`-separated registry font
/// title (`ConcatenatedIndex` in `win32.c`), performing ASCII case-insensitive comparison.
pub fn concatenated_index(haystack: &str, needle: &str) -> Option<usize> {
    for (idx, part) in haystack.split('&').enumerate() {
        let family = trim_spaces(part);
        if family.eq_ignore_ascii_case(needle) {
            return Some(idx);
        }
    }
    None
}

/// Reads a big-endian `u16` at `offset` (`U16_AT`).
fn read_be_u16(bytes: &[u8], offset: usize) -> VlcResult<u16> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| VlcError::Generic("SFNT table truncated reading u16".into()))?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

/// Parses a single 12-byte SFNT `NameRecord` (`GetSfntNameEntry`).
pub fn get_sfnt_name_entry<'a>(
    name_data: &[u8],
    storage: &'a [u8],
) -> VlcResult<SfntName<'a>> {
    if name_data.len() < 12 {
        return Err(VlcError::Generic("SFNT name record shorter than 12 bytes".into()));
    }

    let string_len = usize::from(read_be_u16(name_data, 8)?);
    let string_offset = usize::from(read_be_u16(name_data, 10)?);
    if string_len == 0 {
        return Err(VlcError::Generic("empty SFNT name entry".into()));
    }

    let end = string_offset
        .checked_add(string_len)
        .ok_or_else(|| VlcError::Generic("SFNT string offset overflow".into()))?;
    let string = storage
        .get(string_offset..end)
        .ok_or_else(|| VlcError::Generic("SFNT name string out of table bounds".into()))?;

    Ok(SfntName {
        platform_id: read_be_u16(name_data, 0)?,
        encoding_id: read_be_u16(name_data, 2)?,
        language_id: read_be_u16(name_data, 4)?,
        name_id: read_be_u16(name_data, 6)?,
        string,
    })
}

/// Searches an SFNT `name` table for the matching `(platform_id, encoding_id, name_id, language_id)`
/// record and returns its raw string bytes (`GetSfntNameString`).
pub fn get_sfnt_name_string(
    table: &[u8],
    platform_id: u16,
    encoding_id: u16,
    name_id: u16,
    language_id: u16,
) -> VlcResult<&[u8]> {
    if table.len() < 6 {
        return Err(VlcError::Generic("SFNT name table header too short".into()));
    }

    let name_count = usize::from(read_be_u16(table, 2)?);
    let storage_offset = usize::from(read_be_u16(table, 4)?);
    let storage = table
        .get(storage_offset..)
        .ok_or_else(|| VlcError::Generic("SFNT storage offset out of bounds".into()))?;
    let names = &table[6..];
    const ENTRY_SIZE: usize = 12;

    for i in 0..name_count {
        let entry_start = i * ENTRY_SIZE;
        let entry_slice = names
            .get(entry_start..entry_start + ENTRY_SIZE)
            .ok_or_else(|| VlcError::Generic("SFNT name records truncated".into()))?;
        let sfnt_name = get_sfnt_name_entry(entry_slice, storage)?;

        if sfnt_name.platform_id == platform_id
            && sfnt_name.encoding_id == encoding_id
            && sfnt_name.name_id == name_id
            && sfnt_name.language_id == language_id
        {
            return Ok(sfnt_name.string);
        }
    }

    Err(VlcError::NotFound("matching SFNT name record not found".into()))
}

/// Decodes a UTF-16BE SFNT name payload into a Rust `String`.
pub fn decode_sfnt_utf16be(raw: &[u8]) -> VlcResult<String> {
    if raw.len() % 2 != 0 {
        return Err(VlcError::Generic("odd byte count in UTF-16BE SFNT string".into()));
    }
    let units: Vec<u16> = raw
        .chunks_exact(2)
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units)
        .map_err(|_| VlcError::Generic("invalid UTF-16BE sequence in SFNT name".into()))
}

/// Extracts the English full font name from a raw SFNT `name` table (`GetFullEnglishName`).
pub fn get_full_english_name_from_sfnt(table: &[u8]) -> VlcResult<String> {
    let raw = get_sfnt_name_string(
        table,
        SFNT_PLATFORM_MICROSOFT,
        SFNT_ENCODING_UNICODE_BMP,
        SFNT_NAME_ID_FULL_NAME,
        SFNT_LANG_EN_US,
    )?;
    decode_sfnt_utf16be(raw)
}

/// Parses a Windows `FontLink\SystemLink` `REG_MULTI_SZ` UTF-16 buffer into linked family
/// names, matching the comma-split loop in `AddLinkedFonts()`.
pub fn parse_system_link_multi_sz(utf16_words: &[u16]) -> Vec<String> {
    let mut linked_families = Vec::new();
    let mut start = 0usize;

    for (i, &word) in utf16_words.iter().enumerate() {
        if word == 0 {
            if i > start {
                let segment = &utf16_words[start..i];
                // Mirror `for (DWORD j = start + 1; j < i; j++)`: skip index 0 before comma.
                if let Some(comma_pos) = segment.iter().skip(1).position(|&w| w == u16::from(b',')) {
                    let family_slice = &segment[comma_pos + 2..];
                    if !family_slice.is_empty() {
                        let family_name = String::from_utf16_lossy(family_slice);
                        linked_families.push(family_name);
                    }
                }
            }
            start = i + 1;
        }
    }

    linked_families
}

/// Parses a single `SystemLink` string entry (e.g. `"MSGOTHIC.TTC,MS UI Gothic"`) into its
/// linked family name (`AddLinkedFonts`).
pub fn parse_system_link_entry(entry: &str) -> Option<&str> {
    let mut chars = entry.char_indices();
    let _first = chars.next()?;
    for (idx, ch) in chars {
        if ch == ',' {
            let rest = &entry[idx + 1..];
            if !rest.is_empty() {
                return Some(rest);
            }
            return None;
        }
    }
    None
}

/// Checks whether a filename already contains a path separator (`strchr(psz_filename, DIR_SEP_CHAR)`).
pub fn has_dir_sep(path: &str) -> bool {
    path.contains(DIR_SEP_CHAR)
}

/// Constructs a font file path rooted inside the Windows Fonts directory (`MakeFilePath`).
pub fn make_file_path(windows_fonts_dir: Option<&str>, filename: &str) -> String {
    let base = windows_fonts_dir.unwrap_or("");
    format!("{base}{DIR_SEP}{filename}")
}

/// Abstraction over Win32 GDI, Registry, and Uniscribe queries so the font selector operates in
/// pure safe Rust while preserving the exact behavior of `win32.c`.
pub trait Win32FontSystem {
    /// Returns the Windows Fonts folder path (`GetWindowsFontPath`).
    fn windows_font_path(&self) -> Option<&str>;

    /// Iterates `(registry_value_name, font_filename)` pairs from `FONT_DIR_NT`.
    fn registry_fonts(&self) -> Vec<(&str, &str)>;

    /// Enumerates GDI font records matching `face_name` (`EnumFontFamiliesExW`).
    fn enum_font_families(&self, face_name: &str) -> Vec<Win32EnumFont>;

    /// Queries `FONT_LINKING_NT` entries for `family_name` (`AddLinkedFonts`).
    fn system_link_families(&self, family_name: &str) -> Vec<String>;

    /// Returns whether `font` supports `codepoint` (`SearchFallbacks` -> `CheckFace`).
    fn font_supports_codepoint(&self, font: &VlcFont, codepoint: UniChar) -> bool;

    /// Performs the Uniscribe metafile fallback lookup (`UniscribeFallback`), returning a
    /// lowercased family name if Uniscribe selects a fallback font for `codepoint`.
    fn uniscribe_fallback(&self, lcname: &str, codepoint: UniChar) -> Option<String>;
}

/// Deterministic in-memory Win32 font environment for testing and offline font resolution.
#[derive(Debug, Default, Clone)]
pub struct InMemoryWin32System {
    pub fonts_dir: Option<String>,
    pub registry: Vec<(String, String)>,
    pub gdi_families: HashMap<String, Vec<Win32EnumFont>>,
    pub system_links: HashMap<String, Vec<String>>,
    pub glyph_coverage: HashMap<String, HashSet<UniChar>>,
    pub uniscribe_rules: HashMap<(String, UniChar), String>,
}

impl InMemoryWin32System {
    pub fn new(fonts_dir: impl Into<String>) -> Self {
        Self {
            fonts_dir: Some(fonts_dir.into()),
            ..Self::default()
        }
    }
}

impl Win32FontSystem for InMemoryWin32System {
    fn windows_font_path(&self) -> Option<&str> {
        self.fonts_dir.as_deref()
    }

    fn registry_fonts(&self) -> Vec<(&str, &str)> {
        self.registry
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    }

    fn enum_font_families(&self, face_name: &str) -> Vec<Win32EnumFont> {
        let key = face_name.to_ascii_lowercase();
        self.gdi_families
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    fn system_link_families(&self, family_name: &str) -> Vec<String> {
        let key = family_name.to_ascii_lowercase();
        self.system_links
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    fn font_supports_codepoint(&self, font: &VlcFont, codepoint: UniChar) -> bool {
        self.glyph_coverage
            .get(&font.fontfile)
            .is_some_and(|set| set.contains(&codepoint))
    }

    fn uniscribe_fallback(&self, lcname: &str, codepoint: UniChar) -> Option<String> {
        self.uniscribe_rules
            .get(&(lcname.to_ascii_lowercase(), codepoint))
            .map(|s| s.to_ascii_lowercase())
    }
}

/// Pure-Rust Win32 font selector state mirroring `vlc_font_select_t` fields used by `win32.c`.
#[derive(Debug, Default)]
pub struct Win32FontSelector<S: Win32FontSystem> {
    pub system: S,
    pub families: Vec<VlcFamily>,
    pub family_map: HashMap<String, usize>,
    pub fallback_map: HashMap<String, Vec<VlcFamily>>,
    pub fontlinking_map: HashMap<String, VlcFamily>,
}

impl<S: Win32FontSystem> Win32FontSelector<S> {
    pub fn new(system: S) -> Self {
        Self {
            system,
            families: Vec::new(),
            family_map: HashMap::new(),
            fallback_map: HashMap::new(),
            fontlinking_map: HashMap::new(),
        }
    }

    /// Looks up a font filename and TTC sub-index in the Windows registry (`GetFileFontByName`).
    pub fn get_file_font_by_name(&self, font_name: &str) -> VlcResult<(String, i32)> {
        for (value_name, file_data) in self.system.registry_fonts() {
            let trimmed_value = strip_font_type_suffix(value_name);
            if let Some(idx) = concatenated_index(trimmed_value, font_name) {
                let index = i32::try_from(idx)
                    .map_err(|_| VlcError::Generic("font index overflow".into()))?;
                return Ok((file_data.to_string(), index));
            }
        }
        Err(VlcError::NotFound(format!(
            "font '{font_name}' not found in registry"
        )))
    }

    /// Resolves a font file path using `MakeFilePath` when the filename has no directory separator.
    pub fn resolve_font_path(&self, filename: &str) -> String {
        if has_dir_sep(filename) {
            filename.to_string()
        } else {
            make_file_path(self.system.windows_font_path(), filename)
        }
    }

    /// Processes a sequence of enumerated GDI fonts for `family`, deduplicating consecutive
    /// `elf_full_name` values, skipping raster fonts, and falling back to SFNT English names
    /// (`EnumFontCallback` / `FillLinkedFontsForFamily`).
    fn fill_family_from_gdi(&self, face_name: &str, family: &mut VlcFamily) {
        let mut prev_full_name = String::new();

        for item in self.system.enum_font_families(face_name) {
            if (item.font_type & RASTER_FONTTYPE) != 0 {
                continue;
            }
            if prev_full_name == item.elf_full_name {
                continue;
            }
            prev_full_name.clone_from(&item.elf_full_name);

            let mut flags = 0u32;
            if item.lf_weight >= FW_BOLD {
                flags |= VLC_FONT_FLAG_BOLD;
            }
            if item.lf_italic != 0 {
                flags |= VLC_FONT_FLAG_ITALIC;
            }

            let resolved = match self.get_file_font_by_name(&item.elf_full_name) {
                Ok(found) => found,
                Err(_) => {
                    let Some(sfnt_table) = item.sfnt_name_table.as_deref() else {
                        continue;
                    };
                    let Ok(english_name) = get_full_english_name_from_sfnt(sfnt_table) else {
                        continue;
                    };
                    let Ok(found) = self.get_file_font_by_name(&english_name) else {
                        continue;
                    };
                    found
                }
            };

            let fontfile = self.resolve_font_path(&resolved.0);
            family.push_font(VlcFont::new(fontfile, resolved.1, flags));
        }
    }

    /// Populates linked fallback fonts from `FONT_LINKING_NT` (`AddLinkedFonts`).
    fn add_linked_fonts(&self, family_name: &str, family: &mut VlcFamily) {
        for linked_face in self.system.system_link_families(family_name) {
            let face_name = parse_system_link_entry(&linked_face).unwrap_or(&linked_face);
            self.fill_family_from_gdi(face_name, family);
        }
    }

    /// Retrieves or builds the font family for `lcname` (`Win32_GetFamily`).
    pub fn win32_get_family(&mut self, lcname: &str) -> VlcResult<&VlcFamily> {
        if let Some(&idx) = self.family_map.get(lcname) {
            return Ok(&self.families[idx]);
        }

        let mut family = VlcFamily::new(lcname);
        self.fill_family_from_gdi(lcname, &mut family);

        let idx = self.families.len();
        self.families.push(family);
        self.family_map.insert(lcname.to_string(), idx);
        Ok(&self.families[idx])
    }

    /// Searches a fallback list for the first family containing a font that supports `codepoint`
    /// (`SearchFallbacks`).
    fn search_fallbacks<'a>(
        &self,
        fallbacks: &'a [VlcFamily],
        codepoint: UniChar,
    ) -> Option<&'a VlcFamily> {
        for fb in fallbacks {
            if let Some(master_idx) = self.family_map.get(&fb.name) {
                let master = &self.families[*master_idx];
                if master
                    .fonts
                    .iter()
                    .any(|f| self.system.font_supports_codepoint(f, codepoint))
                {
                    return Some(fb);
                }
            } else if fb
                .fonts
                .iter()
                .any(|f| self.system.font_supports_codepoint(f, codepoint))
            {
                return Some(fb);
            }
        }
        None
    }

    /// Progressively discovers and caches a fallback family for `(lcname, codepoint)` using
    /// Uniscribe and `SystemLink` font linking (`Win32_GetFallbacks`).
    pub fn win32_get_fallbacks(
        &mut self,
        lcname: &str,
        codepoint: UniChar,
    ) -> VlcResult<Option<VlcFamily>> {
        if let Some(existing) = self.fallback_map.get(lcname) {
            if let Some(found) = self.search_fallbacks(existing, codepoint) {
                return Ok(Some(found.clone()));
            }
        }

        let Some(uniscribe) = self.system.uniscribe_fallback(lcname, codepoint) else {
            return Ok(None);
        };

        if let Some(existing) = self.fallback_map.get(lcname) {
            if existing
                .iter()
                .any(|f| f.name.eq_ignore_ascii_case(&uniscribe))
            {
                return Ok(None);
            }
        }

        self.win32_get_family(&uniscribe)?;

        let family = VlcFamily::new(&uniscribe);
        let link_name = format!("{LINKED_FAMILY_PREFIX}{uniscribe}");
        let mut with_linked = VlcFamily::new(&link_name);
        self.add_linked_fonts(&uniscribe, &mut with_linked);
        self.fontlinking_map
            .insert(link_name, with_linked.clone());

        let list = self.fallback_map.entry(lcname.to_string()).or_default();
        list.push(family.clone());
        list.push(with_linked);

        Ok(Some(family))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sfnt_name_table(
        platform_id: u16,
        encoding_id: u16,
        language_id: u16,
        name_id: u16,
        text: &str,
    ) -> Vec<u8> {
        let mut utf16_bytes = Vec::new();
        for unit in text.encode_utf16() {
            utf16_bytes.extend_from_slice(&unit.to_be_bytes());
        }

        let storage_offset: u16 = 6 + 12;
        let mut table = Vec::with_capacity(usize::from(storage_offset) + utf16_bytes.len());
        table.extend_from_slice(&0u16.to_be_bytes()); // format = 0
        table.extend_from_slice(&1u16.to_be_bytes()); // count = 1
        table.extend_from_slice(&storage_offset.to_be_bytes());

        table.extend_from_slice(&platform_id.to_be_bytes());
        table.extend_from_slice(&encoding_id.to_be_bytes());
        table.extend_from_slice(&language_id.to_be_bytes());
        table.extend_from_slice(&name_id.to_be_bytes());
        table.extend_from_slice(&(utf16_bytes.len() as u16).to_be_bytes());
        table.extend_from_slice(&0u16.to_be_bytes()); // offset inside storage

        table.extend_from_slice(&utf16_bytes);
        table
    }

    #[test]
    fn registry_concatenated_index_and_suffix_stripping() {
        let raw = "Cambria & Cambria Math (TrueType)";
        let stripped = strip_font_type_suffix(raw);
        assert_eq!(stripped, "Cambria & Cambria Math");
        assert_eq!(concatenated_index(stripped, "cambria"), Some(0));
        assert_eq!(concatenated_index(stripped, "Cambria Math"), Some(1));
        assert_eq!(concatenated_index(stripped, "Arial"), None);
    }

    #[test]
    fn sfnt_english_full_name_decoding_and_bounds_check() {
        let table = build_sfnt_name_table(
            SFNT_PLATFORM_MICROSOFT,
            SFNT_ENCODING_UNICODE_BMP,
            SFNT_LANG_EN_US,
            SFNT_NAME_ID_FULL_NAME,
            "MS Gothic Bold",
        );
        let decoded = get_full_english_name_from_sfnt(&table).expect("should decode SFNT name");
        assert_eq!(decoded, "MS Gothic Bold");

        // Truncated storage must return an error cleanly rather than panicking.
        let truncated = &table[..table.len() - 3];
        assert!(get_full_english_name_from_sfnt(truncated).is_err());
    }

    #[test]
    fn system_link_multi_sz_parsing() {
        let entry1: Vec<u16> = "MSGOTHIC.TTC,MS UI Gothic".encode_utf16().collect();
        let entry2: Vec<u16> = "MINGLIU.TTC,PMingLiU".encode_utf16().collect();
        let mut multi_sz = Vec::new();
        multi_sz.extend_from_slice(&entry1);
        multi_sz.push(0);
        multi_sz.extend_from_slice(&entry2);
        multi_sz.push(0);
        multi_sz.push(0);

        let parsed = parse_system_link_multi_sz(&multi_sz);
        assert_eq!(parsed, vec!["MS UI Gothic", "PMingLiU"]);
    }

    #[test]
    fn enum_callback_dedup_english_fallback_and_uniscribe_linking() {
        let mut sys = InMemoryWin32System::new(r"C:\Windows\Fonts");
        sys.registry.push((
            "Arial Bold (TrueType)".into(),
            "arialbd.ttf".into(),
        ));
        sys.registry.push((
            "MS UI Gothic & MS Gothic (TrueType)".into(),
            "msgothic.ttc".into(),
        ));
        sys.registry.push((
            "Yu Gothic Regular (TrueType)".into(),
            r"D:\CustomFonts\YuGothR.ttc".into(),
        ));

        let sfnt_table = build_sfnt_name_table(
            SFNT_PLATFORM_MICROSOFT,
            SFNT_ENCODING_UNICODE_BMP,
            SFNT_LANG_EN_US,
            SFNT_NAME_ID_FULL_NAME,
            "MS Gothic",
        );

        sys.gdi_families.insert(
            "arial".into(),
            vec![
                Win32EnumFont {
                    elf_full_name: "Arial Raster".into(),
                    lf_weight: 400,
                    font_type: RASTER_FONTTYPE,
                    ..Default::default()
                },
                Win32EnumFont {
                    elf_full_name: "Arial Bold".into(),
                    lf_weight: FW_BOLD,
                    lf_italic: 1,
                    ..Default::default()
                },
                // Duplicate script callback entry with identical elf_full_name.
                Win32EnumFont {
                    elf_full_name: "Arial Bold".into(),
                    lf_weight: FW_BOLD,
                    lf_italic: 1,
                    ..Default::default()
                },
            ],
        );

        // Localized GDI name misses registry directly, resolves via SFNT English name.
        sys.gdi_families.insert(
            "ms gothic".into(),
            vec![Win32EnumFont {
                elf_full_name: "ＭＳ ゴシック".into(),
                lf_weight: 400,
                sfnt_name_table: Some(sfnt_table),
                ..Default::default()
            }],
        );
        sys.gdi_families.insert(
            "yu gothic".into(),
            vec![Win32EnumFont {
                elf_full_name: "Yu Gothic Regular".into(),
                lf_weight: 400,
                ..Default::default()
            }],
        );

        sys.system_links.insert(
            "ms gothic".into(),
            vec!["YuGothR.ttc,Yu Gothic".into()],
        );
        sys.uniscribe_rules
            .insert(("arial".into(), 0x3042), "ms gothic".into());
        sys.glyph_coverage
            .insert(r"C:\Windows\Fonts\msgothic.ttc".into(), [0x3042].into());

        let mut selector = Win32FontSelector::new(sys);
        let arial = selector.win32_get_family("arial").unwrap().clone();
        assert_eq!(arial.fonts.len(), 1);
        assert_eq!(arial.fonts[0].fontfile, r"C:\Windows\Fonts\arialbd.ttf");
        assert_eq!(
            arial.fonts[0].flags,
            VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC
        );

        let fb = selector
            .win32_get_fallbacks("arial", 0x3042)
            .unwrap()
            .expect("expected Uniscribe fallback");
        assert_eq!(fb.name, "ms gothic");

        let linked_key = format!("{LINKED_FAMILY_PREFIX}ms gothic");
        let linked = selector
            .fontlinking_map
            .get(&linked_key)
            .expect("linked family should be registered");
        assert_eq!(linked.fonts.len(), 1);
        assert_eq!(linked.fonts[0].fontfile, r"D:\CustomFonts\YuGothR.ttc");

        // Second lookup for the same codepoint hits the cached fallback list.
        let cached_fb = selector
            .win32_get_fallbacks("arial", 0x3042)
            .unwrap()
            .expect("expected cached fallback");
        assert_eq!(cached_fb.name, "ms gothic");
    }
}
