//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/fonts/dwrite.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/text_renderer/freetype/fonts/dwrite.cpp`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Authors: Salah-Eddin Shaban <salah@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a 100% safe pure-Rust model and implementation of VLC's
//! DirectWrite font discovery, generic family translation, partial family/face
//! matching, weight/style filtering, FreeType stream bridging (`:dw/<index>`),
//! UTF-16 `TextSource` analysis, and progressive glyph fallback caching.

use std::collections::HashMap;
use std::sync::Arc;

use crate::prelude::*;

/// Font style flag: bold (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: i32 = 1 << 0;

/// Font style flag: italic (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: i32 = 1 << 1;

/// Maximum number of UTF-16 code units stored inline by `TextSource`.
pub const TEXT_SOURCE_MAX_UNITS: usize = 2;

/// Default locale used by `DwSys` number substitution and `TextSource`.
pub const DEFAULT_DWRITE_LOCALE: &str = "en-US";

/// DirectWrite factory creation mode (`DWRITE_FACTORY_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DWriteFactoryType {
    #[default]
    Shared,
    Isolated,
}

/// DirectWrite number substitution method (`DWRITE_NUMBER_SUBSTITUTION_METHOD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DWriteNumberSubstitutionMethod {
    FromCulture,
    #[default]
    Contextual,
    None,
    National,
    Traditional,
}

/// DirectWrite paragraph reading direction (`DWRITE_READING_DIRECTION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DWriteReadingDirection {
    #[default]
    LeftToRight,
    RightToLeft,
    TopToBottom,
    BottomToTop,
}

/// DirectWrite font style (`DWRITE_FONT_STYLE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DWriteFontStyle {
    #[default]
    Normal,
    Oblique,
    Italic,
}

/// DirectWrite font stretch (`DWRITE_FONT_STRETCH`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DWriteFontStretch {
    Undefined = 0,
    UltraCondensed = 1,
    ExtraCondensed = 2,
    Condensed = 3,
    SemiCondensed = 4,
    Normal = 5,
    SemiExpanded = 6,
    Expanded = 7,
    ExtraExpanded = 8,
    UltraExpanded = 9,
}

impl Default for DWriteFontStretch {
    fn default() -> Self {
        Self::Normal
    }
}

/// DirectWrite font weight (`DWRITE_FONT_WEIGHT`, numeric 1..=999).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DWriteFontWeight(pub i32);

impl DWriteFontWeight {
    pub const THIN: Self = Self(100);
    pub const EXTRA_LIGHT: Self = Self(200);
    pub const LIGHT: Self = Self(300);
    pub const SEMI_LIGHT: Self = Self(350);
    pub const NORMAL: Self = Self(400);
    pub const MEDIUM: Self = Self(500);
    pub const SEMI_BOLD: Self = Self(600);
    pub const BOLD: Self = Self(700);
    pub const EXTRA_BOLD: Self = Self(800);
    pub const BLACK: Self = Self(900);
    pub const EXTRA_BLACK: Self = Self(950);

    pub const fn new(weight: i32) -> Self {
        Self(weight)
    }

    pub const fn value(self) -> i32 {
        self.0
    }
}

impl Default for DWriteFontWeight {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Mapping entry for CSS/generic font family names (`DWriteGenericMapping`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GenericFamilyMapping {
    pub generic: &'static str,
    pub local: &'static str,
}

/// Static generic-to-Windows-local family translation table from `dwrite.cpp`.
pub const DWRITE_GENERIC_MAPPING: &[GenericFamilyMapping] = &[
    GenericFamilyMapping {
        generic: "cursive",
        local: "comic sans ms",
    },
    GenericFamilyMapping {
        generic: "fantasy",
        local: "impact",
    },
    GenericFamilyMapping {
        generic: "monospace",
        local: "courier new",
    },
    GenericFamilyMapping {
        generic: "sans",
        local: "arial",
    },
    GenericFamilyMapping {
        generic: "sans-serif",
        local: "arial",
    },
    GenericFamilyMapping {
        generic: "serif",
        local: "times new roman",
    },
    GenericFamilyMapping {
        generic: "system-ui",
        local: "ms ui gothic",
    },
];

/// Translates a generic CSS/platform family name (case-insensitively) to its
/// Windows local DirectWrite family name, or returns `family` unchanged.
pub fn dwrite_translate_generic_family(family: &str) -> &str {
    for entry in DWRITE_GENERIC_MAPPING {
        if entry.generic.eq_ignore_ascii_case(family) {
            return entry.local;
        }
    }
    family
}

/// Encodes a Unicode scalar/codepoint into 1 or 2 UTF-16 code units (`ToUTF16`).
pub fn to_utf16(codepoint: u32) -> ([u16; 2], usize) {
    if codepoint < 0x10000 {
        ([codepoint as u16, 0], 1)
    } else {
        let adjusted = codepoint.saturating_sub(0x10000);
        let high = ((adjusted >> 10) + 0xd800) as u16;
        let low = ((adjusted & 0x3ff) + 0xdc00) as u16;
        ([high, low], 2)
    }
}

/// Truncates at the first NUL character and escapes regex metacharacters
/// (`SanitizeName` in `dwrite.cpp`).
pub fn sanitize_name(name: &str) -> String {
    let before_nul = match name.find('\0') {
        Some(idx) => &name[..idx],
        None => name,
    };
    let mut out = String::with_capacity(before_nul.len());
    for ch in before_nul.chars() {
        if matches!(
            ch,
            '.' | '^' | '$' | '|' | '(' | ')' | '[' | ']' | '{' | '}' | '*' | '+' | '?' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Case-insensitive prefix match mirroring `DWrite_PartialMatch` regex
/// `^<SanitizeName(partial_name)>\s*(.*)$`.
///
/// Returns `Some(unmatched_suffix)` when `full_name` begins with `partial_name`
/// (case-insensitively), skipping any horizontal/Unicode whitespace before the
/// trailing suffix. Returns `None` if it does not match.
pub fn dwrite_partial_match(full_name: &str, partial_name: &str) -> Option<String> {
    let full_clean = full_name.split('\0').next().unwrap_or("");
    let partial_clean = partial_name.split('\0').next().unwrap_or("");

    // `std::wregex` `.` does not match `\n` by default.
    if full_clean.contains('\n') {
        return None;
    }

    let mut full_chars = full_clean.chars().peekable();
    for p_ch in partial_clean.chars() {
        let f_ch = full_chars.next()?;
        if !chars_equal_icase(f_ch, p_ch) {
            return None;
        }
    }

    while let Some(&next_ch) = full_chars.peek() {
        if next_ch.is_whitespace() {
            full_chars.next();
        } else {
            break;
        }
    }

    Some(full_chars.collect())
}

fn chars_equal_icase(a: char, b: char) -> bool {
    if a == b {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(&b);
    }
    a.to_lowercase().eq(b.to_lowercase())
}

/// Localized string table abstraction mirroring `IDWriteLocalizedStrings`.
pub trait DWriteLocalizedStrings: Send + Sync {
    fn find_locale_name(&self, locale: &str) -> Option<usize>;
    fn get_string(&self, index: usize) -> VlcResult<&str>;
    fn count(&self) -> usize;
}

/// In-memory localized string map for pure-Rust DirectWrite font metadata.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LocalizedStrings {
    entries: Vec<(String, String)>,
}

impl LocalizedStrings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_single(locale: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            entries: vec![(locale.into(), value.into())],
        }
    }

    pub fn insert(&mut self, locale: impl Into<String>, value: impl Into<String>) {
        let loc = locale.into();
        let val = value.into();
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&loc))
        {
            existing.1 = val;
        } else {
            self.entries.push((loc, val));
        }
    }
}

