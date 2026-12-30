//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/fonts/fontconfig.c`.
//!
//! Upstream provenance:
//! - Source: `modules/text_renderer/freetype/fonts/fontconfig.c` (~335 LOC)
//! - Copyright (C) 2002 - 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements VLC's Fontconfig-backed font selection, face enumeration,
//! family caching, and fallback-chain resolution in pure, safe Rust using `std`
//! and `crate::prelude::*`.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Instant;

use crate::prelude::*;

// ============================================================================
// Upstream Font / Platform Font Constants (`platform_fonts.h`)
// ============================================================================

/// Font style flag indicating bold weight (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: u32 = 1 << 0;
/// Font style flag indicating italic/oblique slant (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: u32 = 1 << 1;

// ============================================================================
// Fontconfig Pattern Property Keys & Enumerations (`<fontconfig/fontconfig.h>`)
// ============================================================================

pub const FC_FAMILY: &str = "family";
pub const FC_FILE: &str = "file";
pub const FC_INDEX: &str = "index";
pub const FC_WEIGHT: &str = "weight";
pub const FC_SLANT: &str = "slant";
pub const FC_WIDTH: &str = "width";
pub const FC_OUTLINE: &str = "outline";

pub const FC_WEIGHT_THIN: i32 = 0;
pub const FC_WEIGHT_EXTRALIGHT: i32 = 40;
pub const FC_WEIGHT_LIGHT: i32 = 50;
pub const FC_WEIGHT_NORMAL: i32 = 80;
pub const FC_WEIGHT_MEDIUM: i32 = 100;
pub const FC_WEIGHT_SEMIBOLD: i32 = 180;
pub const FC_WEIGHT_BOLD: i32 = 200;
pub const FC_WEIGHT_EXTRABOLD: i32 = 205;
pub const FC_WEIGHT_BLACK: i32 = 210;

pub const FC_SLANT_ROMAN: i32 = 0;
pub const FC_SLANT_ITALIC: i32 = 100;
pub const FC_SLANT_OBLIQUE: i32 = 110;

pub const FC_WIDTH_ULTRACONDENSED: i32 = 50;
pub const FC_WIDTH_CONDENSED: i32 = 75;
pub const FC_WIDTH_NORMAL: i32 = 100;
pub const FC_WIDTH_EXPANDED: i32 = 150;
pub const FC_WIDTH_ULTRAEXPANDED: i32 = 200;

/// Match result status mirroring Fontconfig's `FcResult`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FcResult {
    Match,
    NoMatch,
    TypeMismatch,
    NoId,
    OutOfMemory,
}

/// Substitution stage mirroring Fontconfig's `FcMatchKind`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FcMatchKind {
    Pattern,
    Font,
    Scan,
}

/// A typed property value stored inside an [`FcPattern`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FcPatternValue {
    String(String),
    Int(i32),
    Bool(bool),
}

/// Ordered property bag mirroring `FcPattern`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FcPattern {
    properties: HashMap<String, Vec<FcPatternValue>>,
}

impl FcPattern {
    /// Creates an empty `FcPattern` (`FcPatternCreate`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a string property value (`FcPatternAddString`).
    pub fn add_string(&mut self, object: &str, value: impl Into<String>) {
        self.properties
            .entry(object.to_string())
            .or_default()
            .push(FcPatternValue::String(value.into()));
    }

    /// Appends an integer property value (`FcPatternAddInteger`).
    pub fn add_integer(&mut self, object: &str, value: i32) {
        self.properties
            .entry(object.to_string())
            .or_default()
            .push(FcPatternValue::Int(value));
    }

    /// Appends a boolean property value (`FcPatternAddBool`).
    pub fn add_bool(&mut self, object: &str, value: bool) {
        self.properties
            .entry(object.to_string())
            .or_default()
            .push(FcPatternValue::Bool(value));
    }

    /// Retrieves a string property at `index` (`FcPatternGetString`).
    pub fn get_string(&self, object: &str, index: usize) -> Result<&str, FcResult> {
        let Some(values) = self.properties.get(object) else {
            return Err(FcResult::NoMatch);
        };
        let Some(val) = values.get(index) else {
            return Err(FcResult::NoId);
        };
        match val {
            FcPatternValue::String(s) => Ok(s.as_str()),
            _ => Err(FcResult::TypeMismatch),
        }
    }

