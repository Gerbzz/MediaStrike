//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/platform_fonts.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/text_renderer/freetype/platform_fonts.h`
//! - Copyright (C) 2002 - 2015 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg, Gildas Bazin, Bernie Purcell,
//!   Jean-Baptiste Kempf, Felix Paul Kühne, Salah-Eddin Shaban
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Cross-platform font family, font file, fallback chain, and font selection
//! interfaces for the FreeType text renderer module.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Unicode codepoint type mirroring VLC's `uni_char_t` (`uint32_t`).
pub type UniChar = u32;

/// Font style bitflag: bold face (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: i32 = 1 << 0;
/// Font style bitflag: italic face (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: i32 = 1 << 1;

/// Fallback dictionary key for attachment fonts (`FB_LIST_ATTACHMENTS`).
pub const FB_LIST_ATTACHMENTS: &str = "attachments";
/// Fallback dictionary key for the default script fallback list (`FB_LIST_DEFAULT`).
pub const FB_LIST_DEFAULT: &str = "default";
/// Base prefix for auto-generated fallback family names (`FB_NAME`).
pub const FB_NAME: &str = "fallback";

/// Platform-specific default font configuration (`SYSTEM_*` macros).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlatformFontDefaults {
    pub system_font_path: &'static str,
    pub default_font_file: &'static str,
    pub default_family: &'static str,
    pub default_monospace_font_file: &'static str,
    pub default_monospace_family: &'static str,
    pub has_get_font_by_family_name: bool,
    pub has_fontconfig: bool,
}

/// Default font configuration for macOS (`__APPLE__` + `TARGET_OS_OSX`).
pub const APPLE_MACOS_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "/System/Library/Fonts",
    default_font_file: "HelveticaNeue.dfont",
    default_family: "Helvetica Neue",
    default_monospace_font_file: "Monaco.dfont",
    default_monospace_family: "Monaco",
    has_get_font_by_family_name: true,
    has_fontconfig: false,
};

/// Default font configuration for iOS / non-macOS Apple targets (`__APPLE__`).
pub const APPLE_IOS_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "/System/Library/Fonts",
    default_font_file: "HelveticaNeue.dfont",
    default_family: "Helvetica Neue",
    default_monospace_font_file: "Monaco.dfont",
    default_monospace_family: "Menlo",
    has_get_font_by_family_name: true,
    has_fontconfig: false,
};

/// Default font configuration for Windows (`_WIN32`).
pub const WINDOWS_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "",
    default_font_file: "arial.ttf",
    default_family: "Arial",
    default_monospace_font_file: "cour.ttf",
    default_monospace_family: "Courier New",
    has_get_font_by_family_name: true,
    has_fontconfig: false,
};

/// Default font configuration for OS/2 (`__OS2__`).
pub const OS2_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "/psfonts",
    default_font_file: "tnrwt_k.ttf",
    default_family: "Times New Roman WT K",
    default_monospace_font_file: "mtsansdk.ttf",
    default_monospace_family: "Monotype Sans Duospace WT K",
    has_get_font_by_family_name: false,
    has_fontconfig: false,
};

/// Default font configuration for Android (`__ANDROID__`).
pub const ANDROID_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "/system/fonts",
    default_font_file: "Roboto-Regular.ttf",
    default_family: "sans-serif",
    default_monospace_font_file: "DroidSansMono.ttf",
    default_monospace_family: "Monospace",
    has_get_font_by_family_name: true,
    has_fontconfig: false,
};

/// Default font configuration for Unix/Linux/FreeFont fallback targets.
pub const UNIX_DEFAULTS: PlatformFontDefaults = PlatformFontDefaults {
    system_font_path: "/usr/share/fonts/truetype/freefont",
    default_font_file: "FreeSerifBold.ttf",
    default_family: "Serif Bold",
    default_monospace_font_file: "FreeMono.ttf",
    default_monospace_family: "Monospace",
    has_get_font_by_family_name: false,
    has_fontconfig: false,
};