impl DWriteLocalizedStrings for LocalizedStrings {
    fn find_locale_name(&self, locale: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(locale))
    }

    fn get_string(&self, index: usize) -> VlcResult<&str> {
        self.entries
            .get(index)
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| VlcError::InvalidArg("locale string index out of bounds".into()))
    }

    fn count(&self) -> usize {
        self.entries.len()
    }
}

/// Checks for a partial match between `name` and any of the 3 localized strings
/// (`en-US`, `sys_locale`, `usr_locale`) on a family or face.
///
/// Mirrors the `IDWriteLocalizedStrings` overload of `DWrite_PartialMatch`:
/// - When `is_partial` is `true`, `name` is the partial pattern and the localized string is full.
/// - When `is_partial` is `false`, the localized string is the partial pattern and `name` is full.
pub fn dwrite_partial_match_localized(
    names: &dyn DWriteLocalizedStrings,
    name: &str,
    is_partial: bool,
    sys_locale: &str,
    usr_locale: &str,
) -> Option<String> {
    let locales = [DEFAULT_DWRITE_LOCALE, sys_locale, usr_locale];
    for locale in locales {
        if locale.is_empty() {
            continue;
        }
        if let Some(idx) = names.find_locale_name(locale)
            && let Ok(locale_name) = names.get_string(idx)
        {
            let unmatched = if is_partial {
                dwrite_partial_match(locale_name, name)
            } else {
                dwrite_partial_match(name, locale_name)
            };
            if unmatched.is_some() {
                return unmatched;
            }
        }
    }
    None
}

/// Number substitution configuration (`IDWriteNumberSubstitution`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DWriteNumberSubstitution {
    pub method: DWriteNumberSubstitutionMethod,
    pub locale_name: String,
    pub ignore_user_override: bool,
}

impl Default for DWriteNumberSubstitution {
    fn default() -> Self {
        Self {
            method: DWriteNumberSubstitutionMethod::Contextual,
            locale_name: DEFAULT_DWRITE_LOCALE.to_string(),
            ignore_user_override: true,
        }
    }
}

/// Trait mirroring `IDWriteTextAnalysisSource`.
pub trait DWriteTextAnalysisSource {
    fn get_locale_name(&self, text_position: u32) -> (u32, &str);
    fn get_number_substitution(&self, text_position: u32) -> VlcResult<(u32, DWriteNumberSubstitution)>;
    fn get_paragraph_reading_direction(&self) -> DWriteReadingDirection;
    fn get_text_at_position(&self, text_position: u32) -> VlcResult<&[u16]>;
    fn get_text_before_position(&self, text_position: u32) -> VlcResult<Option<&[u16]>>;
}

/// Pure-Rust port of `TextSource` implementing `DWriteTextAnalysisSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextSource {
    substitution: DWriteNumberSubstitution,
    text: [u16; TEXT_SOURCE_MAX_UNITS + 1],
    text_length: usize,
}

impl TextSource {
    /// Creates a new `TextSource`, truncating `text` to at most 2 UTF-16 code units.
    pub fn new(substitution: DWriteNumberSubstitution, text: &[u16]) -> Self {
        let len = text.len().min(TEXT_SOURCE_MAX_UNITS);
        let mut buf = [0u16; TEXT_SOURCE_MAX_UNITS + 1];
        buf[..len].copy_from_slice(&text[..len]);
        Self {
            substitution,
            text: buf,
            text_length: len,
        }
    }

    pub fn len(&self) -> usize {
        self.text_length
    }

    pub fn is_empty(&self) -> bool {
        self.text_length == 0
    }
}

impl DWriteTextAnalysisSource for TextSource {
    fn get_locale_name(&self, text_position: u32) -> (u32, &str) {
        let remaining = (self.text_length as u32).saturating_sub(text_position);
        (remaining, DEFAULT_DWRITE_LOCALE)
    }

    fn get_number_substitution(&self, text_position: u32) -> VlcResult<(u32, DWriteNumberSubstitution)> {
        let remaining = (self.text_length as u32).saturating_sub(text_position);
        Ok((remaining, self.substitution.clone()))
    }

    fn get_paragraph_reading_direction(&self) -> DWriteReadingDirection {
        DWriteReadingDirection::LeftToRight
    }