    /// Retrieves all string values for `object`.
    pub fn get_strings(&self, object: &str) -> Vec<&str> {
        self.properties
            .get(object)
            .map(|vals| {
                vals.iter()
                    .filter_map(|v| match v {
                        FcPatternValue::String(s) => Some(s.as_str()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Retrieves an integer property at `index` (`FcPatternGetInteger`).
    pub fn get_integer(&self, object: &str, index: usize) -> Result<i32, FcResult> {
        let Some(values) = self.properties.get(object) else {
            return Err(FcResult::NoMatch);
        };
        let Some(val) = values.get(index) else {
            return Err(FcResult::NoId);
        };
        match val {
            FcPatternValue::Int(i) => Ok(*i),
            _ => Err(FcResult::TypeMismatch),
        }
    }

    /// Retrieves a boolean property at `index` (`FcPatternGetBool`).
    pub fn get_bool(&self, object: &str, index: usize) -> Result<bool, FcResult> {
        let Some(values) = self.properties.get(object) else {
            return Err(FcResult::NoMatch);
        };
        let Some(val) = values.get(index) else {
            return Err(FcResult::NoId);
        };
        match val {
            FcPatternValue::Bool(b) => Ok(*b),
            _ => Err(FcResult::TypeMismatch),
        }
    }

    /// Returns whether `object` has at least one value.
    pub fn contains(&self, object: &str) -> bool {
        self.properties.get(object).is_some_and(|v| !v.is_empty())
    }

    /// Projects only the keys specified by `os` into a new `FcPattern`.
    pub fn project(&self, os: &FcObjectSet) -> Self {
        let mut projected = Self::new();
        for key in &os.objects {
            if let Some(vals) = self.properties.get(key) {
                projected.properties.insert(key.clone(), vals.clone());
            }
        }
        projected
    }
}

/// Property selection filter mirroring `FcObjectSet`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FcObjectSet {
    pub objects: Vec<String>,
}

impl FcObjectSet {
    /// Builds an object set from a list of property names (`FcObjectSetBuild`).
    pub fn build<'a>(objects: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            objects: objects.into_iter().map(str::to_string).collect(),
        }
    }
}

/// Collection of font patterns mirroring `FcFontSet`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FcFontSet {
    pub fonts: Vec<FcPattern>,
}

impl FcFontSet {
    pub fn new() -> Self {
        Self::default()
    }
}

/// In-memory Fontconfig database and substitution engine (`FcConfig`).
#[derive(Debug, Clone, Default)]
pub struct FcConfig {
    fonts: Vec<FcPattern>,
    substitutes: HashMap<String, Vec<String>>,
}

impl FcConfig {
    /// Creates an empty Fontconfig configuration (`FcInitLoadConfig`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a configuration preloaded with standard generic-family aliases.
    pub fn load_with_defaults() -> Self {
        let mut cfg = Self::new();
        cfg.add_substitute(
            "sans-serif",
            ["DejaVu Sans", "Liberation Sans", "Noto Sans", "Arial"],
        );
        cfg.add_substitute(
            "serif",
            ["DejaVu Serif", "Liberation Serif", "Noto Serif", "Times New Roman"],
        );
        cfg.add_substitute(
            "monospace",
            ["DejaVu Sans Mono", "Liberation Mono", "Noto Sans Mono", "Courier New"],
        );
        cfg.build_fonts();
        cfg
    }

    /// Marks the font cache as built (`FcConfigBuildFonts`).
    pub fn build_fonts(&mut self) -> bool {
        true
    }

    /// Registers a font pattern into the Fontconfig database.
    pub fn add_font(&mut self, pattern: FcPattern) {
        self.fonts.push(pattern);
    }

    /// Registers a case-insensitive family substitution rule (e.g. `sans-serif -> DejaVu Sans`).
    pub fn add_substitute<'a>(
        &mut self,
        family: &str,
        replacements: impl IntoIterator<Item = &'a str>,
    ) {
        self.substitutes.insert(
            family.to_ascii_lowercase(),
            replacements.into_iter().map(str::to_string).collect(),
        );
    }

    /// Applies default pattern values (`FontConfig_DefaultSubstitute` / `FcDefaultSubstitute`).
    pub fn default_substitute(&self, pattern: &mut FcPattern) {
        if !pattern.contains(FC_WEIGHT) {
            pattern.add_integer(FC_WEIGHT, FC_WEIGHT_NORMAL);
        }
        if !pattern.contains(FC_SLANT) {
            pattern.add_integer(FC_SLANT, FC_SLANT_ROMAN);
        }
        if !pattern.contains(FC_WIDTH) {
            pattern.add_integer(FC_WIDTH, FC_WIDTH_NORMAL);
        }
    }

    /// Expands configured family substitution rules (`FcConfigSubstitute`).
    pub fn config_substitute(&self, pattern: &mut FcPattern, kind: FcMatchKind) -> bool {
        if kind != FcMatchKind::Pattern {
            return true;
        }
        let existing: Vec<String> = pattern
            .get_strings(FC_FAMILY)
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut seen: HashSet<String> = existing.iter().map(|s| s.to_ascii_lowercase()).collect();
        for fam in existing {
            if let Some(targets) = self.substitutes.get(&fam.to_ascii_lowercase()) {
                for target in targets {
                    let key = target.to_ascii_lowercase();
                    if seen.insert(key) {
                        pattern.add_string(FC_FAMILY, target.as_str());
                    }
                }
            }
        }
        true
    }

    /// Lists fonts matching `pattern` and projects properties in `os` (`FcFontList`).
    pub fn font_list(&self, pattern: &FcPattern, os: &FcObjectSet) -> FcFontSet {
        let req_families: Vec<String> = pattern
            .get_strings(FC_FAMILY)
            .into_iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        let req_outline = pattern.get_bool(FC_OUTLINE, 0).ok();

        let mut out = FcFontSet::new();
        for font in &self.fonts {
            if let Some(need_outline) = req_outline {
                let is_outline = font.get_bool(FC_OUTLINE, 0).unwrap_or(true);
                if is_outline != need_outline {
                    continue;
                }
            }
            if !req_families.is_empty() {
                let matches_family = font
                    .get_strings(FC_FAMILY)
                    .into_iter()
                    .any(|f| req_families.contains(&f.to_ascii_lowercase()));
                if !matches_family {
                    continue;
                }
            }
            out.fonts.push(font.project(os));
        }
        out
    }

    /// Finds the best single matching font pattern (`FcFontMatch`).
    pub fn font_match(&self, pattern: &FcPattern) -> (FcResult, Option<FcPattern>) {
        let (res, set) = self.font_sort(pattern, true);
        if res != FcResult::Match {
            return (FcResult::NoMatch, None);
        }
        match set.fonts.into_iter().next() {
            Some(best) => (FcResult::Match, Some(best)),
            None => (FcResult::NoMatch, None),
        }
    }

    /// Sorts candidate fonts by match quality against `pattern` (`FcFontSort`).
    pub fn font_sort(&self, pattern: &FcPattern, trim: bool) -> (FcResult, FcFontSet) {
        if self.fonts.is_empty() {
            return (FcResult::NoMatch, FcFontSet::new());
        }

        let req_families: Vec<String> = pattern
            .get_strings(FC_FAMILY)
            .into_iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        let req_outline = pattern.get_bool(FC_OUTLINE, 0).ok();
        let req_weight = pattern.get_integer(FC_WEIGHT, 0).unwrap_or(FC_WEIGHT_NORMAL);
        let req_slant = pattern.get_integer(FC_SLANT, 0).unwrap_or(FC_SLANT_ROMAN);
        let req_width = pattern.get_integer(FC_WIDTH, 0).unwrap_or(FC_WIDTH_NORMAL);

        let mut scored: Vec<(usize, i64, usize, &FcPattern)> = Vec::new();
        for (idx, font) in self.fonts.iter().enumerate() {
            if let Some(need_outline) = req_outline {
                let is_outline = font.get_bool(FC_OUTLINE, 0).unwrap_or(true);
                if is_outline != need_outline {
                    continue;
                }
            }

            let font_families: Vec<String> = font
                .get_strings(FC_FAMILY)
                .into_iter()
                .map(|s| s.to_ascii_lowercase())
                .collect();

            let family_rank = req_families
                .iter()
                .position(|rf| font_families.iter().any(|ff| ff == rf))
                .unwrap_or(usize::MAX);

            let weight = font.get_integer(FC_WEIGHT, 0).unwrap_or(FC_WEIGHT_NORMAL);
            let slant = font.get_integer(FC_SLANT, 0).unwrap_or(FC_SLANT_ROMAN);
            let width = font.get_integer(FC_WIDTH, 0).unwrap_or(FC_WIDTH_NORMAL);

            let style_distance = (weight - req_weight).abs() as i64
                + (slant - req_slant).abs() as i64
                + (width - req_width).abs() as i64;

            scored.push((family_rank, style_distance, idx, font));
        }

        if scored.is_empty() {
            return (FcResult::NoMatch, FcFontSet::new());
        }

        // If the query specifically requested families and none matched at all,
        // `FcFontMatch` / `FcFontSort` with no fallback candidates still checks
        // whether any font in the set matched when trimming for direct selection.
        scored.sort_by_key(|&(rank, dist, idx, _)| (rank, dist, idx));

        let mut out = FcFontSet::new();
        let mut seen_families = HashSet::new();
        for (rank, _, _, font) in scored {
            if trim {
                if let Ok(fam) = font.get_string(FC_FAMILY, 0) {
                    let lc = fam.to_ascii_lowercase();
                    if rank == usize::MAX && !seen_families.insert(lc) {
                        continue;
                    }
                    seen_families.insert(fam.to_ascii_lowercase());
                }
            }
            out.fonts.push(font.clone());
        }

        if out.fonts.is_empty() {
            (FcResult::NoMatch, out)
        } else {
            (FcResult::Match, out)
        }
    }
}

// ============================================================================
// VLC Font & Family Representations (`platform_fonts.h` / `backends.h`)
// ============================================================================

/// Representation of a font face (`vlc_font_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFont {
    pub fontfile: String,
    pub index: i32,
    pub flags: u32,
}