/// Active compile-time target platform font defaults.
#[cfg(target_os = "macos")]
pub const CURRENT_PLATFORM_DEFAULTS: PlatformFontDefaults = APPLE_MACOS_DEFAULTS;
#[cfg(all(target_vendor = "apple", not(target_os = "macos")))]
pub const CURRENT_PLATFORM_DEFAULTS: PlatformFontDefaults = APPLE_IOS_DEFAULTS;
#[cfg(target_os = "windows")]
pub const CURRENT_PLATFORM_DEFAULTS: PlatformFontDefaults = WINDOWS_DEFAULTS;
#[cfg(target_os = "android")]
pub const CURRENT_PLATFORM_DEFAULTS: PlatformFontDefaults = ANDROID_DEFAULTS;
#[cfg(not(any(
    target_os = "macos",
    all(target_vendor = "apple", not(target_os = "macos")),
    target_os = "windows",
    target_os = "android"
)))]
pub const CURRENT_PLATFORM_DEFAULTS: PlatformFontDefaults = UNIX_DEFAULTS;

pub const SYSTEM_FONT_PATH: &str = CURRENT_PLATFORM_DEFAULTS.system_font_path;
pub const SYSTEM_DEFAULT_FONT_FILE: &str = CURRENT_PLATFORM_DEFAULTS.default_font_file;
pub const SYSTEM_DEFAULT_FAMILY: &str = CURRENT_PLATFORM_DEFAULTS.default_family;
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str =
    CURRENT_PLATFORM_DEFAULTS.default_monospace_font_file;
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str =
    CURRENT_PLATFORM_DEFAULTS.default_monospace_family;
pub const HAVE_GET_FONT_BY_FAMILY_NAME: bool =
    CURRENT_PLATFORM_DEFAULTS.has_get_font_by_family_name;
pub const HAVE_FONTCONFIG: bool = CURRENT_PLATFORM_DEFAULTS.has_fontconfig;

pub const DEFAULT_FONT_FILE: &str = SYSTEM_DEFAULT_FONT_FILE;
pub const DEFAULT_FAMILY: &str = SYSTEM_DEFAULT_FAMILY;
pub const DEFAULT_MONOSPACE_FONT_FILE: &str = SYSTEM_DEFAULT_MONOSPACE_FONT_FILE;
pub const DEFAULT_MONOSPACE_FAMILY: &str = SYSTEM_DEFAULT_MONOSPACE_FAMILY;

/// Opaque identifier for a loaded font face (`vlc_font_t::faceid`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct FaceId(pub u64);

/// Representation of a single font face entry (`vlc_font_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcFont {
    /// Path to the font file on disk, or `":/x"` for font attachments where `x`
    /// is the attachment index within `pp_font_attachments`.
    pub fontfile: String,
    /// Index of the font in the font file, starting at 0 (`i_index`).
    pub index: i32,
    /// Bitmask of `VLC_FONT_FLAG_BOLD` and `VLC_FONT_FLAG_ITALIC` (`i_flags`).
    pub flags: i32,
    /// Optional fontloader face handle (`faceid`).
    pub face_id: Option<FaceId>,
}

impl VlcFont {
    /// Creates a new font descriptor (`NewFont` without parent attachment).
    pub fn new(fontfile: impl Into<String>, index: i32, flags: i32) -> Self {
        Self {
            fontfile: fontfile.into(),
            index: index.max(0),
            flags,
            face_id: None,
        }
    }

    /// Returns `true` if `VLC_FONT_FLAG_BOLD` is set.
    pub const fn is_bold(&self) -> bool {
        (self.flags & VLC_FONT_FLAG_BOLD) != 0
    }

    /// Returns `true` if `VLC_FONT_FLAG_ITALIC` is set.
    pub const fn is_italic(&self) -> bool {
        (self.flags & VLC_FONT_FLAG_ITALIC) != 0
    }

    /// Returns `true` if `fontfile` references an embedded stream attachment (`":/x"`).
    pub fn is_attachment(&self) -> bool {
        self.fontfile.starts_with(":/")
    }

