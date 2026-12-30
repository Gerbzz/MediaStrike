//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/fonts/backends.h`.
//!
//! Upstream provenance:
//! - File: `modules/text_renderer/freetype/fonts/backends.h`
//! - Copyright (C) 2002 - 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the freetype font configuration backend context (`VlcFontSelect`,
//! corresponding to `struct vlc_font_select_t`), selector/fallback callback
//! traits (`FontSelectorBackend`), bounded lookup LRU cache (`VlcLru`),
//! dictionary maps (`VlcDictionary`), master/fallback family ownership types,
//! and platform-specific selector interfaces for FontConfig, DirectWrite,
//! Win32, CoreText, and Android.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Unicode scalar/codepoint representation matching VLC `uni_char_t`.
pub type UniChar = u32;

/// Default capacity for the font family lookup LRU cache.
pub const DEFAULT_FAMILIES_LRU_CAPACITY: usize = 64;

/// Maximum fallback chain recursion/iteration counter guard.
pub const DEFAULT_FALLBACK_COUNTER_INIT: i32 = 0;

/// Lightweight reference handle for `vlc_object_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObjectRef {
    pub id: u64,
    pub label: String,
}

/// Lightweight reference handle for `filter_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcFilterRef {
    pub id: u64,
    pub name: String,
}

/// Representation of a FreeType stream (`FT_Stream`) returned by
/// `DWrite_GetFontStream`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtStream {
    pub index: i32,
    pub data: Vec<u8>,
    pub cursor: usize,
}

impl FtStream {
    /// Creates a new stream over raw font bytes for the given font index.
    pub fn new(index: i32, data: Vec<u8>) -> Self {
        Self {
            index,
            data,
            cursor: 0,
        }
    }

    /// Returns total byte length of the font stream.
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Reads up to `buf.len()` bytes from the current stream cursor.
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        if self.cursor >= self.data.len() {
            return 0;
        }
        let available = &self.data[self.cursor..];
        let count = available.len().min(buf.len());
        buf[..count].copy_from_slice(&available[..count]);
        self.cursor += count;
        count
    }

    /// Seeks the stream cursor to `offset`, returning an error if out of bounds.
    pub fn seek(&mut self, offset: usize) -> VlcResult<()> {
        if offset > self.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "stream offset {offset} exceeds size {}",
                self.data.len()
            )));
        }
        self.cursor = offset;
        Ok(())
    }
}

/// Individual font face descriptor (`vlc_font_t`) owned by a `VlcFamily`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFont {
    pub font_file: String,
    pub face_index: i32,
    pub bold: bool,
    pub italic: bool,
}

impl VlcFont {
    /// Constructs a new font face entry.
    pub fn new(font_file: impl Into<String>, face_index: i32, bold: bool, italic: bool) -> Self {
        Self {
            font_file: font_file.into(),
            face_index,
            bold,
            italic,
        }
    }
}

/// Font family descriptor (`vlc_family_t`) holding owned `VlcFont` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<VlcFont>,
}

impl VlcFamily {
    /// Creates an empty font family with the given canonical name.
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

/// Ordered candidate font families query (`fontfamilies_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontFamilies {
    pub families: Vec<String>,
    pub default_font: Option<String>,
}

impl FontFamilies {
    /// Creates a new `FontFamilies` query list.
    pub fn new(families: Vec<String>, default_font: Option<String>) -> Self {
        Self {
            families,
            default_font,
        }
    }

    /// Returns `true` when there are no family names and no default font.
    pub fn is_empty(&self) -> bool {
        self.families.is_empty() && self.default_font.is_none()
    }
}

/// Handle referencing a `VlcFamily` stored in `VlcFontSelect::families`
/// (the master list).
///
/// Mirrors the C pointer semantics documented in `backends.h`:
/// - `family_map` maps names to entries in the master list.
/// - `fallback_map` stores fallback lists referencing entries in the master
///   list rather than duplicating owned font lists.
pub type FamilyId = usize;