impl VlcFont {
    /// Creates a new font (`NewFont`).
    pub fn new(fontfile: impl Into<String>, index: i32, flags: u32) -> Self {
        Self {
            fontfile: fontfile.into(),
            index,
            flags,
        }
    }
}

/// Representation of a font family (`vlc_family_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<VlcFont>,
}

impl VlcFamily {
    /// Creates a new family (`NewFamily` / `NewFamilyFromMixedCase`).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fonts: Vec::new(),
        }
    }
}

/// Candidate family query list (`fontfamilies_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamilies {
    pub key: String,
    pub families: Vec<String>,
}

impl FontFamilies {
    pub fn new(key: impl Into<String>, families: Vec<String>) -> Self {
        Self {
            key: key.into(),
            families,
        }
    }
}

/// Font selector state mirroring `vlc_font_select_t`.
#[derive(Debug, Clone, Default)]
pub struct VlcFontSelect {
    /// Master list of resolved families (`p_families`).
    pub families: Vec<VlcFamily>,
    /// Lowercase family key -> index in `families` (`family_map`).
    pub family_map: HashMap<String, usize>,
    /// Cache key -> ordered fallback family list (`fallback_map`).
    pub fallback_map: HashMap<String, Vec<VlcFamily>>,
    /// Counter for fallback naming (`i_fallback_counter`).
    pub fallback_counter: i32,
    /// Diagnostic microsecond timing of last prepare (`vlc_tick_now() - ts`).
    pub last_prepare_duration: VlcTick,
}