    /// Parses the numeric attachment index if `fontfile` uses `":/x"` syntax.
    pub fn attachment_index(&self) -> Option<usize> {
        self.fontfile
            .strip_prefix(":/")
            .and_then(|rest| rest.parse::<usize>().ok())
    }
}

/// Representation of a font family and its style variants (`vlc_family_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcFamily {
    /// Human-readable family name, or `"fallback-xxxx"` for unnamed fallbacks.
    pub name: String,
    /// Fonts belonging to this family (`p_fonts`).
    pub fonts: Vec<VlcFont>,
}

impl VlcFamily {
    /// Creates a new empty font family with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fonts: Vec::new(),
        }
    }

    /// Appends a font to this family and returns its index.
    pub fn push_font(&mut self, font: VlcFont) -> usize {
        let idx = self.fonts.len();
        self.fonts.push(font);
        idx
    }

    /// Finds the font in this family that best matches the requested style flags.
    pub fn match_font(&self, desired_flags: i32) -> Option<&VlcFont> {
        let masked = desired_flags & (VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC);
        self.fonts
            .iter()
            .max_by_key(|f| {
                let f_flags = f.flags & (VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC);
                if f_flags == masked {
                    3u8
                } else if (f_flags & masked) == masked {
                    2u8
                } else if f_flags == 0 {
                    1u8
                } else {
                    0u8
                }
            })
    }
}

/// Ordered candidate list of font family names with a lookup key (`fontfamilies_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FontFamilies {
    pub key: String,
    pub families: Vec<String>,
}

impl FontFamilies {
    /// Creates an empty `FontFamilies` list with the specified dictionary key.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            families: Vec::new(),
        }
    }

    /// Creates a `FontFamilies` list populated from an iterator of family names.
    pub fn with_families<I, S>(key: impl Into<String>, families: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            key: key.into(),
            families: families.into_iter().map(Into::into).collect(),
        }
    }

    /// Appends a family name to the candidate vector.
    pub fn push(&mut self, family: impl Into<String>) {
        self.families.push(family.into());
    }
}

/// Target dictionary for `VlcFontSelect::new_family`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FamilyDictTarget {
    /// Do not register in any dictionary (`p_dict == NULL`).
    None,
    /// Register in `family_map` (unique master family entry).
    FamilyMap,
    /// Append to `fallback_map` under the resolved key.
    FallbackMap,
}

/// Minimal text style size inputs required by `convert_to_live_size`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TextStyleSize {
    /// Explicit pixel font size (`i_font_size`), `0` if unset.
    pub font_size: i32,
    /// Relative font size percentage (`f_font_relsize`), `0.0` if unset.
    pub font_relsize: f32,
}

/// Filter scaling context required by `convert_to_live_size`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RenderSizeContext {
    /// Global text scale percentage (`filter_sys_t::i_scale`, default `100`).
    pub scale: i32,
    /// Default fallback pixel size (`filter_sys_t::i_font_default_size`).
    pub default_font_size: i32,
    /// Output video height in pixels (`p_filter->fmt_out.video.i_visible_height`).
    pub output_height: i32,
}

impl Default for RenderSizeContext {
    fn default() -> Self {
        Self {
            scale: 100,
            default_font_size: 20,
            output_height: 0,
        }
    }
}

/// Platform backend interface for resolving families, fallbacks, and font glyphs.
pub trait FontSelectorBackend {
    /// Resolves `family` on the host platform and populates its fonts in `fs`.
    /// Mirrors platform `pf_get_family` callbacks.
    fn get_family(&mut self, fs: &mut VlcFontSelect, family: &str) -> VlcResult<Option<usize>>;

    /// Resolves fallback family indices for `family` (and optionally `codepoint`).
    /// Mirrors platform `pf_get_fallbacks` callbacks.
    fn get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<usize>>;