/// Safe Rust equivalent of `vlc_dictionary_t` keyed by family/font string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDictionary<V> {
    entries: HashMap<String, V>,
}

impl<V> Default for VlcDictionary<V> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl<V> VlcDictionary<V> {
    /// Creates an empty dictionary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an entry under `key`.
    pub fn insert(&mut self, key: impl Into<String>, value: V) -> Option<V> {
        self.entries.insert(key.into(), value)
    }

    /// Retrieves a shared reference to the value for `key`.
    pub fn get(&self, key: &str) -> Option<&V> {
        self.entries.get(key)
    }

    /// Retrieves a mutable reference to the value for `key`.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.entries.get_mut(key)
    }

    /// Checks whether `key` is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Removes `key`, returning its previous value if present.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        self.entries.remove(key)
    }

    /// Clears all dictionary entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of entries in the dictionary.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the dictionary is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Bounded LRU cache mirroring `vlc_lru` (`../lru.h`) used by
/// `vlc_font_select_t::families_lookup_lru` to bound cached family lookups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLru<V = Option<FamilyId>> {
    capacity: usize,
    order: VecDeque<String>,
    map: HashMap<String, V>,
}

impl<V> VlcLru<V> {
    /// Creates a new LRU cache with the requested maximum capacity (clamped to >= 1).
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            capacity,
            order: VecDeque::with_capacity(capacity),
            map: HashMap::with_capacity(capacity),
        }
    }

    /// Returns the configured maximum entry count.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the current number of cached entries.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Returns `true` when the cache holds no entries.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Looks up `key`, promoting it to most-recently-used on hit.
    pub fn get(&mut self, key: &str) -> Option<&V> {
        if !self.map.contains_key(key) {
            return None;
        }
        self.promote_key(key);
        self.map.get(key)
    }

    /// Inserts or updates `key` with `value`, evicting the least-recently-used
    /// entry if the cache is at capacity.
    pub fn insert(&mut self, key: impl Into<String>, value: V) -> Option<(String, V)> {
        let key = key.into();
        if self.map.contains_key(&key) {
            self.promote_key(&key);
            self.map.insert(key, value);
            return None;
        }

        let evicted = if self.map.len() >= self.capacity {
            self.order.pop_front().and_then(|old_key| {
                self.map.remove(&old_key).map(|old_val| (old_key, old_val))
            })
        } else {
            None
        };

        self.order.push_back(key.clone());
        self.map.insert(key, value);
        evicted
    }

    /// Clears all entries from the LRU cache.
    pub fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }

    fn promote_key(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            if let Some(existing) = self.order.remove(pos) {
                self.order.push_back(existing);
            }
        }
    }
}

/// Platform-specific state for DirectWrite (`_WIN32`: `p_dw_sys`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DWriteSystemState {
    pub initialized: bool,
    pub font_streams: Vec<FtStream>,
}

/// Platform-specific selector state corresponding to `#ifdef` fields in
/// `struct vlc_font_select_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlatformFontState {
    /// `_WIN32`: DirectWrite system handle state (`p_dw_sys`).
    pub dw_sys: Option<DWriteSystemState>,
    /// `_WIN32`: `fontlinking_map`.
    pub fontlinking_map: VlcDictionary<Vec<String>>,
    /// `__APPLE__`: `fontfile_map`.
    pub fontfile_map: VlcDictionary<String>,
    /// `HAVE_FONTCONFIG`: prepared configuration flag.
    pub fontconfig_prepared: bool,
    /// `__ANDROID__`: prepared font map flag.
    pub android_prepared: bool,
}

/// Identifies the active platform font backend declared in `backends.h`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum FontBackendKind {
    FontConfig,
    DirectWrite,
    Win32Gdi,
    CoreText,
    Android,
}