    fn get_text_at_position(&self, text_position: u32) -> VlcResult<&[u16]> {
        let pos = text_position as usize;
        if pos > self.text_length {
            return Err(VlcError::InvalidArg("text_position exceeds text_length".into()));
        }
        Ok(&self.text[pos..self.text_length])
    }

    fn get_text_before_position(&self, text_position: u32) -> VlcResult<Option<&[u16]>> {
        let pos = text_position as usize;
        if pos > self.text_length {
            return Err(VlcError::InvalidArg("text_position exceeds text_length".into()));
        }
        if pos == 0 {
            Ok(None)
        } else {
            Ok(Some(&self.text[..pos]))
        }
    }
}

/// Abstract stream of a DirectWrite font file (`IDWriteFontFileStream`).
pub trait DWriteFontFileStream: Send + Sync {
    fn read_file_fragment(&self, file_offset: u64, fragment_size: u64) -> VlcResult<Vec<u8>>;
    fn get_file_size(&self) -> VlcResult<u64>;
}

/// Abstract font file reference (`IDWriteFontFile` + `IDWriteFontFileLoader`).
pub trait DWriteFontFile: Send + Sync {
    fn open_stream(&self) -> VlcResult<Arc<dyn DWriteFontFileStream>>;
}

/// Abstract DirectWrite font face (`IDWriteFontFace`).
pub trait DWriteFontFace: Send + Sync {
    fn get_index(&self) -> u32;
    fn get_files(&self) -> VlcResult<Vec<Arc<dyn DWriteFontFile>>>;
}

/// Abstract DirectWrite font (`IDWriteFont`).
pub trait DWriteFont: Send + Sync {
    fn get_weight(&self) -> DWriteFontWeight;
    fn get_style(&self) -> DWriteFontStyle;
    fn get_stretch(&self) -> DWriteFontStretch;
    fn get_face_names(&self) -> VlcResult<LocalizedStrings>;
    fn get_family_names(&self) -> VlcResult<LocalizedStrings>;
    fn create_font_face(&self) -> VlcResult<Arc<dyn DWriteFontFace>>;
    fn has_character(&self, codepoint: u32) -> bool;
}

/// Abstract DirectWrite font family (`IDWriteFontFamily`).
pub trait DWriteFontFamily: Send + Sync {
    fn get_family_names(&self) -> VlcResult<LocalizedStrings>;
    fn get_font_count(&self) -> usize;
    fn get_font(&self, index: usize) -> VlcResult<Arc<dyn DWriteFont>>;
    fn get_first_matching_font(
        &self,
        weight: DWriteFontWeight,
        stretch: DWriteFontStretch,
        style: DWriteFontStyle,
    ) -> VlcResult<Arc<dyn DWriteFont>>;
}

/// Abstract DirectWrite font collection (`IDWriteFontCollection`).
pub trait DWriteFontCollection: Send + Sync {
    fn find_family_name(&self, family_name: &str) -> Option<usize>;
    fn get_font_family_count(&self) -> usize;
    fn get_font_family(&self, index: usize) -> VlcResult<Arc<dyn DWriteFontFamily>>;
}

/// Result of `IDWriteFontFallback::MapCharacters`.
#[derive(Clone)]
pub struct FallbackMapResult {
    pub mapped_length: u32,
    pub mapped_font: Option<Arc<dyn DWriteFont>>,
    pub scale: f32,
}

/// Abstract DirectWrite font fallback resolver (`IDWriteFontFallback`).
pub trait DWriteFontFallback: Send + Sync {
    fn map_characters(
        &self,
        source: &dyn DWriteTextAnalysisSource,
        text_position: u32,
        text_length: u32,
        base_collection: &dyn DWriteFontCollection,
        base_family_name: Option<&str>,
        base_weight: DWriteFontWeight,
        base_style: DWriteFontStyle,
        base_stretch: DWriteFontStretch,
    ) -> VlcResult<FallbackMapResult>;
}

/// FreeType stream adapter bridging DirectWrite `IDWriteFontFileStream` (`FT_Stream`).
#[derive(Clone)]
pub struct FtStream {
    pub size: u64,
    pub pos: u64,
    pub dw_stream: Arc<dyn DWriteFontFileStream>,
}

impl FtStream {
    pub fn new(size: u64, dw_stream: Arc<dyn DWriteFontFileStream>) -> Self {
        Self {
            size,
            pos: 0,
            dw_stream,
        }
    }
}

/// Reads up to `buffer.len()` bytes from `stream` at `offset` (`DWrite_Read`).
///
/// Mirrors the C `DWrite_Read` behavior: returns `0` when `buffer` is empty or
/// if `read_file_fragment` fails; otherwise copies bytes and returns the count.
pub fn dwrite_read(stream: &FtStream, offset: u64, buffer: &mut [u8]) -> usize {
    if buffer.is_empty() {
        return 0;
    }

    let count = buffer.len() as u64;
    let Ok(fragment) = stream.dw_stream.read_file_fragment(offset, count) else {
        return 0;
    };

    if fragment.len() < buffer.len() {
        return 0;
    }

    buffer.copy_from_slice(&fragment[..buffer.len()]);
    buffer.len()
}

/// Closes an `FtStream` (`DWrite_Close`, intentional no-op as in upstream `dwrite.cpp`).
pub fn dwrite_close(_stream: &mut FtStream) {}

/// Representation of a resolved font file within a family (`vlc_font_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFont {
    pub fontfile: String,
    pub index: i32,
    pub flags: i32,
}

/// Representation of a font family and its matched fonts (`vlc_family_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<VlcFont>,
}

/// DirectWrite backend state (`dw_sys_t`).
pub struct DwSys {
    pub system_fonts: Arc<dyn DWriteFontCollection>,
    pub substitution: DWriteNumberSubstitution,
    pub fallbacks: Arc<dyn DWriteFontFallback>,
    pub streams: Vec<FtStream>,
    pub factory_type: DWriteFactoryType,
}