    /// Returns `true` if `font` contains a glyph for `codepoint` (`CheckFace`).
    fn check_face(&mut self, font: &VlcFont, codepoint: UniChar) -> bool;

    /// Loads a font face handle for `(fontfile, index)` (`doLoadFace`).
    fn load_face(&mut self, fontfile: &str, index: i32) -> VlcResult<FaceId>;
}

/// No-op pure-Rust backend that relies solely on pre-populated families and fallbacks.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullFontBackend;

impl FontSelectorBackend for NullFontBackend {
    fn get_family(&mut self, fs: &mut VlcFontSelect, family: &str) -> VlcResult<Option<usize>> {
        let key = lowercase_dup(family);
        Ok(fs.family_map.get(&key).copied())
    }

    fn get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        _codepoint: UniChar,
    ) -> VlcResult<Vec<usize>> {
        let key = lowercase_dup(family);
        Ok(fs.fallback_map.get(&key).cloned().unwrap_or_default())
    }

    fn check_face(&mut self, _font: &VlcFont, _codepoint: UniChar) -> bool {
        false
    }

    fn load_face(&mut self, _fontfile: &str, _index: i32) -> VlcResult<FaceId> {
        Err(VlcError::Unsupported(
            "no platform font loader configured".to_string(),
        ))
    }
}

/// Font selector state (`vlc_font_select_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFontSelect {
    /// Master list of families (`p_families`).
    pub families: Vec<VlcFamily>,
    /// Lowercased family name -> index in `families` (`family_map`).
    pub family_map: HashMap<String, usize>,
    /// Lowercased lookup key -> ordered list of fallback family indices (`fallback_map`).
    pub fallback_map: HashMap<String, Vec<usize>>,
    /// Configured system font directory used by `make_file_path`.
    pub system_font_path: String,
    /// Monotonic counter for `create_unique_family_key`.
    unique_counter: u64,
}

impl Default for VlcFontSelect {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcFontSelect {
    /// Allocates and initializes a new font selector (`FontSelectNew`).
    pub fn new() -> Self {
        Self {
            families: Vec::new(),
            family_map: HashMap::new(),
            fallback_map: HashMap::new(),
            system_font_path: SYSTEM_FONT_PATH.to_string(),
            unique_counter: 0,
        }
    }

    /// Creates a font selector configured with an explicit system font directory.
    pub fn with_system_font_path(system_font_path: impl Into<String>) -> Self {
        let mut fs = Self::new();
        fs.system_font_path = system_font_path.into();
        fs
    }

    /// Returns a reference to a family by index.
    pub fn family(&self, idx: usize) -> Option<&VlcFamily> {
        self.families.get(idx)
    }

    /// Returns a mutable reference to a family by index.
    pub fn family_mut(&mut self, idx: usize) -> Option<&mut VlcFamily> {
        self.families.get_mut(idx)
    }

    /// Looks up a family by name in `family_map` without invoking the backend.
    pub fn get_family_by_name(&self, family: &str) -> Option<&VlcFamily> {
        let key = lowercase_dup(family);
        self.family_map
            .get(&key)
            .and_then(|&idx| self.families.get(idx))
    }

    /// Generates a unique `"fallback-xxxx"` dictionary key (`CreateUniqueFamilyKey`).
    pub fn create_unique_family_key(&mut self) -> String {
        loop {
            let candidate = format!("{FB_NAME}-{:04x}", self.unique_counter);
            self.unique_counter = self.unique_counter.saturating_add(1);
            if !self.family_map.contains_key(&candidate)
                && !self.fallback_map.contains_key(&candidate)
            {
                return candidate;
            }
        }
    }