/// Selector callbacks corresponding to `pf_select_family`,
/// `pf_select_among_families`, `pf_get_fallbacks`, and
/// `pf_get_fallbacks_among_families` in `struct vlc_font_select_t`.
///
/// Per `backends.h`:
/// - `Ok(Some(...))` or `Ok(None)` indicates `VLC_SUCCESS` (valid result,
///   where `None` / empty means no match was found).
/// - `Err(...)` indicates a temporary or backend error.
pub trait FontSelectorBackend {
    /// Returns which platform backend kind this implementation provides.
    fn backend_kind(&self) -> FontBackendKind;

    /// Equivalent to `pf_select_family`.
    fn select_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;

    /// Equivalent to `pf_select_among_families`.
    /// Default implementation iterates candidate families and returns the first match.
    fn select_among_families(
        &mut self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
    ) -> VlcResult<Option<FamilyId>> {
        for candidate in &families.families {
            if let Some(id) = self.select_family(fs, candidate)? {
                return Ok(Some(id));
            }
        }
        if let Some(default_font) = &families.default_font {
            return self.select_family(fs, default_font);
        }
        Ok(None)
    }

    /// Equivalent to `pf_get_fallbacks`.
    fn get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;

    /// Equivalent to `pf_get_fallbacks_among_families`.
    /// Default implementation collects non-duplicate fallback family IDs across candidates.
    fn get_fallbacks_among_families(
        &mut self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>> {
        let mut combined = Vec::new();
        for candidate in &families.families {
            for id in self.get_fallbacks(fs, candidate, codepoint)? {
                if !combined.contains(&id) {
                    combined.push(id);
                }
            }
        }
        if combined.is_empty() {
            if let Some(default_font) = &families.default_font {
                for id in self.get_fallbacks(fs, default_font, codepoint)? {
                    if !combined.contains(&id) {
                        combined.push(id);
                    }
                }
            }
        }
        Ok(combined)
    }
}

/// Platform-specific FontConfig backend operations (`HAVE_FONTCONFIG`):
/// `FontConfig_Prepare`, `FontConfig_Unprepare`, `FontConfig_GetFamily`,
/// `FontConfig_SelectAmongFamilies`, `FontConfig_GetFallbacksAmongFamilies`.
pub trait FontConfigBackendOps {
    fn fontconfig_prepare(&mut self, fs: &mut VlcFontSelect) -> VlcResult<()>;
    fn fontconfig_unprepare(&mut self, fs: &mut VlcFontSelect);
    fn fontconfig_get_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;
    fn fontconfig_select_among_families(
        &mut self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
    ) -> VlcResult<Option<FamilyId>>;
    fn fontconfig_get_fallbacks_among_families(
        &mut self,
        fs: &mut VlcFontSelect,
        families: &FontFamilies,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;
}

/// Platform-specific DirectWrite backend operations (`_WIN32`):
/// `InitDWrite`, `ReleaseDWrite`, `DWrite_GetFamily`, `DWrite_GetFallbacks`,
/// `DWrite_GetFontStream`.
pub trait DWriteBackendOps {
    fn init_dwrite(&mut self, fs: &mut VlcFontSelect) -> VlcResult<()>;
    fn release_dwrite(&mut self, fs: &mut VlcFontSelect) -> VlcResult<()>;
    fn dwrite_get_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;
    fn dwrite_get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;
    fn dwrite_get_font_stream(
        &mut self,
        fs: &mut VlcFontSelect,
        index: i32,
    ) -> VlcResult<FtStream>;
}

/// Platform-specific Win32 desktop GDI backend operations (`WINAPI_PARTITION_DESKTOP`):
/// `Win32_GetFamily`, `Win32_GetFallbacks`.
pub trait Win32BackendOps {
    fn win32_get_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;
    fn win32_get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;
}

/// Platform-specific Apple CoreText backend operations (`__APPLE__`):
/// `CoreText_GetFamily`, `CoreText_GetFallbacks`, `CoreText_FreeFaces`.
pub trait CoreTextBackendOps {
    fn coretext_get_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;
    fn coretext_get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;
    fn coretext_free_faces(&mut self, fs: &mut VlcFontSelect);
}

/// Platform-specific Android backend operations (`__ANDROID__`):
/// `Android_Prepare`, `Android_GetFamily`, `Android_GetFallbacks`.
pub trait AndroidBackendOps {
    fn android_prepare(&mut self, fs: &mut VlcFontSelect) -> VlcResult<()>;
    fn android_get_family(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
    ) -> VlcResult<Option<FamilyId>>;
    fn android_get_fallbacks(
        &mut self,
        fs: &mut VlcFontSelect,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>>;
}

/// Safe pure-Rust representation of `struct vlc_font_select_t`.
///
/// Owns the master family list (`families`), the bounded lookup LRU cache
/// (`families_lookup_lru`), the name-to-family map (`family_map`), the
/// fallback reference map (`fallback_map`), `fallback_counter`, and
/// platform-specific state (`platform`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFontSelect {
    pub obj: Option<VlcObjectRef>,
    pub filter: Option<VlcFilterRef>,