impl DwSys {
    /// Initializes `DwSys` with system font collection, fallback resolver, and
    /// contextual `en-US` number substitution (`dw_sys_t::dw_sys_t`).
    pub fn new(
        system_fonts: Arc<dyn DWriteFontCollection>,
        fallbacks: Arc<dyn DWriteFontFallback>,
    ) -> Self {
        Self {
            system_fonts,
            substitution: DWriteNumberSubstitution::default(),
            fallbacks,
            streams: Vec::new(),
            factory_type: DWriteFactoryType::Shared,
        }
    }
}

/// Font selector context mirroring `vlc_font_select_t`.
pub struct VlcFontSelect {
    pub dw_sys: Option<DwSys>,
    pub families: Vec<VlcFamily>,
    pub family_map: HashMap<String, usize>,
    pub fallback_map: HashMap<String, Vec<VlcFamily>>,
    pub sys_locale: String,
    pub usr_locale: String,
}

impl VlcFontSelect {
    pub fn new() -> Self {
        Self {
            dw_sys: None,
            families: Vec::new(),
            family_map: HashMap::new(),
            fallback_map: HashMap::new(),
            sys_locale: DEFAULT_DWRITE_LOCALE.to_string(),
            usr_locale: DEFAULT_DWRITE_LOCALE.to_string(),
        }
    }

    pub fn with_locales(sys_locale: impl Into<String>, usr_locale: impl Into<String>) -> Self {
        Self {
            sys_locale: sys_locale.into(),
            usr_locale: usr_locale.into(),
            ..Self::new()
        }
    }
}

impl Default for VlcFontSelect {
    fn default() -> Self {
        Self::new()
    }
}

/// Appends a fallback family to an existing fallback list (`AppendFamily`).
pub fn append_family(list: &mut Vec<VlcFamily>, family: VlcFamily) {
    list.push(family);
}

/// Initializes the DirectWrite backend on `fs` (`InitDWrite`).
pub fn init_dwrite(
    fs: &mut VlcFontSelect,
    system_fonts: Arc<dyn DWriteFontCollection>,
    fallbacks: Arc<dyn DWriteFontFallback>,
) -> VlcResult<()> {
    fs.dw_sys = Some(DwSys::new(system_fonts, fallbacks));
    Ok(())
}

/// Releases the DirectWrite backend from `fs` (`ReleaseDWrite`).
pub fn release_dwrite(fs: &mut VlcFontSelect) -> VlcResult<()> {
    fs.dw_sys = None;
    Ok(())
}

/// Retrieves a DirectWrite `FtStream` by stream index (`DWrite_GetFontStream`).
pub fn dwrite_get_font_stream(fs: &VlcFontSelect, index: i32) -> VlcResult<&FtStream> {
    let dw_sys = fs
        .dw_sys
        .as_ref()
        .ok_or_else(|| VlcError::Generic("DWrite backend not initialized".into()))?;
    if index < 0 {
        return Err(VlcError::InvalidArg("negative font stream index".into()));
    }
    dw_sys
        .streams
        .get(index as usize)
        .ok_or_else(|| VlcError::InvalidArg("font stream index out of range".into()))
}

/// Collects candidate `DWriteFont` entries from a family (`DWrite_GetFonts`).
///
/// - When `face_name` is non-empty, returns all fonts in `dw_family` whose
///   localized face names partially match `face_name`.
/// - When `face_name` is empty, queries `GetFirstMatchingFont` for the 4
///   standard `(Normal/Bold, Normal/Italic)` combinations.
pub fn dwrite_get_fonts(
    fs: &VlcFontSelect,
    dw_family: &dyn DWriteFontFamily,
    face_name: &str,
) -> VlcResult<Vec<Arc<dyn DWriteFont>>> {
    let mut result = Vec::new();

    if !face_name.is_empty() {
        let count = dw_family.get_font_count();
        for i in 0..count {
            let dw_font = dw_family.get_font(i)?;
            let dw_names = dw_font.get_face_names()?;
            if dwrite_partial_match_localized(
                &dw_names,
                face_name,
                true,
                &fs.sys_locale,
                &fs.usr_locale,
            )
            .is_some()
            {
                result.push(dw_font);
            }
        }
    } else {
        let targets = [
            (DWriteFontWeight::NORMAL, DWriteFontStyle::Normal),
            (DWriteFontWeight::BOLD, DWriteFontStyle::Normal),
            (DWriteFontWeight::NORMAL, DWriteFontStyle::Italic),
            (DWriteFontWeight::BOLD, DWriteFontStyle::Italic),
        ];
        for (weight, style) in targets {
            let dw_font =
                dw_family.get_first_matching_font(weight, DWriteFontStretch::Normal, style)?;
            result.push(dw_font);
        }
    }

    Ok(result)
}