impl VlcFontSelect {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates or retrieves a family in the master list (`NewFamily`).
    fn get_or_insert_family(&mut self, lc_name: &str) -> usize {
        if let Some(&idx) = self.family_map.get(lc_name) {
            return idx;
        }
        let idx = self.families.len();
        self.families.push(VlcFamily::new(lc_name));
        self.family_map.insert(lc_name.to_string(), idx);
        idx
    }
}

// ============================================================================
// Core FontConfig Backend State & Logic (`fontconfig.c`)
// ============================================================================

/// Encapsulates the static Fontconfig state (`config` + `refs`) from `fontconfig.c`.
#[derive(Debug, Default)]
pub struct FontConfigContext {
    config: Option<FcConfig>,
    refs: usize,
}

impl FontConfigContext {
    /// Creates an unprepared `FontConfigContext`.
    pub const fn new() -> Self {
        Self {
            config: None,
            refs: 0,
        }
    }

    /// Returns current reference count (`refs`).
    pub fn ref_count(&self) -> usize {
        self.refs
    }

    /// Returns whether the Fontconfig database is currently loaded.
    pub fn is_prepared(&self) -> bool {
        self.config.is_some()
    }

    /// Returns a shared reference to the loaded `FcConfig`, if prepared.
    pub fn config(&self) -> Option<&FcConfig> {
        self.config.as_ref()
    }