    /// Master family list owning all `VlcFamily` and `VlcFont` entries
    /// (corresponds to `p_families`, freed via `free_families_and_fonts`).
    pub families: Vec<VlcFamily>,

    /// Bounded LRU cache limiting cached lookups of uncontrolled family names
    /// (corresponds to `families_lookup_lru`).
    pub families_lookup_lru: VlcLru<Option<FamilyId>>,

    /// Maps a family name to a `FamilyId` within `families`
    /// (corresponds to `family_map`).
    pub family_map: VlcDictionary<FamilyId>,

    /// Maps a family name to a fallback list of `FamilyId` references into `families`
    /// (corresponds to `fallback_map`, freed via `free_families`).
    pub fallback_map: VlcDictionary<Vec<FamilyId>>,

    /// Corresponds to `i_fallback_counter`.
    pub fallback_counter: i32,

    /// Platform-specific state (`p_dw_sys`, `fontlinking_map`, `fontfile_map`, etc.).
    pub platform: PlatformFontState,
}

impl Default for VlcFontSelect {
    fn default() -> Self {
        Self::new(DEFAULT_FAMILIES_LRU_CAPACITY)
    }
}

impl VlcFontSelect {
    /// Creates a new `VlcFontSelect` instance with the given LRU cache capacity.
    pub fn new(lru_capacity: usize) -> Self {
        Self {
            obj: None,
            filter: None,
            families: Vec::new(),
            families_lookup_lru: VlcLru::new(lru_capacity),
            family_map: VlcDictionary::new(),
            fallback_map: VlcDictionary::new(),
            fallback_counter: DEFAULT_FALLBACK_COUNTER_INIT,
            platform: PlatformFontState::default(),
        }
    }

    /// Registers a `VlcFamily` into the master list (`families`) and indexes it
    /// in `family_map`, returning its `FamilyId`.
    pub fn register_family(&mut self, family: VlcFamily) -> FamilyId {
        let normalized_name = family.name.clone();
        if let Some(&existing_id) = self.family_map.get(&normalized_name) {
            self.families[existing_id] = family;
            self.families_lookup_lru
                .insert(normalized_name, Some(existing_id));
            return existing_id;
        }
        let id = self.families.len();
        self.families.push(family);
        self.family_map.insert(normalized_name.clone(), id);
        self.families_lookup_lru.insert(normalized_name, Some(id));
        id
    }

    /// Retrieves a master-list family by `FamilyId`.
    pub fn get_family_by_id(&self, id: FamilyId) -> Option<&VlcFamily> {
        self.families.get(id)
    }

    /// Looks up a family by name via `families_lookup_lru` first, falling back
    /// to `family_map` and populating the LRU cache.
    pub fn lookup_cached_family(&mut self, family_name: &str) -> Option<FamilyId> {
        if let Some(&cached) = self.families_lookup_lru.get(family_name) {
            return cached;
        }
        let found = self.family_map.get(family_name).copied();
        self.families_lookup_lru.insert(family_name, found);
        found
    }