    /// Creates a new `VlcFamily` (`NewFamily`).
    ///
    /// - If `family` is `None`, assigns a generated `"fallback-xxxx"` name.
    /// - If `dict_target` is `FamilyMap`, inserts into `family_map` under `key`
    ///   (or the resolved family name when `key` is `None`).
    /// - If `dict_target` is `FallbackMap`, appends to `fallback_map[key]`.
    pub fn new_family(
        &mut self,
        family: Option<&str>,
        dict_target: FamilyDictTarget,
        key: Option<&str>,
    ) -> VlcResult<usize> {
        let resolved_name = match family {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => self.create_unique_family_key(),
        };
        let resolved_key = match key {
            Some(k) if !k.is_empty() => k.to_string(),
            _ => resolved_name.clone(),
        };

        let idx = self.families.len();
        self.families.push(VlcFamily::new(resolved_name));

        match dict_target {
            FamilyDictTarget::None => {}
            FamilyDictTarget::FamilyMap => {
                self.family_map.insert(resolved_key, idx);
            }
            FamilyDictTarget::FallbackMap => {
                self.fallback_map.entry(resolved_key).or_default().push(idx);
            }
        }

        Ok(idx)
    }

    /// Creates a new `VlcFamily`, lowercasing `family` and `key` (`NewFamilyFromMixedCase`).
    pub fn new_family_from_mixed_case(
        &mut self,
        family: Option<&str>,
        dict_target: FamilyDictTarget,
        key: Option<&str>,
    ) -> VlcResult<usize> {
        let lower_family = family.map(lowercase_dup);
        let lower_key = key.map(lowercase_dup);
        self.new_family(lower_family.as_deref(), dict_target, lower_key.as_deref())
    }

    /// Declares a new family in `family_map` with a lowercased key (`DeclareNewFamily`).
    pub fn declare_new_family(&mut self, family: &str) -> VlcResult<usize> {
        if family.is_empty() {
            return Err(VlcError::InvalidArg(
                "family name must not be empty".to_string(),
            ));
        }
        let key = lowercase_dup(family);
        if let Some(&existing) = self.family_map.get(&key) {
            return Ok(existing);
        }
        self.new_family(Some(family), FamilyDictTarget::FamilyMap, Some(&key))
    }

    /// Appends an existing family to the `FB_LIST_ATTACHMENTS` fallback list
    /// (`DeclareFamilyAsAttachMenFallback`).
    pub fn declare_family_as_attachment_fallback(&mut self, family_idx: usize) -> VlcResult<()> {
        if family_idx >= self.families.len() {
            return Err(VlcError::InvalidArg(format!(
                "invalid family index {family_idx}"
            )));
        }
        let list = self
            .fallback_map
            .entry(FB_LIST_ATTACHMENTS.to_string())
            .or_default();
        if !list.contains(&family_idx) {
            list.push(family_idx);
        }
        Ok(())
    }