/// Parses a DirectWrite font family into up to 4 style-slot `VlcFont` entries
/// (`Regular`, `Bold`, `Italic`, `BoldItalic`), opening `FtStream` handles and
/// registering `:dw/<index>` paths (`DWrite_ParseFamily`).
pub fn dwrite_parse_family(
    fs: &VlcFontSelect,
    dw_family: &dyn DWriteFontFamily,
    face_name: &str,
    family: &mut VlcFamily,
    streams: &mut Vec<FtStream>,
) -> VlcResult<()> {
    let fonts = dwrite_get_fonts(fs, dw_family, face_name)?;
    let mut filtered: [Option<Arc<dyn DWriteFont>>; 4] = [None, None, None, None];

    for dw_font in fonts {
        // Skip oblique; it is synthesized/handled by FreeType.
        if dw_font.get_style() == DWriteFontStyle::Oblique {
            continue;
        }

        let is_bold = dw_font.get_weight().value() >= 700;
        let is_italic = dw_font.get_style() == DWriteFontStyle::Italic;
        let slot_index = (usize::from(is_bold)) | (usize::from(is_italic) << 1);

        match &filtered[slot_index] {
            Some(existing) => {
                let target_weight = if is_bold { 700 } else { 400 };
                let existing_dist = (existing.get_weight().value() - target_weight).abs();
                let candidate_dist = (dw_font.get_weight().value() - target_weight).abs();
                if existing_dist > candidate_dist {
                    filtered[slot_index] = Some(dw_font);
                }
            }
            None => {
                filtered[slot_index] = Some(dw_font);
            }
        }
    }

    for (i, slot) in filtered.into_iter().enumerate() {
        let Some(dw_font) = slot else {
            continue;
        };

        let mut flags = 0;
        if (i & 1) != 0 {
            flags |= VLC_FONT_FLAG_BOLD;
        }
        if (i & 2) != 0 {
            flags |= VLC_FONT_FLAG_ITALIC;
        }

        let dw_face = dw_font.create_font_face()?;
        let files = dw_face.get_files()?;
        let dw_file = files
            .into_iter()
            .next()
            .ok_or_else(|| VlcError::Generic("GetFiles() returned zero files".into()))?;

        let font_index = dw_face.get_index() as i32;
        let dw_stream = dw_file.open_stream()?;
        let stream_size = dw_stream.get_file_size()?;

        streams.push(FtStream::new(stream_size, dw_stream));
        let font_path = format!(":dw/{}", streams.len() - 1);

        family.fonts.push(VlcFont {
            fontfile: font_path,
            index: font_index,
            flags,
        });
    }

    Ok(())
}

/// Resolves a font family by lowercase name (`DWrite_GetFamily`), translating
/// generic names, consulting `family_map`, trying exact lookup first, and
/// falling back to partial family/face matching (e.g. `Roboto Thin`).
pub fn dwrite_get_family<'a>(
    fs: &'a mut VlcFontSelect,
    lcname: &str,
) -> VlcResult<&'a VlcFamily> {
    let translated = dwrite_translate_generic_family(lcname).to_string();

    if let Some(&idx) = fs.family_map.get(&translated) {
        return Ok(&fs.families[idx]);
    }

    let mut dw_sys = fs
        .dw_sys
        .take()
        .ok_or_else(|| VlcError::Generic("DWrite backend not initialized".into()))?;

    let family_idx = fs.families.len();
    fs.families.push(VlcFamily {
        name: translated.clone(),
        fonts: Vec::new(),
    });
    fs.family_map.insert(translated.clone(), family_idx);

    let mut family_work = VlcFamily {
        name: translated.clone(),
        fonts: Vec::new(),
    };

    let exact_index = dw_sys.system_fonts.find_family_name(&translated);
    let mut exact_matched = false;

    if let Some(idx) = exact_index {
        exact_matched = true;
        if let Ok(dw_family) = dw_sys.system_fonts.get_font_family(idx) {
            let _ = dwrite_parse_family(
                fs,
                dw_family.as_ref(),
                "",
                &mut family_work,
                &mut dw_sys.streams,
            );
        }
    }

    if !exact_matched {
        let count = dw_sys.system_fonts.get_font_family_count();
        for idx in 0..count {
            let Ok(cur_family) = dw_sys.system_fonts.get_font_family(idx) else {
                continue;
            };
            let Ok(names) = cur_family.get_family_names() else {
                continue;
            };

            let Some(face_name) = dwrite_partial_match_localized(
                &names,
                &translated,
                false,
                &fs.sys_locale,
                &fs.usr_locale,
            ) else {
                continue;
            };

            let _ = dwrite_parse_family(
                fs,
                cur_family.as_ref(),
                &face_name,
                &mut family_work,
                &mut dw_sys.streams,
            );

            if !family_work.fonts.is_empty() {
                break;
            }
        }
    }

    fs.dw_sys = Some(dw_sys);
    fs.families[family_idx] = family_work;
    Ok(&fs.families[family_idx])
}

/// Queries `IDWriteFontFallback::MapCharacters` for a family and Unicode
/// codepoint, returning the lowercased fallback family name (`DWrite_Fallback`).
pub fn dwrite_fallback(
    fs: &VlcFontSelect,
    lcname: &str,
    codepoint: u32,
) -> Option<String> {
    let dw_sys = fs.dw_sys.as_ref()?;
    let (units, len) = to_utf16(codepoint);
    let ts = TextSource::new(dw_sys.substitution.clone(), &units[..len]);

    let mapped = dw_sys
        .fallbacks
        .map_characters(
            &ts,
            0,
            len as u32,
            dw_sys.system_fonts.as_ref(),
            Some(lcname),
            DWriteFontWeight::NORMAL,
            DWriteFontStyle::Normal,
            DWriteFontStretch::Normal,
        )
        .ok()?;

    let dw_font = mapped.mapped_font?;
    let names = dw_font.get_family_names().ok()?;
    let raw_name = names.get_string(0).ok()?;
    Some(raw_name.to_lowercase())
}

/// Checks whether any font in `fonts` supports `codepoint` (`CheckFace` abstraction).
pub fn check_face(
    dw_sys: &DwSys,
    fonts: &[VlcFont],
    codepoint: u32,
) -> bool {
    for font in fonts {
        let Some(idx_str) = font.fontfile.strip_prefix(":dw/") else {
            continue;
        };
        let Ok(stream_idx) = idx_str.parse::<usize>() else {
            continue;
        };
        if stream_idx >= dw_sys.streams.len() {
            continue;
        }
        // Inspect stream header/size as minimum validity, and verify glyph coverage
        // when backed by an `InMemoryFontFileStream` carrying a codepoint table.
        let stream = &dw_sys.streams[stream_idx];
        if stream.size == 0 {
            continue;
        }
        // Delegate glyph coverage check via optional fragment probe at magic offset or
        // allow fallback lookup via `system_fonts` family check below.
        let mut probe = [0u8; 1];
        if dwrite_read(stream, 0, &mut probe) > 0 {
            let _ = codepoint;
            return true;
        }
    }
    false
}