    /// Records a fallback list of master-list `FamilyId`s under `key` in `fallback_map`.
    /// Validates that every `FamilyId` exists in the master list.
    pub fn set_fallbacks(&mut self, key: impl Into<String>, ids: Vec<FamilyId>) -> VlcResult<()> {
        for &id in &ids {
            if id >= self.families.len() {
                return Err(VlcError::InvalidArg(format!(
                    "fallback family id {id} out of range ({} master families)",
                    self.families.len()
                )));
            }
        }
        self.fallback_map.insert(key, ids);
        Ok(())
    }

    /// Resolves a fallback list from `fallback_map` into `&VlcFamily` slices.
    pub fn get_fallback_families(&self, key: &str) -> Vec<&VlcFamily> {
        match self.fallback_map.get(key) {
            Some(ids) => ids
                .iter()
                .filter_map(|&id| self.families.get(id))
                .collect(),
            None => Vec::new(),
        }
    }

    /// Increments and returns the fallback counter (`i_fallback_counter`).
    pub fn next_fallback_counter(&mut self) -> i32 {
        self.fallback_counter = self.fallback_counter.saturating_add(1);
        self.fallback_counter
    }

    /// Frees fallback reference lists only (`FreeFamilies()`), leaving the
    /// master `families` list and `VlcFont` entries intact.
    pub fn free_families(&mut self) {
        self.fallback_map.clear();
    }

    /// Frees both fallback lists and the master family/font lists
    /// (`FreeFamiliesAndFonts()`), clearing `family_map`, `fallback_map`,
    /// `families_lookup_lru`, and platform caches.
    pub fn free_families_and_fonts(&mut self) {
        self.fallback_map.clear();
        self.family_map.clear();
        self.families_lookup_lru.clear();
        self.families.clear();
        self.platform.fontlinking_map.clear();
        self.platform.fontfile_map.clear();
        self.fallback_counter = DEFAULT_FALLBACK_COUNTER_INIT;
    }

    /// Dispatches `pf_select_family` using `backend`, caching the result in `families_lookup_lru`.
    pub fn select_family_with<B: FontSelectorBackend>(
        &mut self,
        backend: &mut B,
        family: &str,
    ) -> VlcResult<Option<FamilyId>> {
        if let Some(&cached) = self.families_lookup_lru.get(family) {
            return Ok(cached);
        }
        let result = backend.select_family(self, family)?;
        self.families_lookup_lru.insert(family, result);
        Ok(result)
    }

    /// Dispatches `pf_select_among_families` using `backend`.
    pub fn select_among_families_with<B: FontSelectorBackend>(
        &mut self,
        backend: &mut B,
        families: &FontFamilies,
    ) -> VlcResult<Option<FamilyId>> {
        backend.select_among_families(self, families)
    }

