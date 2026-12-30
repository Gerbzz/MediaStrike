//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/platform_fonts.c`
//! (with associated declarations from `platform_fonts.h`, `freetype.h`, and `fonts/backends.h`).
//!
//! Copyright (C) 2002 - 2015 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Platform-independent font family, fallback list, style matching, LRU lookup,
//! and face loading logic for the FreeType text renderer.

#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Unicode scalar codepoint (`uni_char_t`).
pub type UniChar = u32;

/// Font style flag: bold (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: u32 = 1 << 0;
/// Font style flag: italic (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: u32 = 1 << 1;

/// Text style flags mirrored from `vlc_text_style.h`.
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;
pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;

/// Fallback dictionary keys and generated fallback prefix (`platform_fonts.h`).
pub const FB_LIST_ATTACHMENTS: &str = "attachments";
pub const FB_LIST_DEFAULT: &str = "default";
pub const FB_NAME: &str = "fallback";

/// Default LRU capacity used in `FontSelectNew`.
pub const FAMILIES_LOOKUP_LRU_CAPACITY: usize = 23;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub const SYSTEM_FONT_PATH: &str = "/System/Library/Fonts";
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub const SYSTEM_DEFAULT_FONT_FILE: &str = "HelveticaNeue.dfont";
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub const SYSTEM_DEFAULT_FAMILY: &str = "Helvetica Neue";
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str = "Monaco.dfont";
#[cfg(target_os = "macos")]
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Monaco";
#[cfg(target_os = "ios")]
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Menlo";

#[cfg(target_os = "windows")]
pub const SYSTEM_FONT_PATH: &str = "";
#[cfg(target_os = "windows")]
pub const SYSTEM_DEFAULT_FONT_FILE: &str = "arial.ttf";
#[cfg(target_os = "windows")]
pub const SYSTEM_DEFAULT_FAMILY: &str = "Arial";
#[cfg(target_os = "windows")]
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str = "cour.ttf";
#[cfg(target_os = "windows")]
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Courier New";

#[cfg(target_os = "android")]
pub const SYSTEM_FONT_PATH: &str = "/system/fonts";
#[cfg(target_os = "android")]
pub const SYSTEM_DEFAULT_FONT_FILE: &str = "Roboto-Regular.ttf";
#[cfg(target_os = "android")]
pub const SYSTEM_DEFAULT_FAMILY: &str = "sans-serif";
#[cfg(target_os = "android")]
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str = "DroidSansMono.ttf";
#[cfg(target_os = "android")]
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Monospace";

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
pub const SYSTEM_FONT_PATH: &str = "/usr/share/fonts/truetype/freefont";
#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
pub const SYSTEM_DEFAULT_FONT_FILE: &str = "FreeSerifBold.ttf";
#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
pub const SYSTEM_DEFAULT_FAMILY: &str = "Serif Bold";
#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str = "FreeMono.ttf";
#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Monospace";

pub const DEFAULT_FONT_FILE: &str = SYSTEM_DEFAULT_FONT_FILE;
pub const DEFAULT_FAMILY: &str = SYSTEM_DEFAULT_FAMILY;
pub const DEFAULT_MONOSPACE_FONT_FILE: &str = SYSTEM_DEFAULT_MONOSPACE_FONT_FILE;
pub const DEFAULT_MONOSPACE_FAMILY: &str = SYSTEM_DEFAULT_MONOSPACE_FAMILY;

#[cfg(target_os = "windows")]
pub const DIR_SEP_CHAR: char = '\\';
#[cfg(target_os = "windows")]
pub const DIR_SEP: &str = "\\";
#[cfg(not(target_os = "windows"))]
pub const DIR_SEP_CHAR: char = '/';
#[cfg(not(target_os = "windows"))]
pub const DIR_SEP: &str = "/";

/// Opaque handle to a `VlcFont` entry owned by `VlcFontSelect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FontId(pub usize);

/// Opaque handle to a `VlcFamily` entry owned by `VlcFontSelect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FamilyId(pub usize);

/// Opaque handle to a cached FreeType face (`vlc_face_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FaceId(pub u64);

/// Metrics passed to `vlc_ftcache_LoadFaceByID` (`vlc_ftcache_metrics_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FtCacheMetrics {
    pub height_px: i32,
    pub width_px: i32,
}

/// Embedded font attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FontAttachment {
    pub data: Vec<u8>,
}

/// Video output dimensions from `filter_t.fmt_out.video`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormatSize {
    pub width: u32,
    pub height: u32,
}

/// Text style subset consumed by `platform_fonts.c` (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            style_flags: 0,
            font_relsize: 0.0,
            font_size: 0,
        }
    }
}

/// Filter sys state subset consumed by `platform_fonts.c` (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSys {
    pub fontfile: Option<String>,
    pub monofontfile: Option<String>,
    pub font_attachments: Vec<FontAttachment>,
    pub scale: i32,
    pub font_default_size: i32,
    pub fmt_out_video: VideoFormatSize,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            fontfile: None,
            monofontfile: None,
            font_attachments: Vec::new(),
            scale: 100,
            font_default_size: STYLE_DEFAULT_FONT_SIZE,
            fmt_out_video: VideoFormatSize::default(),
        }
    }
}

/// Resolved face source returned by `do_load_face` (`doLoadFace`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FaceSource {
    /// Embedded attachment indexed via `":/<index>"`.
    MemoryAttachment {
        attachment_index: usize,
        face_index: i32,
        data: Vec<u8>,
    },
    /// Windows DirectWrite stream indexed via `":dw/<index>"`.
    DirectWriteStream {
        stream_index: i32,
        face_index: i32,
    },
    /// Font file path on disk.
    File {
        path: String,
        face_index: i32,
    },
}