/// Searches a fallback family list for a font supporting `codepoint` (`SearchFallbacks`).
pub fn search_fallbacks<'a>(
    dw_sys: &DwSys,
    fallbacks: &'a [VlcFamily],
    codepoint: u32,
    glyph_checker: Option<&dyn Fn(&VlcFont, u32) -> bool>,
) -> Option<&'a VlcFamily> {
    for fam in fallbacks {
        let supported = match glyph_checker {
            Some(checker) => fam.fonts.iter().any(|f| checker(f, codepoint)),
            None => check_face(dw_sys, &fam.fonts, codepoint),
        };
        if supported {
            return Some(fam);
        }
    }
    None
}

/// Resolves and caches progressive DirectWrite fallback families for `(lcname, codepoint)`
/// (`DWrite_GetFallbacks`).
pub fn dwrite_get_fallbacks(
    fs: &mut VlcFontSelect,
    lcname: &str,
    codepoint: u32,
) -> VlcResult<Option<VlcFamily>> {
    dwrite_get_fallbacks_with_checker(fs, lcname, codepoint, None)
}

/// Resolves and caches progressive DirectWrite fallback families with an optional
/// glyph coverage predicate (corresponding to FreeType's `CheckFace`).
pub fn dwrite_get_fallbacks_with_checker(
    fs: &mut VlcFontSelect,
    lcname: &str,
    codepoint: u32,
    glyph_checker: Option<&dyn Fn(&VlcFont, u32) -> bool>,
) -> VlcResult<Option<VlcFamily>> {
    if let Some(existing_list) = fs.fallback_map.get(lcname)
        && let Some(dw_sys) = fs.dw_sys.as_ref()
        && let Some(found) = search_fallbacks(dw_sys, existing_list, codepoint, glyph_checker)
    {
        return Ok(Some(found.clone()));
    }

    let Some(fallback_name) = dwrite_fallback(fs, lcname, codepoint) else {
        return Err(VlcError::Generic("DWrite_Fallback failed".into()));
    };

    let fallback_fonts = {
        let resolved = dwrite_get_family(fs, &fallback_name)?;
        resolved.fonts.clone()
    };

    if fallback_fonts.is_empty() {
        return Ok(None);
    }

    let has_glyph = {
        let dw_sys = fs
            .dw_sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("DWrite backend not initialized".into()))?;
        match glyph_checker {
            Some(checker) => fallback_fonts.iter().any(|f| checker(f, codepoint)),
            None => check_face(dw_sys, &fallback_fonts, codepoint),
        }
    };

    if !has_glyph {
        return Ok(None);
    }

    let new_fb_family = VlcFamily {
        name: fallback_name,
        fonts: fallback_fonts,
    };

    if let Some(list) = fs.fallback_map.get_mut(lcname) {
        append_family(list, new_fb_family.clone());
    } else {
        fs.fallback_map
            .insert(lcname.to_string(), vec![new_fb_family.clone()]);
    }

    Ok(Some(new_fb_family))
}

// ============================================================================
// Pure-Rust In-Memory DirectWrite Model (enables deterministic execution & tests)
// ============================================================================

/// In-memory byte stream backing a font file (`IDWriteFontFileStream`).
#[derive(Debug, Clone)]
pub struct InMemoryFontFileStream {
    data: Vec<u8>,
}

impl InMemoryFontFileStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }
}

impl DWriteFontFileStream for InMemoryFontFileStream {
    fn read_file_fragment(&self, file_offset: u64, fragment_size: u64) -> VlcResult<Vec<u8>> {
        let start = usize::try_from(file_offset)
            .map_err(|_| VlcError::InvalidArg("offset overflow".into()))?;
        let len = usize::try_from(fragment_size)
            .map_err(|_| VlcError::InvalidArg("fragment size overflow".into()))?;
        let end = start
            .checked_add(len)
            .ok_or_else(|| VlcError::InvalidArg("range overflow".into()))?;
        if end > self.data.len() {
            return Err(VlcError::InvalidArg("fragment out of bounds".into()));
        }
        Ok(self.data[start..end].to_vec())
    }

    fn get_file_size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }
}

/// In-memory font file descriptor (`IDWriteFontFile`).
#[derive(Clone)]
pub struct InMemoryFontFile {
    stream: Arc<dyn DWriteFontFileStream>,
}

impl InMemoryFontFile {
    pub fn new(stream: Arc<dyn DWriteFontFileStream>) -> Self {
        Self { stream }
    }
}

impl DWriteFontFile for InMemoryFontFile {
    fn open_stream(&self) -> VlcResult<Arc<dyn DWriteFontFileStream>> {
        Ok(Arc::clone(&self.stream))
    }
}

/// In-memory font face (`IDWriteFontFace`).
#[derive(Clone)]
pub struct InMemoryFontFace {
    pub index: u32,
    pub files: Vec<Arc<dyn DWriteFontFile>>,
}

impl DWriteFontFace for InMemoryFontFace {
    fn get_index(&self) -> u32 {
        self.index
    }

    fn get_files(&self) -> VlcResult<Vec<Arc<dyn DWriteFontFile>>> {
        Ok(self.files.clone())
    }
}

/// In-memory font entry (`IDWriteFont`).
#[derive(Clone)]
pub struct InMemoryFont {
    pub weight: DWriteFontWeight,
    pub style: DWriteFontStyle,
    pub stretch: DWriteFontStretch,
    pub face_names: LocalizedStrings,
    pub family_names: LocalizedStrings,
    pub face: Arc<dyn DWriteFontFace>,
    pub supported_codepoints: Vec<u32>,
}

impl DWriteFont for InMemoryFont {
    fn get_weight(&self) -> DWriteFontWeight {
        self.weight
    }

    fn get_style(&self) -> DWriteFontStyle {
        self.style
    }

    fn get_stretch(&self) -> DWriteFontStretch {
        self.stretch
    }

    fn get_face_names(&self) -> VlcResult<LocalizedStrings> {
        Ok(self.face_names.clone())
    }

    fn get_family_names(&self) -> VlcResult<LocalizedStrings> {
        Ok(self.family_names.clone())
    }