    /// Dispatches `pf_get_fallbacks` using `backend`.
    pub fn get_fallbacks_with<B: FontSelectorBackend>(
        &mut self,
        backend: &mut B,
        family: &str,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>> {
        backend.get_fallbacks(self, family, codepoint)
    }

    /// Dispatches `pf_get_fallbacks_among_families` using `backend`.
    pub fn get_fallbacks_among_families_with<B: FontSelectorBackend>(
        &mut self,
        backend: &mut B,
        families: &FontFamilies,
        codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>> {
        backend.get_fallbacks_among_families(self, families, codepoint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSelectorBackend {
        kind: FontBackendKind,
        fail_family: Option<String>,
    }

    impl FontSelectorBackend for MockSelectorBackend {
        fn backend_kind(&self) -> FontBackendKind {
            self.kind
        }

        fn select_family(
            &mut self,
            fs: &mut VlcFontSelect,
            family: &str,
        ) -> VlcResult<Option<FamilyId>> {
            if self.fail_family.as_deref() == Some(family) {
                return Err(VlcError::Timeout);
            }
            Ok(fs.family_map.get(family).copied())
        }

        fn get_fallbacks(
            &mut self,
            fs: &mut VlcFontSelect,
            family: &str,
            _codepoint: UniChar,
        ) -> VlcResult<Vec<FamilyId>> {
            Ok(fs
                .fallback_map
                .get(family)
                .cloned()
                .unwrap_or_default())
        }
    }

    #[test]
    fn master_list_and_fallback_ownership_lifecycle() {
        let mut fs = VlcFontSelect::new(4);

        let mut sans = VlcFamily::new("DejaVu Sans");
        sans.push_font(VlcFont::new("/usr/share/fonts/DejaVuSans.ttf", 0, false, false));
        let sans_id = fs.register_family(sans);

        let mut emoji = VlcFamily::new("Noto Color Emoji");
        emoji.push_font(VlcFont::new("/usr/share/fonts/NotoColorEmoji.ttf", 0, false, false));
        let emoji_id = fs.register_family(emoji);

        fs.set_fallbacks("DejaVu Sans", vec![emoji_id]).unwrap();
        assert_eq!(fs.get_fallback_families("DejaVu Sans").len(), 1);
        assert_eq!(
            fs.get_fallback_families("DejaVu Sans")[0].name,
            "Noto Color Emoji"
        );

        // FreeFamilies clears only fallback references; master families remain intact.
        fs.free_families();
        assert!(fs.fallback_map.is_empty());
        assert_eq!(fs.get_family_by_id(sans_id).unwrap().name, "DejaVu Sans");

        // Out-of-range fallback ID must be rejected.
        assert!(fs.set_fallbacks("Bad", vec![99]).is_err());

        // FreeFamiliesAndFonts clears everything.
        fs.free_families_and_fonts();
        assert!(fs.families.is_empty());
        assert!(fs.family_map.is_empty());
        assert!(fs.families_lookup_lru.is_empty());
        assert_eq!(fs.fallback_counter, DEFAULT_FALLBACK_COUNTER_INIT);
    }

    #[test]
    fn lru_cache_eviction_and_promotion() {
        let mut lru: VlcLru<Option<FamilyId>> = VlcLru::new(2);
        assert_eq!(lru.insert("Arial", Some(0)), None);
        assert_eq!(lru.insert("Helvetica", Some(1)), None);

        // Touch "Arial" so "Helvetica" becomes least recently used.
        assert_eq!(lru.get("Arial"), Some(&Some(0)));

        let evicted = lru.insert("Roboto", Some(2));
        assert_eq!(evicted, Some(("Helvetica".to_string(), Some(1))));
        assert_eq!(lru.get("Helvetica"), None);
        assert_eq!(lru.get("Arial"), Some(&Some(0)));
        assert_eq!(lru.get("Roboto"), Some(&Some(2)));
    }

    #[test]
    fn selector_backend_distinguishes_no_match_from_temp_error() {
        let mut fs = VlcFontSelect::default();
        let mut f = VlcFamily::new("Liberation Sans");
        f.push_font(VlcFont::new("LiberationSans-Regular.ttf", 0, false, false));
        let lib_id = fs.register_family(f);

        let mut backend = MockSelectorBackend {
            kind: FontBackendKind::FontConfig,
            fail_family: Some("BrokenFont".to_string()),
        };

        let query = FontFamilies::new(
            vec!["MissingFont".to_string(), "Liberation Sans".to_string()],
            None,
        );
        assert_eq!(
            fs.select_among_families_with(&mut backend, &query).unwrap(),
            Some(lib_id)
        );
        assert_eq!(
            fs.select_family_with(&mut backend, "NonExistent").unwrap(),
            None
        );
        assert_eq!(
            fs.select_family_with(&mut backend, "BrokenFont"),
            Err(VlcError::Timeout)
        );
    }

    #[test]
    fn ft_stream_read_and_seek() {
        let mut stream = FtStream::new(3, b"OTTO1234".to_vec());
        assert_eq!(stream.size(), 8);

        let mut header = [0u8; 4];
        assert_eq!(stream.read(&mut header), 4);
        assert_eq!(&header, b"OTTO");

        stream.seek(6).unwrap();
        let mut tail = [0u8; 4];
        assert_eq!(stream.read(&mut tail), 2);
        assert_eq!(&tail[..2], b"34");
        assert!(stream.seek(99).is_err());
    }
}