/// Representation of a single font face (`vlc_font_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFont {
    pub fontfile: String,
    pub index: i32,
    pub flags: u32,
    pub face_id: Option<FaceId>,
}

/// Representation of a font family (`vlc_family_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<FontId>,
}

/// Parsed list of requested family names (`fontfamilies_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FontFamilies {
    pub key: String,
    pub vec: Vec<String>,
}

/// Bounded LRU cache preserving explicit `None` hits (`vlc_lru` for `families_lookup_lru`).
#[derive(Debug, Clone)]
pub struct FamilyLru {
    capacity: usize,
    order: VecDeque<(String, Option<FamilyId>)>,
}

impl FamilyLru {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            order: VecDeque::with_capacity(capacity.max(1)),
        }
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.order.iter().any(|(k, _)| k == key)
    }

    pub fn get(&mut self, key: &str) -> Option<Option<FamilyId>> {
        let pos = self.order.iter().position(|(k, _)| k == key)?;
        let entry = self.order.remove(pos)?;
        let val = entry.1;
        self.order.push_back(entry);
        Some(val)
    }

    pub fn insert(&mut self, key: impl Into<String>, value: Option<FamilyId>) {
        let key = key.into();
        if let Some(pos) = self.order.iter().position(|(k, _)| k == &key) {
            self.order.remove(pos);
        } else if self.order.len() >= self.capacity {
            self.order.pop_front();
        }
        self.order.push_back((key, value));
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, Option<FamilyId>)> {
        self.order.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

/// Abstract FreeType face-cache operations (`vlc_ftcache_*`).
pub trait FtCacheBackend {
    fn get_face_id(&mut self, fontfile: &str, index: i32) -> Option<FaceId>;
    fn load_face_by_id_no_size(&mut self, face_id: FaceId) -> VlcResult<()>;
    fn lookup_cmap_index(&mut self, face_id: FaceId, codepoint: UniChar) -> bool;
    fn load_face_by_id(&mut self, face_id: FaceId, metrics: &FtCacheMetrics) -> bool;
}

/// Platform-specific font selector backend (`vlc_font_select_t` callbacks).
pub trait FontBackend {
    fn select_family(
        &mut self,
        fs: &mut VlcFontSelect,
        sys: &FilterSys,
        lc_name: &str,
    ) -> VlcResult<Option<FamilyId>>;

    fn select_among_families(
        &mut self,
        _fs: &mut VlcFontSelect,
        _sys: &FilterSys,
        _families: &FontFamilies,
    ) -> Option<VlcResult<Option<FamilyId>>> {
        None
    }

    fn get_fallbacks(
        &mut self,
        _fs: &mut VlcFontSelect,
        _sys: &FilterSys,
        _family_name: &str,
        _codepoint: UniChar,
    ) -> VlcResult<Vec<FamilyId>> {
        Ok(Vec::new())
    }

    fn get_fallbacks_among_families(
        &mut self,
        _fs: &mut VlcFontSelect,
        _sys: &FilterSys,
        _families: &FontFamilies,
        _codepoint: UniChar,
    ) -> Option<VlcResult<Vec<FamilyId>>> {
        None
    }
}

/// Pure-Rust static fallback backend mirroring `StaticMap_GetFamily`.
#[derive(Debug, Default)]
pub struct StaticMapBackend;

impl FontBackend for StaticMapBackend {
    fn select_family(
        &mut self,
        fs: &mut VlcFontSelect,
        sys: &FilterSys,
        lc_name: &str,
    ) -> VlcResult<Option<FamilyId>> {
        static_map_get_family(fs, sys, lc_name)
    }
}

/// Platform-independent font selector state (`vlc_font_select_t`).
#[derive(Debug, Clone)]
pub struct VlcFontSelect {
    pub fonts: Vec<VlcFont>,
    pub families: Vec<VlcFamily>,
    pub master_families: Vec<FamilyId>,
    pub families_lookup_lru: FamilyLru,
    pub family_map: HashMap<String, Vec<FamilyId>>,
    pub fallback_map: HashMap<String, Vec<FamilyId>>,
    pub fallback_counter: i32,
}

impl Default for VlcFontSelect {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcFontSelect {
    /// Creates a new `VlcFontSelect` instance (`FontSelectNew` core allocation).
    pub fn new() -> Self {
        Self {
            fonts: Vec::new(),
            families: Vec::new(),
            master_families: Vec::new(),
            families_lookup_lru: FamilyLru::new(FAMILIES_LOOKUP_LRU_CAPACITY),
            family_map: HashMap::with_capacity(53),
            fallback_map: HashMap::with_capacity(23),
            fallback_counter: 0,
        }
    }

    /// Initializes a `VlcFontSelect` with a backend and default fallback list
    /// (`FontSelectNew` for static-map configurations).
    pub fn with_static_defaults(sys: &FilterSys) -> VlcResult<(Self, StaticMapBackend)> {
        let mut fs = Self::new();
        let mut backend = StaticMapBackend;
        let defaults = [DEFAULT_FAMILY, DEFAULT_MONOSPACE_FAMILY];
        if init_default_list(&mut fs, &mut backend, sys, &defaults).is_none() {
            return Err(VlcError::Generic(
                "failed to initialize default fallback font list".to_string(),
            ));
        }
        Ok((fs, backend))
    }

    /// Clears all family/font state (`FontSelectDelete`).
    pub fn clear(&mut self) {
        self.fonts.clear();
        self.families.clear();
        self.master_families.clear();
        self.families_lookup_lru = FamilyLru::new(FAMILIES_LOOKUP_LRU_CAPACITY);
        self.family_map.clear();
        self.fallback_map.clear();
        self.fallback_counter = 0;
    }

    pub fn family(&self, id: FamilyId) -> Option<&VlcFamily> {
        self.families.get(id.0)
    }

    pub fn family_mut(&mut self, id: FamilyId) -> Option<&mut VlcFamily> {
        self.families.get_mut(id.0)
    }

    pub fn font(&self, id: FontId) -> Option<&VlcFont> {
        self.fonts.get(id.0)
    }

    pub fn font_mut(&mut self, id: FontId) -> Option<&mut VlcFont> {
        self.fonts.get_mut(id.0)
    }
}

/// Parses C `atoi`-style leading base-10 integer prefix.
fn parse_c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return 0;
    }
    let mut sign: i64 = 1;
    if bytes[i] == b'-' {
        sign = -1;
        i += 1;
    } else if bytes[i] == b'+' {
        i += 1;
    }
    let mut acc: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        acc = acc.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    (acc * sign).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Resolves a font location string (`":/<idx>"`, `":dw/<idx>"`, or file path)
/// into a `FaceSource` (`doLoadFace`).
pub fn do_load_face(sys: &FilterSys, fontfile: &str, idx: i32) -> VlcResult<FaceSource> {
    if let Some(rest) = fontfile.strip_prefix(":/") {
        let attach_idx = parse_c_atoi(rest);
        if attach_idx < 0 || (attach_idx as usize) >= sys.font_attachments.len() {
            return Err(VlcError::InvalidArg(
                "LoadFace: Invalid font attachment index".to_string(),
            ));
        }
        let attach = &sys.font_attachments[attach_idx as usize];
        return Ok(FaceSource::MemoryAttachment {
            attachment_index: attach_idx as usize,
            face_index: idx,
            data: attach.data.clone(),
        });
    }

    if let Some(rest) = fontfile.strip_prefix(":dw/") {
        let stream_index = parse_c_atoi(rest);
        if stream_index < 0 {
            return Err(VlcError::InvalidArg(
                "LoadFace: Invalid font stream index".to_string(),
            ));
        }
        return Ok(FaceSource::DirectWriteStream {
            stream_index,
            face_index: idx,
        });
    }

    if fontfile.is_empty() {
        return Err(VlcError::InvalidArg("LoadFace: Empty font path".to_string()));
    }

    Ok(FaceSource::File {
        path: fontfile.to_string(),
        face_index: idx,
    })
}

/// Checks whether `font_id` supports `codepoint` (`CheckFace`).
pub fn check_face(
    fs: &mut VlcFontSelect,
    ftcache: &mut dyn FtCacheBackend,
    font_id: FontId,
    codepoint: UniChar,
) -> bool {
    let Some(font) = fs.fonts.get(font_id.0).cloned() else {
        return false;
    };

    let face_id = match font.face_id {
        Some(id) => Some(id),
        None => {
            let id = ftcache.get_face_id(&font.fontfile, font.index);
            if let Some(slot) = fs.fonts.get_mut(font_id.0) {
                slot.face_id = id;
            }
            id
        }
    };

    let Some(face_id) = face_id else {
        return false;
    };

    if ftcache.load_face_by_id_no_size(face_id).is_err() {
        return false;
    }

    ftcache.lookup_cmap_index(face_id, codepoint)
}

/// Selects the best font in `family_id` for `flags` and `codepoint` (`GetBestFont`).
fn get_best_font(
    fs: &mut VlcFontSelect,
    ftcache: &mut dyn FtCacheBackend,
    family_id: FamilyId,
    flags: u32,
    codepoint: UniChar,
) -> Option<FontId> {
    let font_ids = fs.families.get(family_id.0)?.fonts.clone();
    if font_ids.is_empty() {
        return None;
    }

    let bold_only = flags == VLC_FONT_FLAG_BOLD;
    let same_flags_check = [
        VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC,
        if bold_only {
            VLC_FONT_FLAG_ITALIC
        } else {
            VLC_FONT_FLAG_BOLD
        },
        if bold_only {
            VLC_FONT_FLAG_BOLD
        } else {
            VLC_FONT_FLAG_ITALIC
        },
        0,
    ];

    for target_same_flags in same_flags_check {
        for &font_id in &font_ids {
            let font_flags = fs.fonts.get(font_id.0).map(|f| f.flags).unwrap_or(0);
            let same_flags = !(font_flags ^ flags) & (VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC);
            if same_flags != target_same_flags {
                continue;
            }
            if codepoint == 0 || check_face(fs, ftcache, font_id, codepoint) {
                return Some(font_id);
            }
        }
    }

    font_ids.first().copied()
}

/// Searches a fallback family list for the first family supporting `codepoint` (`SearchFallbacks`).
pub fn search_fallbacks(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    ftcache: &mut dyn FtCacheBackend,
    sys: &FilterSys,
    fallbacks: &[FamilyId],
    codepoint: UniChar,
) -> Option<FamilyId> {
    for &fb_id in fallbacks {
        let mut has_fonts = fs
            .families
            .get(fb_id.0)
            .map(|f| !f.fonts.is_empty())
            .unwrap_or(false);

        if !has_fonts {
            let Some(name) = fs.families.get(fb_id.0).map(|f| f.name.clone()) else {
                continue;
            };
            let Some(temp_id) = font_select_family(fs, backend, sys, &name) else {
                continue;
            };
            let temp_fonts = fs
                .families
                .get(temp_id.0)
                .map(|f| f.fonts.clone())
                .unwrap_or_default();
            if temp_fonts.is_empty() {
                continue;
            }
            if let Some(fb_family) = fs.families.get_mut(fb_id.0) {
                fb_family.fonts = temp_fonts;
                has_fonts = true;
            }
        }

        if !has_fonts {
            continue;
        }

        let first_font = fs
            .families
            .get(fb_id.0)
            .and_then(|f| f.fonts.first().copied());
        if let Some(font_id) = first_font {
            if check_face(fs, ftcache, font_id, codepoint) {
                return Some(fb_id);
            }
        }
    }

    None
}

/// Searches a family list by case-insensitive family name and glyph coverage (`SearchFontByFamilyName`).
fn search_font_by_family_name(
    fs: &mut VlcFontSelect,
    ftcache: &mut dyn FtCacheBackend,
    list: &[FamilyId],
    family_name: &str,
    codepoint: UniChar,
) -> Option<FamilyId> {
    for &id in list {
        let (matches_name, first_font) = match fs.families.get(id.0) {
            Some(fam) => (
                fam.name.eq_ignore_ascii_case(family_name),
                fam.fonts.first().copied(),
            ),
            None => continue,
        };
        if matches_name {
            if let Some(font_id) = first_font {
                if check_face(fs, ftcache, font_id, codepoint) {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Target dictionary for `new_family` / `new_family_from_mixed_case`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FamilyDictTarget {
    FamilyMap,
    FallbackMap,
}

/// Creates a new family from an optionally mixed-case name (`NewFamilyFromMixedCase`).
pub fn new_family_from_mixed_case(
    fs: &mut VlcFontSelect,
    family: Option<&str>,
    add_to_master_list: bool,
    dict_target: Option<FamilyDictTarget>,
    key: Option<&str>,
) -> FamilyId {
    let lc_family = family.filter(|s| !s.is_empty()).map(lowercase_dup);
    let lc_key = if dict_target.is_some() {
        key.map(lowercase_dup)
    } else {
        None
    };

    new_family(
        fs,
        lc_family.as_deref(),
        add_to_master_list,
        dict_target,
        lc_key.as_deref(),
    )
}

/// Creates a new family with a lowercase or generated fallback name (`NewFamily`).
pub fn new_family(
    fs: &mut VlcFontSelect,
    lc_name: Option<&str>,
    add_to_master_list: bool,
    dict_target: Option<FamilyDictTarget>,
    key: Option<&str>,
) -> FamilyId {
    if let Some(name) = lc_name {
        debug_assert!(is_lowercase(name), "family name must be lowercase: {name}");
    }

    let resolved_name = match lc_name {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => create_unique_family_key(fs),
    };

    let family_id = FamilyId(fs.families.len());
    fs.families.push(VlcFamily {
        name: resolved_name.clone(),
        fonts: Vec::new(),
    });

    if add_to_master_list {
        fs.master_families.push(family_id);
    }

    if let Some(target) = dict_target {
        let map_key = key.unwrap_or(&resolved_name).to_string();
        let dict = match target {
            FamilyDictTarget::FamilyMap => &mut fs.family_map,
            FamilyDictTarget::FallbackMap => &mut fs.fallback_map,
        };
        dict.entry(map_key).or_default().push(family_id);
    }

    family_id
}

/// Generates a unique fallback family key (`CreateUniqueFamilyKey`).
pub fn create_unique_family_key(fs: &mut VlcFontSelect) -> String {
    let idx = fs.fallback_counter;
    fs.fallback_counter = fs.fallback_counter.saturating_add(1);
    format!("{FB_NAME}-{idx:04}")
}

/// Declares or retrieves a family in `family_map` (`DeclareNewFamily`).
pub fn declare_new_family(fs: &mut VlcFontSelect, family: Option<&str>) -> FamilyId {
    let lc = match family {
        Some(name) => lowercase_dup(name),
        None => create_unique_family_key(fs),
    };

    if let Some(existing) = fs.family_map.get(&lc).and_then(|v| v.first().copied()) {
        return existing;
    }

    new_family(
        fs,
        Some(&lc),
        true,
        Some(FamilyDictTarget::FamilyMap),
        Some(&lc),
    )
}

/// Registers an existing family in the attachment fallback list
/// (`DeclareFamilyAsAttachMenFallback`).
pub fn declare_family_as_attachment_fallback(
    fs: &mut VlcFontSelect,
    family_id: FamilyId,
) -> VlcResult<()> {
    let Some((name, fonts)) = fs
        .families
        .get(family_id.0)
        .map(|f| (f.name.clone(), f.fonts.clone()))
    else {
        return Err(VlcError::InvalidArg("unknown family id".to_string()));
    };

    let decl_id = new_family(fs, Some(&name), false, None, None);
    if let Some(decl) = fs.families.get_mut(decl_id.0) {
        decl.fonts = fonts;
    }

    fs.fallback_map
        .entry(FB_LIST_ATTACHMENTS.to_string())
        .or_default()
        .push(decl_id);

    Ok(())
}

/// Creates a new font and optionally attaches it to `parent`, keeping regular
/// (unflagged) faces first (`NewFont`).
pub fn new_font(
    fs: &mut VlcFontSelect,
    fontfile: impl Into<String>,
    index: i32,
    flags: u32,
    parent: Option<FamilyId>,
) -> FontId {
    let font_id = FontId(fs.fonts.len());
    fs.fonts.push(VlcFont {
        fontfile: fontfile.into(),
        index,
        flags,
        face_id: None,
    });

    if let Some(parent_id) = parent {
        if let Some(family) = fs.families.get_mut(parent_id.0) {
            let first_has_flags = family
                .fonts
                .first()
                .and_then(|first_id| fs.fonts.get(first_id.0))
                .map(|f| f.flags != 0)
                .unwrap_or(false);

            if first_has_flags && flags == 0 {
                family.fonts.insert(0, font_id);
            } else {
                family.fonts.push(font_id);
            }
        }
    }

    font_id
}

/// Builds and registers the default fallback family list (`InitDefaultList`).
pub fn init_default_list(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    sys: &FilterSys,
    default_names: &[&str],
) -> Option<Vec<FamilyId>> {
    let mut default_list = Vec::new();

    for &name in default_names {
        let lc = lowercase_dup(name);
        if let Some(fam_id) = font_select_family(fs, backend, sys, &lc) {
            let fonts = fs
                .families
                .get(fam_id.0)
                .map(|f| f.fonts.clone())
                .unwrap_or_default();
            let temp_id = new_family(fs, Some(&lc), false, None, None);
            if let Some(temp) = fs.families.get_mut(temp_id.0) {
                temp.fonts = fonts;
            }
            default_list.push(temp_id);
        }
    }

    if default_list.is_empty() {
        return None;
    }

    fs.fallback_map
        .insert(FB_LIST_DEFAULT.to_string(), default_list.clone());
    Some(default_list)
}

/// Formats a diagnostic dump of families, maps, and LRU cache (`DumpFamilies`).
pub fn dump_families(fs: &VlcFontSelect) -> String {
    use std::fmt::Write;
    let mut out = String::new();

    fn write_family(out: &mut String, fs: &VlcFontSelect, ids: &[FamilyId], dump_fonts: bool, max: Option<usize>) {
        let limit = max.unwrap_or(ids.len());
        for &fam_id in ids.iter().take(limit) {
            if let Some(fam) = fs.families.get(fam_id.0) {
                let _ = writeln!(out, "\t[{}] {}", fam_id.0, fam.name);
                if dump_fonts {
                    for &font_id in &fam.fonts {
                        if let Some(font) = fs.fonts.get(font_id.0) {
                            let style = match font.flags {
                                0 => "Regular",
                                f if f == VLC_FONT_FLAG_BOLD => "Bold",
                                f if f == VLC_FONT_FLAG_ITALIC => "Italic",
                                f if f == (VLC_FONT_FLAG_ITALIC | VLC_FONT_FLAG_BOLD) => "Bold Italic",
                                _ => "Other",
                            };
                            let _ = writeln!(
                                out,
                                "\t\t[{}] ({}): {} - {}",
                                font_id.0, style, font.fontfile, font.index
                            );
                        }
                    }
                }
            }
        }
    }

    let _ = writeln!(out, "------------------\np_families:\n------------------");
    write_family(&mut out, fs, &fs.master_families, true, None);
    let _ = writeln!(out, "-----------------\nfamily_map\n-----------------");
    for (k, v) in &fs.family_map {
        let _ = writeln!(out, "Key: {k}");
        write_family(&mut out, fs, v, false, Some(1));
    }
    let _ = writeln!(out, "-----------------\nfamilies_lookup_lru\n-----------------");
    for (k, v) in fs.families_lookup_lru.entries() {
        let _ = writeln!(out, "Key: {k}");
        if let Some(id) = v {
            write_family(&mut out, fs, &[id], false, None);
        }
    }
    let _ = writeln!(out, "-------------------\nfallback_map\n-------------------");
    for (k, v) in &fs.fallback_map {
        let _ = writeln!(out, "Key: {k}");
        write_family(&mut out, fs, v, false, None);
    }

    out
}

/// Returns `true` if every ASCII byte in `src` is already lowercase (`IsLowercase`).
pub fn is_lowercase(src: &str) -> bool {
    src.bytes().all(|b| b == b.to_ascii_lowercase())
}

/// Transforms ASCII uppercase letters in `buf` to lowercase in place (`LowercaseTransform`).
pub fn lowercase_transform(s: &mut String) {
    // ASCII uppercase -> lowercase preserves UTF-8 byte lengths and validity.
    if s.is_ascii() {
        s.make_ascii_lowercase();
    } else {
        *s = s.to_ascii_lowercase();
    }
}

/// Returns an ASCII-lowercased copy of `src` matching C-locale `tolower` (`LowercaseDup`).
pub fn lowercase_dup(src: &str) -> String {
    src.to_ascii_lowercase()
}

/// Computes pixel font size from style and output video dimensions (`ConvertToLiveSize`).
pub fn convert_to_live_size(sys: &FilterSys, style: &TextStyle) -> i32 {
    let mut font_size = STYLE_DEFAULT_FONT_SIZE;
    if style.font_size != 0 {
        font_size = style.font_size;
    } else if style.font_relsize != 0.0 {
        let mut area_height = sys.fmt_out_video.height;
        if sys.fmt_out_video.height > sys.fmt_out_video.width {
            // portrait mode leads to very large text
            area_height = sys.fmt_out_video.width;
        }
        font_size = ((area_height as i32 as f32) * style.font_relsize / 100.0) as i32;
    }

    if sys.scale != 100 {
        font_size = font_size * sys.scale / 100;
    }

    font_size
}

/// Computes scaled horizontal glyph width for a style (`GetFontWidthForStyle` in `freetype.h`).
pub fn get_font_width_for_style(style: &TextStyle, size: i32) -> i32 {
    if (style.style_flags & STYLE_HALFWIDTH) != 0 {
        size / 2
    } else if (style.style_flags & STYLE_DOUBLEWIDTH) != 0 {
        size * 2
    } else {
        size
    }
}

fn trim_whitespace(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t')
}

fn add_single_family(token: &str, families: &mut FontFamilies) {
    let mut s = trim_whitespace(token);
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s = &s[1..s.len() - 1];
    }
    if !s.is_empty() {
        families.vec.push(s.to_string());
    }
}

/// Splits a comma-separated font family specification into cleaned entries (`SplitIntoSingleFamily`).
pub fn split_into_single_family(spec: &str, families: &mut FontFamilies) {
    for part in spec.split(',') {
        if !part.is_empty() {
            add_single_family(part, families);
        }
    }
}

fn select_font_with_family_fallback(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    ftcache: &mut dyn FtCacheBackend,
    sys: &FilterSys,
    families: &FontFamilies,
    style: &TextStyle,
    codepoint: UniChar,
) -> Option<(String, i32)> {
    let mut p_family: Option<FamilyId> = None;

    if codepoint != 0 {
        let attachments = fs.fallback_map.get(FB_LIST_ATTACHMENTS).cloned();
        if let Some(ref attach_list) = attachments {
            for lc_name in &families.vec {
                if let Some(found) =
                    search_font_by_family_name(fs, ftcache, attach_list, lc_name, codepoint)
                {
                    p_family = Some(found);
                    break;
                }
            }
        }

        if p_family.is_none() {
            p_family = font_select_among_families(fs, backend, sys, families);
            if let Some(fam_id) = p_family {
                let first_font = fs
                    .families
                    .get(fam_id.0)
                    .and_then(|f| f.fonts.first().copied());
                let supported = first_font
                    .map(|font_id| check_face(fs, ftcache, font_id, codepoint))
                    .unwrap_or(false);
                if !supported {
                    p_family = None;
                }
            }
        }

        /* Try font attachments if not available locally */
        if p_family.is_none() {
            if let Some(attach_list) = attachments {
                p_family = search_fallbacks(fs, backend, ftcache, sys, &attach_list, codepoint);
            }
        }

        /* Try system fallbacks */
        if p_family.is_none() {
            let fallbacks = font_fallbacks_among_families(fs, backend, sys, families, codepoint);
            if !fallbacks.is_empty() {
                p_family = search_fallbacks(fs, backend, ftcache, sys, &fallbacks, codepoint);
                if let Some(fam_id) = p_family {
                    if fs
                        .families
                        .get(fam_id.0)
                        .map(|f| f.fonts.is_empty())
                        .unwrap_or(true)
                    {
                        p_family = None;
                    }
                }
            }
        }

        /* Try the default fallback list, if any */
        if p_family.is_none() {
            if let Some(default_list) = fs.fallback_map.get(FB_LIST_DEFAULT).cloned() {
                p_family = search_fallbacks(fs, backend, ftcache, sys, &default_list, codepoint);
            }
        }

        p_family?;
    }

    let has_fonts = p_family
        .and_then(|id| fs.families.get(id.0))
        .map(|f| !f.fonts.is_empty())
        .unwrap_or(false);

    if p_family.is_none() || !has_fonts {
        let lc_default = lowercase_dup(DEFAULT_FAMILY);
        p_family = font_select_family(fs, backend, sys, &lc_default);
    }

    let fam_id = p_family?;

    let mut flags = 0;
    if (style.style_flags & STYLE_BOLD) != 0 {
        flags |= VLC_FONT_FLAG_BOLD;
    }
    if (style.style_flags & STYLE_ITALIC) != 0 {
        flags |= VLC_FONT_FLAG_ITALIC;
    }

    let font_id = get_best_font(fs, ftcache, fam_id, flags, codepoint)?;
    let font = fs.fonts.get(font_id.0)?;
    Some((font.fontfile.clone(), font.index))
}

/// Selects and loads a font face matching `style` and `codepoint` (`SelectAndLoadFace`).
pub fn select_and_load_face(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    ftcache: &mut dyn FtCacheBackend,
    sys: &FilterSys,
    style: &TextStyle,
    codepoint: UniChar,
) -> Option<FaceId> {
    let raw_fontname = if (style.style_flags & STYLE_MONOSPACED) != 0 {
        style.monofontname.as_deref().unwrap_or("")
    } else {
        style.fontname.as_deref().unwrap_or("")
    };

    let lc_fontname = if !is_lowercase(raw_fontname) {
        lowercase_dup(raw_fontname)
    } else {
        raw_fontname.to_string()
    };

    let mut families = FontFamilies {
        key: lc_fontname.clone(),
        vec: Vec::new(),
    };
    split_into_single_family(&lc_fontname, &mut families);
    if families.vec.is_empty() {
        return None;
    }

    let (fontfile, idx) = select_font_with_family_fallback(
        fs, backend, ftcache, sys, &families, style, codepoint,
    )?;

    if fontfile.is_empty() {
        return None;
    }

    let face_id = ftcache.get_face_id(&fontfile, idx)?;
    let height_px = convert_to_live_size(sys, style);
    let metrics = FtCacheMetrics {
        height_px,
        width_px: get_font_width_for_style(style, height_px),
    };
    if !ftcache.load_face_by_id(face_id, &metrics) {
        return None;
    }

    Some(face_id)
}

/// Resolves a family against the static default/monospace mapping (`StaticMap_GetFamily`).
pub fn static_map_get_family(
    fs: &mut VlcFontSelect,
    sys: &FilterSys,
    lc_name: &str,
) -> VlcResult<Option<FamilyId>> {
    if let Some(existing) = fs.family_map.get(lc_name).and_then(|v| v.first().copied()) {
        return Ok(Some(existing));
    }

    let file = if lc_name.eq_ignore_ascii_case(DEFAULT_FAMILY) {
        sys.fontfile.as_deref().unwrap_or(DEFAULT_FONT_FILE)
    } else if lc_name.eq_ignore_ascii_case(DEFAULT_MONOSPACE_FAMILY) {
        sys.monofontfile
            .as_deref()
            .unwrap_or(DEFAULT_MONOSPACE_FONT_FILE)
    } else {
        return Ok(None);
    };

    let family_id = new_family(
        fs,
        Some(lc_name),
        true,
        Some(FamilyDictTarget::FamilyMap),
        Some(lc_name),
    );

    if let Some(font_path) = make_file_path(file) {
        new_font(fs, font_path, 0, 0, Some(family_id));
    }

    Ok(Some(family_id))
}

/// Resolves a bare font filename against `SYSTEM_FONT_PATH` (`MakeFilePath`).
pub fn make_file_path(filename: &str) -> Option<String> {
    if filename.is_empty() {
        return None;
    }
    if filename.starts_with(DIR_SEP_CHAR) || filename.starts_with('/') {
        return Some(filename.to_string());
    }
    if SYSTEM_FONT_PATH.is_empty() {
        Some(filename.to_string())
    } else {
        Some(format!("{SYSTEM_FONT_PATH}{DIR_SEP}{filename}"))
    }
}

/// Selects a single family by lowercase name (`FontSelectFamily`).
pub fn font_select_family(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    sys: &FilterSys,
    lc_name: &str,
) -> Option<FamilyId> {
    backend.select_family(fs, sys, lc_name).ok().flatten()
}

/// Selects the best matching family among candidates, caching hits and misses
/// in `families_lookup_lru` (`FontSelectAmongFamilies`).
pub fn font_select_among_families(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    sys: &FilterSys,
    families: &FontFamilies,
) -> Option<FamilyId> {
    if fs.families_lookup_lru.has_key(&families.key) {
        return fs.families_lookup_lru.get(&families.key).flatten();
    }

    let mut result: Option<FamilyId> = None;
    if let Some(res) = backend.select_among_families(fs, sys, families) {
        result = res.ok().flatten();
    } else {
        for name in &families.vec {
            if let Ok(Some(fam_id)) = backend.select_family(fs, sys, name) {
                result = Some(fam_id);
                break;
            }
        }
    }

    fs.families_lookup_lru.insert(families.key.clone(), result);
    result
}

/// Resolves fallback families for candidate family names and `codepoint`
/// (`FontFallbacksAmongFamilies`).
pub fn font_fallbacks_among_families(
    fs: &mut VlcFontSelect,
    backend: &mut dyn FontBackend,
    sys: &FilterSys,
    families: &FontFamilies,
    codepoint: UniChar,
) -> Vec<FamilyId> {
    if let Some(res) = backend.get_fallbacks_among_families(fs, sys, families, codepoint) {
        return res.unwrap_or_default();
    }

    for name in &families.vec {
        if let Ok(list) = backend.get_fallbacks(fs, sys, name, codepoint) {
            if !list.is_empty() {
                return list;
            }
        }
    }

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFtCache {
        next_id: u64,
        ids: HashMap<(String, i32), FaceId>,
        supported: HashMap<FaceId, Vec<UniChar>>,
        fail_load_no_size: bool,
        last_metrics: Option<(FaceId, FtCacheMetrics)>,
    }

    impl MockFtCache {
        fn new() -> Self {
            Self {
                next_id: 1,
                ids: HashMap::new(),
                supported: HashMap::new(),
                fail_load_no_size: false,
                last_metrics: None,
            }
        }

        fn register(&mut self, fontfile: &str, index: i32, cps: &[UniChar]) -> FaceId {
            let id = FaceId(self.next_id);
            self.next_id += 1;
            self.ids.insert((fontfile.to_string(), index), id);
            self.supported.insert(id, cps.to_vec());
            id
        }
    }

    impl FtCacheBackend for MockFtCache {
        fn get_face_id(&mut self, fontfile: &str, index: i32) -> Option<FaceId> {
            self.ids.get(&(fontfile.to_string(), index)).copied()
        }

        fn load_face_by_id_no_size(&mut self, _face_id: FaceId) -> VlcResult<()> {
            if self.fail_load_no_size {
                Err(VlcError::Generic("load failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn lookup_cmap_index(&mut self, face_id: FaceId, codepoint: UniChar) -> bool {
            self.supported
                .get(&face_id)
                .map(|cps| cps.contains(&codepoint))
                .unwrap_or(false)
        }

        fn load_face_by_id(&mut self, face_id: FaceId, metrics: &FtCacheMetrics) -> bool {
            self.last_metrics = Some((face_id, *metrics));
            self.supported.contains_key(&face_id)
        }
    }

    #[test]
    fn test_string_helpers_and_split_families() {
        assert!(is_lowercase("dejavu sans"));
        assert!(!is_lowercase("DejaVu Sans"));
        assert_eq!(lowercase_dup("Arial, \"Times New Roman\""), "arial, \"times new roman\"");

        let mut s = String::from("HeLvEtIcA");
        lowercase_transform(&mut s);
        assert_eq!(s, "helvetica");

        let mut families = FontFamilies::default();
        split_into_single_family("  \"DejaVu Sans\" , \tArial, , \"\", monospace ", &mut families);
        assert_eq!(families.vec, vec!["DejaVu Sans", "Arial", "monospace"]);
    }

    #[test]
    fn test_convert_to_live_size_and_width() {
        let mut sys = FilterSys {
            scale: 100,
            fmt_out_video: VideoFormatSize {
                width: 1920,
                height: 1080,
            },
            ..Default::default()
        };

        let explicit = TextStyle {
            font_size: 32,
            font_relsize: 10.0,
            style_flags: STYLE_HALFWIDTH,
            ..Default::default()
        };
        assert_eq!(convert_to_live_size(&sys, &explicit), 32);
        assert_eq!(get_font_width_for_style(&explicit, 32), 16);

        let relative = TextStyle {
            font_size: 0,
            font_relsize: 10.0,
            style_flags: STYLE_DOUBLEWIDTH,
            ..Default::default()
        };
        assert_eq!(convert_to_live_size(&sys, &relative), 108);
        assert_eq!(get_font_width_for_style(&relative, 108), 216);

        // Portrait clamps to width and applies scale percentage.
        sys.fmt_out_video = VideoFormatSize {
            width: 720,
            height: 1280,
        };
        sys.scale = 150;
        assert_eq!(convert_to_live_size(&sys, &relative), 108);
    }

    #[test]
    fn test_new_font_regular_first_and_get_best_font_priority() {
        let mut fs = VlcFontSelect::new();
        let mut cache = MockFtCache::new();

        let fam = declare_new_family(&mut fs, Some("TestFam"));
        let bold_id = new_font(&mut fs, "test-bold.ttf", 0, VLC_FONT_FLAG_BOLD, Some(fam));
        let reg_id = new_font(&mut fs, "test-reg.ttf", 0, 0, Some(fam));
        let bi_id = new_font(
            &mut fs,
            "test-bi.ttf",
            0,
            VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC,
            Some(fam),
        );

        // Regular face must be promoted to index 0 ahead of pre-existing bold face.
        assert_eq!(fs.family(fam).unwrap().fonts, vec![reg_id, bold_id, bi_id]);

        cache.register("test-reg.ttf", 0, &[0x0627, b'A' as u32]); // Arabic + ASCII
        cache.register("test-bold.ttf", 0, &[b'A' as u32]); // ASCII only
        cache.register("test-bi.ttf", 0, &[b'A' as u32]);

        // Bold requested on ASCII picks bold face; bold requested on Arabic falls back to regular.
        assert_eq!(get_best_font(&mut fs, &mut cache, fam, VLC_FONT_FLAG_BOLD, b'A' as u32), Some(bold_id));
        assert_eq!(get_best_font(&mut fs, &mut cache, fam, VLC_FONT_FLAG_BOLD, 0x0627), Some(reg_id));

        // Italic requested with only regular/bold/bold-italic available prefers regular (synthetic italic).
        assert_eq!(get_best_font(&mut fs, &mut cache, fam, VLC_FONT_FLAG_ITALIC, b'A' as u32), Some(reg_id));
    }

    #[test]
    fn test_do_load_face_and_make_file_path() {
        let sys = FilterSys {
            font_attachments: vec![FontAttachment {
                data: vec![0, 1, 0, 0],
            }],
            ..Default::default()
        };

        let att = do_load_face(&sys, ":/0", 2).expect("valid attachment");
        assert_eq!(
            att,
            FaceSource::MemoryAttachment {
                attachment_index: 0,
                face_index: 2,
                data: vec![0, 1, 0, 0],
            }
        );
        assert!(do_load_face(&sys, ":/5", 0).is_err());

        let dw = do_load_face(&sys, ":dw/3", 1).expect("valid dw stream");
        assert_eq!(
            dw,
            FaceSource::DirectWriteStream {
                stream_index: 3,
                face_index: 1,
            }
        );

        let f = do_load_face(&sys, "arial.ttf", 0).expect("valid file");
        assert_eq!(
            f,
            FaceSource::File {
                path: "arial.ttf".to_string(),
                face_index: 0,
            }
        );

        assert_eq!(make_file_path("/abs/font.ttf"), Some("/abs/font.ttf".to_string()));
        assert_eq!(make_file_path(""), None);
    }

    #[test]
    fn test_static_defaults_lru_and_select_and_load_face() {
        let sys = FilterSys {
            fontfile: Some("/fonts/default.ttf".to_string()),
            monofontfile: Some("/fonts/mono.ttf".to_string()),
            scale: 100,
            fmt_out_video: VideoFormatSize {
                width: 1280,
                height: 720,
            },
            ..Default::default()
        };
        let (mut fs, mut backend) = VlcFontSelect::with_static_defaults(&sys).unwrap();
        let mut cache = MockFtCache::new();
        let default_face = cache.register("/fonts/default.ttf", 0, &[b'X' as u32]);
        let mono_face = cache.register("/fonts/mono.ttf", 0, &[b'M' as u32]);

        // Unknown family is cached as a miss in LRU and falls back to FB_LIST_DEFAULT.
        let style = TextStyle {
            fontname: Some("UnknownFamily".to_string()),
            monofontname: Some("UnknownMono".to_string()),
            font_size: 24,
            ..Default::default()
        };
        let loaded = select_and_load_face(&mut fs, &mut backend, &mut cache, &sys, &style, b'X' as u32);
        assert_eq!(loaded, Some(default_face));
        assert!(fs.families_lookup_lru.has_key("unknownfamily"));
        assert_eq!(
            cache.last_metrics,
            Some((
                default_face,
                FtCacheMetrics {
                    height_px: 24,
                    width_px: 24,
                }
            ))
        );

        // Attachment family fallback matches requested attachment family name.
        let att_fam = declare_new_family(&mut fs, Some("AttachedFont"));
        new_font(&mut fs, ":/0", 0, 0, Some(att_fam));
        declare_family_as_attachment_fallback(&mut fs, att_fam).unwrap();
        let att_face = cache.register(":/0", 0, &[0x2603]);
        let att_style = TextStyle {
            fontname: Some("AttachedFont".to_string()),
            font_size: 18,
            ..Default::default()
        };
        assert_eq!(
            select_and_load_face(&mut fs, &mut backend, &mut cache, &sys, &att_style, 0x2603),
            Some(att_face)
        );

        // Monospace selection uses monofontfile fallback.
        let mono_style = TextStyle {
            monofontname: Some("MissingMono".to_string()),
            style_flags: STYLE_MONOSPACED,
            font_size: 20,
            ..Default::default()
        };
        assert_eq!(
            select_and_load_face(&mut fs, &mut backend, &mut cache, &sys, &mono_style, b'M' as u32),
            Some(mono_face)
        );
    }
}