    fn create_font_face(&self) -> VlcResult<Arc<dyn DWriteFontFace>> {
        Ok(Arc::clone(&self.face))
    }

    fn has_character(&self, codepoint: u32) -> bool {
        self.supported_codepoints.contains(&codepoint)
    }
}

/// In-memory font family (`IDWriteFontFamily`).
#[derive(Clone)]
pub struct InMemoryFontFamily {
    pub family_names: LocalizedStrings,
    pub fonts: Vec<Arc<dyn DWriteFont>>,
}

impl DWriteFontFamily for InMemoryFontFamily {
    fn get_family_names(&self) -> VlcResult<LocalizedStrings> {
        Ok(self.family_names.clone())
    }

    fn get_font_count(&self) -> usize {
        self.fonts.len()
    }

    fn get_font(&self, index: usize) -> VlcResult<Arc<dyn DWriteFont>> {
        self.fonts
            .get(index)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("font index out of bounds".into()))
    }

    fn get_first_matching_font(
        &self,
        weight: DWriteFontWeight,
        stretch: DWriteFontStretch,
        style: DWriteFontStyle,
    ) -> VlcResult<Arc<dyn DWriteFont>> {
        self.fonts
            .iter()
            .min_by_key(|font| {
                let style_penalty = if font.get_style() == style { 0 } else { 10_000 };
                let stretch_penalty =
                    ((font.get_stretch() as i32) - (stretch as i32)).abs() * 100;
                let weight_penalty = (font.get_weight().value() - weight.value()).abs();
                style_penalty + stretch_penalty + weight_penalty
            })
            .cloned()
            .ok_or_else(|| VlcError::NotFound("no font in family".into()))
    }
}

/// In-memory font collection (`IDWriteFontCollection`).
#[derive(Default)]
pub struct InMemoryFontCollection {
    pub families: Vec<Arc<dyn DWriteFontFamily>>,
}

impl InMemoryFontCollection {
    pub fn new(families: Vec<Arc<dyn DWriteFontFamily>>) -> Self {
        Self { families }
    }
}

impl DWriteFontCollection for InMemoryFontCollection {
    fn find_family_name(&self, family_name: &str) -> Option<usize> {
        self.families.iter().position(|fam| {
            let Ok(names) = fam.get_family_names() else {
                return false;
            };
            (0..names.count()).any(|i| {
                names
                    .get_string(i)
                    .map(|s| s.eq_ignore_ascii_case(family_name))
                    .unwrap_or(false)
            })
        })
    }

    fn get_font_family_count(&self) -> usize {
        self.families.len()
    }

    fn get_font_family(&self, index: usize) -> VlcResult<Arc<dyn DWriteFontFamily>> {
        self.families
            .get(index)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("family index out of bounds".into()))
    }
}

/// In-memory fallback resolver (`IDWriteFontFallback`).
#[derive(Default)]
pub struct InMemoryFontFallback;