    /// Returns a mutable reference to the loaded `FcConfig`, if prepared.
    pub fn config_mut(&mut self) -> Option<&mut FcConfig> {
        self.config.as_mut()
    }

    /// Prepares the Fontconfig database (`FontConfig_Prepare`).
    ///
    /// Increments the internal reference count and initializes the Fontconfig
    /// database on the first caller (`refs` 0 -> 1). Subsequent callers share
    /// the loaded configuration.
    pub fn prepare(&mut self, fs: &mut VlcFontSelect) -> VlcResult<()> {
        if self.refs > 0 {
            self.refs += 1;
            return Ok(());
        }

        let start = Instant::now();
        let mut cfg = FcConfig::load_with_defaults();
        if !cfg.build_fonts() {
            return Err(VlcError::NoMem);
        }

        self.config = Some(cfg);
        self.refs = 1;
        fs.last_prepare_duration = start.elapsed().as_micros().min(i64::MAX as u128) as VlcTick;
        Ok(())
    }

    /// Prepares with a caller-provided [`FcConfig`] (useful for deterministic testing
    /// or custom font databases without reading host system directories).
    pub fn prepare_with_config(&mut self, fs: &mut VlcFontSelect, mut cfg: FcConfig) -> VlcResult<()> {
        if self.refs > 0 {
            self.refs += 1;
            return Ok(());
        }

        let start = Instant::now();
        if !cfg.build_fonts() {
            return Err(VlcError::NoMem);
        }

        self.config = Some(cfg);
        self.refs = 1;
        fs.last_prepare_duration = start.elapsed().as_micros().min(i64::MAX as u128) as VlcTick;
        Ok(())
    }

    /// Decrements the reference count and destroys the config on zero (`FontConfig_Unprepare`).
    pub fn unprepare(&mut self, _fs: &mut VlcFontSelect) -> VlcResult<()> {
        if self.refs == 0 {
            return Err(VlcError::Generic(
                "FontConfig_Unprepare called when refs == 0".to_string(),
            ));
        }
        self.refs -= 1;
        if self.refs == 0 {
            self.config = None;
        }
        Ok(())
    }

    /// Applies default substitutions (`FontConfig_DefaultSubstitute`).
    pub fn default_substitute(&self, pattern: &mut FcPattern) {
        if let Some(cfg) = &self.config {
            cfg.default_substitute(pattern);
        }
    }

    /// Extracts font file, index, weight, and slant from `pat` and adds a `VlcFont`
    /// to `family` (`FontConfig_AddFromFcPattern`).
    ///
    /// Fonts with `FC_WEIGHT < FC_WEIGHT_NORMAL` or missing `FC_FILE` are ignored,
    /// matching upstream VLC behavior.
    pub fn add_from_fc_pattern(pat: &FcPattern, family: &mut VlcFamily) {
        let index = pat.get_integer(FC_INDEX, 0).unwrap_or(0);

        let weight = pat.get_integer(FC_WEIGHT, 0).unwrap_or(FC_WEIGHT_NORMAL);
        if weight < FC_WEIGHT_NORMAL {
            return;
        }

        let slant = pat.get_integer(FC_SLANT, 0).unwrap_or(FC_SLANT_ROMAN);

        let Ok(fontfile) = pat.get_string(FC_FILE, 0) else {
            return;
        };

        let mut flags = 0u32;
        if weight > FC_WEIGHT_NORMAL {
            flags |= VLC_FONT_FLAG_BOLD;
        }
        if slant != FC_SLANT_ROMAN {
            flags |= VLC_FONT_FLAG_ITALIC;
        }

        family.fonts.push(VlcFont::new(fontfile, index, flags));
    }