    /// Creates a new `VlcFont` and optionally appends it to `parent_family_idx` (`NewFont`).
    pub fn new_font(
        &mut self,
        fontfile: impl Into<String>,
        index: i32,
        flags: i32,
        parent_family_idx: Option<usize>,
    ) -> VlcResult<VlcFont> {
        let font = VlcFont::new(fontfile, index, flags);
        if let Some(idx) = parent_family_idx {
            let family = self.families.get_mut(idx).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid parent family index {idx}"))
            })?;
            family.push_font(font.clone());
        }
        Ok(font)
    }

    /// Clears all master families, fonts, and dictionaries (`FreeFamiliesAndFonts`).
    pub fn free_families_and_fonts(&mut self) {
        self.families.clear();
        self.family_map.clear();
        self.fallback_map.clear();
    }

    /// Removes a fallback list entry without freeing the underlying master families
    /// (`FreeFamilies`).
    pub fn free_families(&mut self, fallback_key: &str) -> bool {
        let key = lowercase_dup(fallback_key);
        self.fallback_map.remove(&key).is_some()
    }

    /// Gets the family matching `family`, resolving and caching it if needed
    /// (`FontSelectFamily`).
    pub fn select_family(
        &mut self,
        backend: &mut dyn FontSelectorBackend,
        family: &str,
    ) -> VlcResult<Option<usize>> {
        if family.is_empty() {
            return Ok(None);
        }
        let key = lowercase_dup(family);
        if let Some(&idx) = self.family_map.get(&key) {
            return Ok(Some(idx));
        }

        if let Some(idx) = backend.get_family(self, &key)? {
            self.family_map.entry(key).or_insert(idx);
            return Ok(Some(idx));
        }

        Ok(None)
    }

    /// Selects the first matching family from `families` (`FontSelectAmongFamilies`).
    pub fn select_among_families(
        &mut self,
        backend: &mut dyn FontSelectorBackend,
        families: &FontFamilies,
    ) -> VlcResult<Option<usize>> {
        for name in &families.families {
            if let Some(idx) = self.select_family(backend, name)? {
                return Ok(Some(idx));
            }
        }
        Ok(None)
    }

    /// Gets or progressively populates the fallback family list for `families`
    /// (`FontFallbacksAmongFamilies`).
    pub fn fallbacks_among_families(
        &mut self,
        backend: &mut dyn FontSelectorBackend,
        families: &FontFamilies,
        codepoint: UniChar,
    ) -> VlcResult<Vec<usize>> {
        let dict_key = lowercase_dup(&families.key);

        if let Some(existing) = self.fallback_map.get(&dict_key) {
            if self
                .search_fallbacks(backend, existing, codepoint)
                .is_some()
            {
                return Ok(existing.clone());
            }
        }

        let mut resolved = self
            .fallback_map
            .get(&dict_key)
            .cloned()
            .unwrap_or_default();

        for name in &families.families {
            let candidates = backend.get_fallbacks(self, name, codepoint)?;
            for idx in candidates {
                if idx < self.families.len() && !resolved.contains(&idx) {
                    resolved.push(idx);
                }
            }
        }

        self.fallback_map.insert(dict_key, resolved.clone());
        Ok(resolved)
    }

    /// Constructs the default fallback list (`FB_LIST_DEFAULT`) from `defaults`
    /// (`InitDefaultList`).
    pub fn init_default_list(
        &mut self,
        backend: &mut dyn FontSelectorBackend,
        defaults: &[&str],
    ) -> VlcResult<Vec<usize>> {
        let mut list = Vec::new();
        for &name in defaults {
            if let Some(idx) = self.select_family(backend, name)? {
                if !list.contains(&idx) {
                    list.push(idx);
                }
            }
        }
        self.fallback_map
            .insert(FB_LIST_DEFAULT.to_string(), list.clone());
        Ok(list)
    }

    /// Searches a fallback family list for the first family containing a font that
    /// supports `codepoint` (`SearchFallbacks`).
    pub fn search_fallbacks(
        &self,
        backend: &mut dyn FontSelectorBackend,
        fallback_indices: &[usize],
        codepoint: UniChar,
    ) -> Option<usize> {
        for &idx in fallback_indices {
            let Some(family) = self.families.get(idx) else {
                continue;
            };
            for font in &family.fonts {
                if self.check_face(backend, font, codepoint) {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Checks whether `font` supports `codepoint` (`CheckFace`).
    pub fn check_face(
        &self,
        backend: &mut dyn FontSelectorBackend,
        font: &VlcFont,
        codepoint: UniChar,
    ) -> bool {
        backend.check_face(font, codepoint)
    }

    /// Builds a platform file path from `system_font_path` and `filename` (`MakeFilePath`).
    pub fn make_file_path(&self, filename: &str) -> String {
        if filename.is_empty() {
            return String::new();
        }
        if is_absolute_or_attachment_path(filename) || self.system_font_path.is_empty() {
            return filename.to_string();
        }
        let base = self.system_font_path.trim_end_matches(['/', '\\']);
        format!("{base}/{filename}")
    }

    /// Formats a diagnostic summary of families and fallback lists (`DumpFamilies`).
    pub fn dump_families(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Master families ({}):\n", self.families.len()));
        for (idx, fam) in self.families.iter().enumerate() {
            out.push_str(&format!(
                "  [{idx}] {} ({} fonts)\n",
                fam.name,
                fam.fonts.len()
            ));
        }
        let mut keys: Vec<&String> = self.fallback_map.keys().collect();
        keys.sort();
        out.push_str(&format!("Fallback lists ({}):\n", keys.len()));
        for key in keys {
            let list = &self.fallback_map[key];
            let names: Vec<&str> = list
                .iter()
                .filter_map(|&i| self.families.get(i).map(|f| f.name.as_str()))
                .collect();
            out.push_str(&format!("  {key}: [{}]\n", names.join(", ")));
        }
        out
    }
}

impl fmt::Display for VlcFontSelect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.dump_families())
    }
}