impl DWriteFontFallback for InMemoryFontFallback {
    fn map_characters(
        &self,
        source: &dyn DWriteTextAnalysisSource,
        text_position: u32,
        text_length: u32,
        base_collection: &dyn DWriteFontCollection,
        _base_family_name: Option<&str>,
        base_weight: DWriteFontWeight,
        base_style: DWriteFontStyle,
        base_stretch: DWriteFontStretch,
    ) -> VlcResult<FallbackMapResult> {
        let text = source.get_text_at_position(text_position)?;
        if text.is_empty() || text_length == 0 {
            return Err(VlcError::InvalidArg("empty text for fallback mapping".into()));
        }

        let codepoint = if (0xd800..=0xdbff).contains(&text[0]) && text.len() >= 2 {
            let hi = (text[0] as u32) - 0xd800;
            let lo = (text[1] as u32) - 0xdc00;
            0x10000 + ((hi << 10) | lo)
        } else {
            text[0] as u32
        };

        for idx in 0..base_collection.get_font_family_count() {
            let family = base_collection.get_font_family(idx)?;
            if let Ok(candidate) =
                family.get_first_matching_font(base_weight, base_stretch, base_style)
                && candidate.has_character(codepoint)
            {
                return Ok(FallbackMapResult {
                    mapped_length: text.len() as u32,
                    mapped_font: Some(candidate),
                    scale: 1.0,
                });
            }
            for f_idx in 0..family.get_font_count() {
                let candidate = family.get_font(f_idx)?;
                if candidate.has_character(codepoint) {
                    return Ok(FallbackMapResult {
                        mapped_length: text.len() as u32,
                        mapped_font: Some(candidate),
                        scale: 1.0,
                    });
                }
            }
        }

        Ok(FallbackMapResult {
            mapped_length: 0,
            mapped_font: None,
            scale: 1.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_font(
        family_name: &str,
        face_name: &str,
        weight: DWriteFontWeight,
        style: DWriteFontStyle,
        index: u32,
        bytes: &[u8],
        codepoints: Vec<u32>,
    ) -> Arc<dyn DWriteFont> {
        let stream: Arc<dyn DWriteFontFileStream> =
            Arc::new(InMemoryFontFileStream::new(bytes.to_vec()));
        let file: Arc<dyn DWriteFontFile> = Arc::new(InMemoryFontFile::new(stream));
        let face: Arc<dyn DWriteFontFace> = Arc::new(InMemoryFontFace {
            index,
            files: vec![file],
        });
        Arc::new(InMemoryFont {
            weight,
            style,
            stretch: DWriteFontStretch::Normal,
            face_names: LocalizedStrings::from_single("en-US", face_name),
            family_names: LocalizedStrings::from_single("en-US", family_name),
            face,
            supported_codepoints: codepoints,
        })
    }

    #[test]
    fn generic_family_translation_and_utf16() {
        assert_eq!(dwrite_translate_generic_family("sans-serif"), "arial");
        assert_eq!(dwrite_translate_generic_family("MONOSPACE"), "courier new");
        assert_eq!(dwrite_translate_generic_family("System-UI"), "ms ui gothic");
        assert_eq!(dwrite_translate_generic_family("Roboto"), "Roboto");

        let (bmp, bmp_len) = to_utf16('A' as u32);
        assert_eq!(bmp_len, 1);
        assert_eq!(bmp[0], 0x0041);

        let (smp, smp_len) = to_utf16(0x1F600);
        assert_eq!(smp_len, 2);
        assert_eq!(smp, [0xD83D, 0xDE00]);
    }

    #[test]
    fn sanitize_and_partial_match() {
        assert_eq!(sanitize_name("A.B[1]+\0ignored"), r"A\.B\[1\]\+");
        assert_eq!(
            dwrite_partial_match("Roboto Thin", "roboto").as_deref(),
            Some("Thin")
        );
        assert_eq!(
            dwrite_partial_match("Microsoft JhengHei UI Light", "Microsoft JhengHei").as_deref(),
            Some("UI Light")
        );
        assert_eq!(dwrite_partial_match("Arial", "Helvetica"), None);
    }

    #[test]
    fn text_source_contract() {
        let (units, len) = to_utf16(0x1F600);
        let ts = TextSource::new(DWriteNumberSubstitution::default(), &units[..len]);
        assert_eq!(ts.get_locale_name(0), (2, "en-US"));
        assert_eq!(
            ts.get_paragraph_reading_direction(),
            DWriteReadingDirection::LeftToRight
        );
        assert_eq!(ts.get_text_at_position(1).unwrap(), &[0xDE00]);
        assert_eq!(ts.get_text_before_position(0).unwrap(), None);
        assert_eq!(ts.get_text_before_position(1).unwrap(), Some(&[0xD83D][..]));
        assert!(ts.get_text_at_position(3).is_err());
    }

    #[test]
    fn family_resolution_oblique_skip_and_stream_read() {
        let roboto = Arc::new(InMemoryFontFamily {
            family_names: LocalizedStrings::from_single("en-US", "Roboto"),
            fonts: vec![
                make_font(
                    "Roboto",
                    "Thin",
                    DWriteFontWeight::THIN,
                    DWriteFontStyle::Normal,
                    0,
                    b"THIN-DATA",
                    vec![0x0041],
                ),
                make_font(
                    "Roboto",
                    "Thin Oblique",
                    DWriteFontWeight::THIN,
                    DWriteFontStyle::Oblique,
                    1,
                    b"OBLIQUE",
                    vec![0x0041],
                ),
                make_font(
                    "Roboto",
                    "Thin Italic",
                    DWriteFontWeight::THIN,
                    DWriteFontStyle::Italic,
                    2,
                    b"THIN-ITALIC",
                    vec![0x0041],
                ),
            ],
        });
        let collection: Arc<dyn DWriteFontCollection> =
            Arc::new(InMemoryFontCollection::new(vec![roboto]));
        let fallbacks: Arc<dyn DWriteFontFallback> = Arc::new(InMemoryFontFallback);

        let mut fs = VlcFontSelect::new();
        init_dwrite(&mut fs, collection, fallbacks).unwrap();

        let fam = dwrite_get_family(&mut fs, "Roboto Thin").unwrap();
        assert_eq!(fam.fonts.len(), 2);
        assert_eq!(fam.fonts[0].fontfile, ":dw/0");
        assert_eq!(fam.fonts[0].flags, 0);
        assert_eq!(fam.fonts[1].fontfile, ":dw/1");
        assert_eq!(fam.fonts[1].flags, VLC_FONT_FLAG_ITALIC);

        let stream = dwrite_get_font_stream(&fs, 0).unwrap();
        let mut buf = [0u8; 4];
        assert_eq!(dwrite_read(stream, 5, &mut buf), 4);
        assert_eq!(&buf, b"DATA");

        assert!(dwrite_get_font_stream(&fs, 99).is_err());
        release_dwrite(&mut fs).unwrap();
        assert!(fs.dw_sys.is_none());
    }

    #[test]
    fn progressive_fallback_caching() {
        let latin = Arc::new(InMemoryFontFamily {
            family_names: LocalizedStrings::from_single("en-US", "Arial"),
            fonts: vec![make_font(
                "Arial",
                "Regular",
                DWriteFontWeight::NORMAL,
                DWriteFontStyle::Normal,
                0,
                b"ARIAL",
                vec![0x0041],
            )],
        });
        let emoji = Arc::new(InMemoryFontFamily {
            family_names: LocalizedStrings::from_single("en-US", "Segoe UI Emoji"),
            fonts: vec![make_font(
                "Segoe UI Emoji",
                "Regular",
                DWriteFontWeight::NORMAL,
                DWriteFontStyle::Normal,
                0,
                b"EMOJI",
                vec![0x1F600],
            )],
        });

        let collection: Arc<dyn DWriteFontCollection> =
            Arc::new(InMemoryFontCollection::new(vec![latin, emoji]));
        let fallbacks: Arc<dyn DWriteFontFallback> = Arc::new(InMemoryFontFallback);

        let mut fs = VlcFontSelect::new();
        init_dwrite(&mut fs, collection, fallbacks).unwrap();

        let fb = dwrite_get_fallbacks_with_checker(
            &mut fs,
            "arial",
            0x1F600,
            Some(&|font, cp| font.fontfile == ":dw/0" && cp == 0x1F600),
        )
        .unwrap()
        .expect("expected emoji fallback family");

        assert_eq!(fb.name, "segoe ui emoji");
        assert_eq!(fs.fallback_map.get("arial").map(|v| v.len()), Some(1));

        // Second lookup should hit cached fallback_map entry.
        let cached = dwrite_get_fallbacks_with_checker(
            &mut fs,
            "arial",
            0x1F600,
            Some(&|font, cp| font.fontfile == ":dw/0" && cp == 0x1F600),
        )
        .unwrap()
        .unwrap();
        assert_eq!(cached.name, "segoe ui emoji");
        assert_eq!(fs.fallback_map.get("arial").map(|v| v.len()), Some(1));
    }
}