    /// Populates faces for `family` using a two-pass width filter (`FontConfig_FillFaces`).
    ///
    /// Pass 0 enforces `FC_WIDTH == FC_WIDTH_NORMAL` (when `FC_WIDTH` is present);
    /// if pass 0 yields no fonts, pass 1 relaxes the width constraint.
    pub fn fill_faces(&self, family: &mut VlcFamily) {
        let Some(cfg) = &self.config else {
            return;
        };
        if !family.fonts.is_empty() {
            return;
        }

        let mut pat = FcPattern::new();
        pat.add_string(FC_FAMILY, family.name.as_str());
        pat.add_bool(FC_OUTLINE, true);

        let os = FcObjectSet::build([FC_FILE, FC_SLANT, FC_WEIGHT, FC_INDEX, FC_WIDTH]);
        let font_set = cfg.font_list(&pat, &os);

        for pass in 0..2 {
            if !family.fonts.is_empty() {
                break;
            }
            for p_pat in &font_set.fonts {
                if pass == 0 {
                    if let Ok(width) = p_pat.get_integer(FC_WIDTH, 0) {
                        if width != FC_WIDTH_NORMAL {
                            continue;
                        }
                    }
                }
                Self::add_from_fc_pattern(p_pat, family);
            }
        }
    }

    /// Selects the best matching family among `families` (`FontConfig_SelectAmongFamilies`).
    ///
    /// Returns `Ok(Some(idx))` pointing into `fs.families`, or `Ok(None)` if no
    /// matching font exists.
    pub fn select_among_families(
        &self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
    ) -> VlcResult<Option<usize>> {
        let cfg = self
            .config
            .as_ref()
            .ok_or_else(|| VlcError::Generic("FontConfig not prepared".to_string()))?;

        let mut pat = FcPattern::new();
        for name in &families.families {
            pat.add_string(FC_FAMILY, name.as_str());
        }
        pat.add_bool(FC_OUTLINE, true);

        self.default_substitute(&mut pat);
        if !cfg.config_substitute(&mut pat, FcMatchKind::Pattern) {
            return Err(VlcError::Generic("FcConfigSubstitute failed".to_string()));
        }

        let (result, match_pat) = cfg.font_match(&pat);
        if result == FcResult::NoMatch {
            return Ok(None);
        }
        let Some(p_matchpat) = match_pat else {
            return Err(VlcError::Generic("FcFontMatch returned no pattern".to_string()));
        };

        let matched_family = p_matchpat
            .get_string(FC_FAMILY, 0)
            .map_err(|_| VlcError::Generic("Matched pattern missing FC_FAMILY".to_string()))?;

        let lc_name = matched_family.to_lowercase();
        let family_idx = fs.get_or_insert_family(&lc_name);
        self.fill_faces(&mut fs.families[family_idx]);

        Ok(Some(family_idx))
    }

    /// Selects a single family by lowercase name (`FontConfig_GetFamily`).
    pub fn get_family(&self, fs: &mut VlcFontSelect, lc_name: &str) -> VlcResult<Option<usize>> {
        let families = FontFamilies::new(lc_name, vec![lc_name.to_string()]);
        self.select_among_families(fs, &families)
    }

    /// Resolves and caches an ordered fallback family list (`FontConfig_GetFallbacksAmongFamilies`).
    pub fn get_fallbacks_among_families(
        &self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
        _codepoint: u32,
    ) -> VlcResult<Vec<VlcFamily>> {
        if let Some(cached) = fs.fallback_map.get(&families.key) {
            return Ok(cached.clone());
        }

        let cfg = self
            .config
            .as_ref()
            .ok_or_else(|| VlcError::Generic("FontConfig not prepared".to_string()))?;

        let mut pattern = FcPattern::new();
        for name in &families.families {
            pattern.add_string(FC_FAMILY, name.as_str());
        }
        pattern.add_bool(FC_OUTLINE, true);

        let mut fallback_list: Vec<VlcFamily> = Vec::new();
        if cfg.config_substitute(&mut pattern, FcMatchKind::Pattern) {
            self.default_substitute(&mut pattern);
            let (_, font_set) = cfg.font_sort(&pattern, true);
            for font_pat in &font_set.fonts {
                let Ok(name) = font_pat.get_string(FC_FAMILY, 0) else {
                    continue;
                };
                let is_dup_of_current = fallback_list
                    .last()
                    .is_some_and(|cur| cur.name.eq_ignore_ascii_case(name));
                if !is_dup_of_current {
                    fallback_list.push(VlcFamily::new(name));
                }
            }
        }

        if !fallback_list.is_empty() {
            fs.fallback_map
                .insert(families.key.clone(), fallback_list.clone());
        }

        Ok(fallback_list)
    }
}