/// Duplicates `src` converted to ASCII lowercase (`LowercaseDup`).
pub fn lowercase_dup(src: &str) -> String {
    src.to_ascii_lowercase()
}

/// Returns `true` if `src` contains no uppercase ASCII characters (`IsLowercase`).
pub fn is_lowercase(src: &str) -> bool {
    !src.bytes().any(|b| b.is_ascii_uppercase())
}

/// Transforms `s` to ASCII lowercase in place (`LowercaseTransform`).
pub fn lowercase_transform(s: &mut String) {
    s.make_ascii_lowercase();
}

/// Computes the live pixel font size for a filter context and text style
/// (`ConvertToLiveSize`).
pub fn convert_to_live_size(ctx: &RenderSizeContext, style: &TextStyleSize) -> i32 {
    let base_size = if style.font_size > 0 {
        style.font_size as f64
    } else if style.font_relsize > 0.0 && ctx.output_height > 0 {
        (ctx.output_height as f64) * (style.font_relsize as f64) / 100.0
    } else {
        ctx.default_font_size as f64
    };

    let scaled = base_size * (ctx.scale.max(0) as f64) / 100.0;
    if scaled <= 0.0 {
        0
    } else {
        scaled.round() as i32
    }
}

fn is_absolute_or_attachment_path(path: &str) -> bool {
    if path.starts_with(":/") || path.starts_with('/') || path.starts_with('\\') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        glyph_support: HashMap<String, Vec<UniChar>>,
        fallbacks: HashMap<String, Vec<String>>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                glyph_support: HashMap::new(),
                fallbacks: HashMap::new(),
            }
        }
    }

    impl FontSelectorBackend for MockBackend {
        fn get_family(&mut self, fs: &mut VlcFontSelect, family: &str) -> VlcResult<Option<usize>> {
            let key = lowercase_dup(family);
            if let Some(&idx) = fs.family_map.get(&key) {
                return Ok(Some(idx));
            }
            if self.glyph_support.contains_key(&key) {
                let idx = fs.declare_new_family(&key)?;
                let path = fs.make_file_path(&format!("{key}.ttf"));
                fs.new_font(path, 0, 0, Some(idx))?;
                return Ok(Some(idx));
            }
            Ok(None)
        }

        fn get_fallbacks(
            &mut self,
            fs: &mut VlcFontSelect,
            family: &str,
            _codepoint: UniChar,
        ) -> VlcResult<Vec<usize>> {
            let key = lowercase_dup(family);
            let names = self.fallbacks.get(&key).cloned().unwrap_or_default();
            let mut out = Vec::new();
            for fb_name in names {
                if let Some(idx) = self.get_family(fs, &fb_name)? {
                    out.push(idx);
                }
            }
            Ok(out)
        }

        fn check_face(&mut self, font: &VlcFont, codepoint: UniChar) -> bool {
            self.glyph_support
                .iter()
                .any(|(fam, cps)| font.fontfile.contains(fam) && cps.contains(&codepoint))
        }

        fn load_face(&mut self, _fontfile: &str, index: i32) -> VlcResult<FaceId> {
            Ok(FaceId(index.max(0) as u64 + 1))
        }
    }

    #[test]
    fn lowercase_helpers_and_unique_keys() {
        assert!(!is_lowercase("Helvetica Neue"));
        assert!(is_lowercase("helvetica neue"));
        assert_eq!(lowercase_dup("Courier New"), "courier new");

        let mut text = String::from("Roboto-Regular");
        lowercase_transform(&mut text);
        assert_eq!(text, "roboto-regular");
        assert!(is_lowercase(&text));

        let mut fs = VlcFontSelect::new();
        let k0 = fs.create_unique_family_key();
        let k1 = fs.create_unique_family_key();
        assert_eq!(k0, "fallback-0000");
        assert_eq!(k1, "fallback-0001");
    }

    #[test]
    fn family_font_attachment_and_file_paths() {
        let mut fs = VlcFontSelect::with_system_font_path("/usr/share/fonts/truetype/freefont");
        assert_eq!(
            fs.make_file_path("FreeMono.ttf"),
            "/usr/share/fonts/truetype/freefont/FreeMono.ttf"
        );
        assert_eq!(fs.make_file_path(":/12"), ":/12");
        assert_eq!(fs.make_file_path("C:\\Windows\\Fonts\\arial.ttf"), "C:\\Windows\\Fonts\\arial.ttf");

        let idx = fs.declare_new_family("CustomSans").unwrap();
        let font = fs
            .new_font(":/3", 0, VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC, Some(idx))
            .unwrap();
        assert!(font.is_bold());
        assert!(font.is_italic());
        assert!(font.is_attachment());
        assert_eq!(font.attachment_index(), Some(3));

        fs.declare_family_as_attachment_fallback(idx).unwrap();
        assert_eq!(
            fs.fallback_map.get(FB_LIST_ATTACHMENTS).map(Vec::as_slice),
            Some([idx].as_slice())
        );
    }

    #[test]
    fn select_and_fallback_search_by_codepoint() {
        let mut fs = VlcFontSelect::with_system_font_path("/fonts");
        let mut backend = MockBackend::new();
        backend.glyph_support.insert("latin".to_string(), vec![0x0041]);
        backend.glyph_support.insert("cjk".to_string(), vec![0x4E2D]);
        backend
            .fallbacks
            .insert("latin".to_string(), vec!["cjk".to_string()]);

        let candidates = FontFamilies::with_families("Sans", ["Missing", "Latin"]);
        let selected = fs
            .select_among_families(&mut backend, &candidates)
            .unwrap()
            .expect("Latin should be selected");
        assert_eq!(fs.family(selected).unwrap().name, "latin");

        let fb_list = fs
            .fallbacks_among_families(&mut backend, &candidates, 0x4E2D)
            .unwrap();
        let hit = fs
            .search_fallbacks(&mut backend, &fb_list, 0x4E2D)
            .expect("CJK fallback should cover U+4E2D");
        assert_eq!(fs.family(hit).unwrap().name, "cjk");
        assert!(fs.search_fallbacks(&mut backend, &fb_list, 0x1F600).is_none());

        assert!(fs.free_families("sans"));
        assert!(!fs.fallback_map.contains_key("sans"));
        assert!(!fs.families.is_empty());
    }

    #[test]
    fn live_size_conversion_and_platform_defaults() {
        let ctx = RenderSizeContext {
            scale: 150,
            default_font_size: 20,
            output_height: 1080,
        };
        assert_eq!(
            convert_to_live_size(&ctx, &TextStyleSize { font_size: 24, font_relsize: 0.0 }),
            36
        );
        assert_eq!(
            convert_to_live_size(&ctx, &TextStyleSize { font_size: 0, font_relsize: 5.0 }),
            81
        );
        assert_eq!(
            convert_to_live_size(&ctx, &TextStyleSize { font_size: 0, font_relsize: 0.0 }),
            30
        );

        assert_eq!(WINDOWS_DEFAULTS.default_family, "Arial");
        assert_eq!(APPLE_MACOS_DEFAULTS.default_monospace_family, "Monaco");
        assert_eq!(APPLE_IOS_DEFAULTS.default_monospace_family, "Menlo");
        assert_eq!(ANDROID_DEFAULTS.default_font_file, "Roboto-Regular.ttf");
    }
}