// ============================================================================
// Process-Wide Synchronized C-API Equivalents (`fontconfig.c` static globals)
// ============================================================================

static FONTCONFIG_STATE: Mutex<FontConfigContext> = Mutex::new(FontConfigContext::new());

/// Process-wide `FontConfig_Prepare` wrapper protected by a static mutex.
pub fn FontConfig_Prepare(fs: &mut VlcFontSelect) -> VlcResult<()> {
    let mut ctx = FONTCONFIG_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ctx.prepare(fs)
}

/// Process-wide `FontConfig_Unprepare` wrapper protected by a static mutex.
pub fn FontConfig_Unprepare(fs: &mut VlcFontSelect) -> VlcResult<()> {
    let mut ctx = FONTCONFIG_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ctx.unprepare(fs)
}

/// Process-wide `FontConfig_SelectAmongFamilies` wrapper.
pub fn FontConfig_SelectAmongFamilies(
    fs: &mut VlcFontSelect,
    families: &FontFamilies,
) -> VlcResult<Option<usize>> {
    let ctx = FONTCONFIG_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ctx.select_among_families(fs, families)
}

/// Process-wide `FontConfig_GetFamily` wrapper.
pub fn FontConfig_GetFamily(fs: &mut VlcFontSelect, lc_name: &str) -> VlcResult<Option<usize>> {
    let ctx = FONTCONFIG_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ctx.get_family(fs, lc_name)
}

/// Process-wide `FontConfig_GetFallbacksAmongFamilies` wrapper.
pub fn FontConfig_GetFallbacksAmongFamilies(
    fs: &mut VlcFontSelect,
    families: &FontFamilies,
    codepoint: u32,
) -> VlcResult<Vec<VlcFamily>> {
    let ctx = FONTCONFIG_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ctx.get_fallbacks_among_families(fs, families, codepoint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_font_pattern(
        family: &str,
        file: &str,
        weight: i32,
        slant: i32,
        width: i32,
        index: i32,
    ) -> FcPattern {
        let mut p = FcPattern::new();
        p.add_string(FC_FAMILY, family);
        p.add_string(FC_FILE, file);
        p.add_integer(FC_WEIGHT, weight);
        p.add_integer(FC_SLANT, slant);
        p.add_integer(FC_WIDTH, width);
        p.add_integer(FC_INDEX, index);
        p.add_bool(FC_OUTLINE, true);
        p
    }

    #[test]
    fn add_from_pattern_filters_thin_weight_and_maps_style_flags() {
        let mut family = VlcFamily::new("dejavu sans");

        // Weight below FC_WEIGHT_NORMAL (80) must be ignored.
        let thin = make_font_pattern(
            "DejaVu Sans",
            "/fonts/DejaVuSans-Thin.ttf",
            FC_WEIGHT_LIGHT,
            FC_SLANT_ROMAN,
            FC_WIDTH_NORMAL,
            0,
        );
        FontConfigContext::add_from_fc_pattern(&thin, &mut family);
        assert!(family.fonts.is_empty());

        // Bold + Italic maps to both VLC_FONT_FLAG_BOLD and VLC_FONT_FLAG_ITALIC.
        let bold_italic = make_font_pattern(
            "DejaVu Sans",
            "/fonts/DejaVuSans-BoldOblique.ttf",
            FC_WEIGHT_BOLD,
            FC_SLANT_OBLIQUE,
            FC_WIDTH_NORMAL,
            2,
        );
        FontConfigContext::add_from_fc_pattern(&bold_italic, &mut family);
        assert_eq!(family.fonts.len(), 1);
        assert_eq!(family.fonts[0].fontfile, "/fonts/DejaVuSans-BoldOblique.ttf");
        assert_eq!(family.fonts[0].index, 2);
        assert_eq!(
            family.fonts[0].flags,
            VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC
        );
    }

    #[test]
    fn fill_faces_prefers_normal_width_and_relaxes_when_none_match() {
        let mut cfg = FcConfig::new();
        cfg.add_font(make_font_pattern(
            "Noto Sans",
            "/fonts/NotoSans-Condensed.ttf",
            FC_WEIGHT_NORMAL,
            FC_SLANT_ROMAN,
            FC_WIDTH_CONDENSED,
            0,
        ));
        cfg.add_font(make_font_pattern(
            "Noto Sans",
            "/fonts/NotoSans-Regular.ttf",
            FC_WEIGHT_NORMAL,
            FC_SLANT_ROMAN,
            FC_WIDTH_NORMAL,
            0,
        ));
        cfg.add_font(make_font_pattern(
            "NarrowOnly",
            "/fonts/NarrowOnly.ttf",
            FC_WEIGHT_NORMAL,
            FC_SLANT_ROMAN,
            FC_WIDTH_CONDENSED,
            1,
        ));

        let mut ctx = FontConfigContext::new();
        let mut fs = VlcFontSelect::new();
        ctx.prepare_with_config(&mut fs, cfg).unwrap();

        // Pass 0 finds Normal width and skips Condensed.
        let idx = ctx.get_family(&mut fs, "noto sans").unwrap().unwrap();
        assert_eq!(fs.families[idx].fonts.len(), 1);
        assert_eq!(fs.families[idx].fonts[0].fontfile, "/fonts/NotoSans-Regular.ttf");

        // Pass 0 finds nothing for NarrowOnly, so Pass 1 relaxes width and picks Condensed.
        let idx_narrow = ctx.get_family(&mut fs, "narrowonly").unwrap().unwrap();
        assert_eq!(fs.families[idx_narrow].fonts.len(), 1);
        assert_eq!(fs.families[idx_narrow].fonts[0].fontfile, "/fonts/NarrowOnly.ttf");
        assert_eq!(fs.families[idx_narrow].fonts[0].index, 1);
    }

    #[test]
    fn select_returns_none_when_database_has_no_match() {
        let mut ctx = FontConfigContext::new();
        let mut fs = VlcFontSelect::new();
        ctx.prepare_with_config(&mut fs, FcConfig::new()).unwrap();
        assert_eq!(ctx.get_family(&mut fs, "nonexistent"), Ok(None));
    }

    #[test]
    fn select_and_fallbacks_resolve_aliases_dedup_and_cache() {
        let mut cfg = FcConfig::load_with_defaults();
        cfg.add_font(make_font_pattern(
            "DejaVu Sans",
            "/fonts/DejaVuSans.ttf",
            FC_WEIGHT_NORMAL,
            FC_SLANT_ROMAN,
            FC_WIDTH_NORMAL,
            0,
        ));
        cfg.add_font(make_font_pattern(
            "DejaVu Sans",
            "/fonts/DejaVuSans-Bold.ttf",
            FC_WEIGHT_BOLD,
            FC_SLANT_ROMAN,
            FC_WIDTH_NORMAL,
            0,
        ));
        cfg.add_font(make_font_pattern(
            "Liberation Sans",
            "/fonts/LiberationSans.ttf",
            FC_WEIGHT_NORMAL,
            FC_SLANT_ROMAN,
            FC_WIDTH_NORMAL,
            0,
        ));

        let mut ctx = FontConfigContext::new();
        let mut fs = VlcFontSelect::new();
        ctx.prepare_with_config(&mut fs, cfg).unwrap();

        // "sans-serif" resolves via default substitute rule to "dejavu sans".
        let idx = ctx.get_family(&mut fs, "sans-serif").unwrap().unwrap();
        assert_eq!(fs.families[idx].name, "dejavu sans");
        assert_eq!(fs.families[idx].fonts.len(), 2);

        // Fallback list preserves mixed case and deduplicates consecutive DejaVu Sans entries.
        let query = FontFamilies::new("sans-key", vec!["sans-serif".to_string()]);
        let fallbacks = ctx.get_fallbacks_among_families(&mut fs, &query, 0x0041).unwrap();
        let names: Vec<&str> = fallbacks.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["DejaVu Sans", "Liberation Sans"]);
        assert!(fs.fallback_map.contains_key("sans-key"));
    }

    #[test]
    fn prepare_and_unprepare_reference_counting_lifecycle() {
        let mut fs = VlcFontSelect::new();
        assert_eq!(FontConfig_Prepare(&mut fs), Ok(()));
        assert_eq!(FontConfig_Prepare(&mut fs), Ok(()));
        assert_eq!(FontConfig_Unprepare(&mut fs), Ok(()));
        assert_eq!(FontConfig_Unprepare(&mut fs), Ok(()));
        assert!(FontConfig_Unprepare(&mut fs).is_err());
    }
}
