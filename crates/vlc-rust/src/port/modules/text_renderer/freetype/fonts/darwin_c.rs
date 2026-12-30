//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/fonts/darwin.c`.
//!
//! Original C module:
//! - Upstream path: `modules/text_renderer/freetype/fonts/darwin.c`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Jean-Baptiste Kempf, Salah-Eddin Shaban
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Implements macOS CoreText font discovery, generic family translation,
//! descriptor scoring/sorting, FreeType face/named-instance indexing,
//! and Unicode codepoint fallback resolution in 100% safe pure Rust.

use std::cmp::Ordering;
use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Font style flag indicating bold weight (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: i32 = 1 << 0;
/// Font style flag indicating italic slant (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: i32 = 1 << 1;

/// FreeType face style flag for italic (`FT_STYLE_FLAG_ITALIC`).
pub const FT_STYLE_FLAG_ITALIC: i32 = 1 << 0;
/// FreeType face style flag for bold (`FT_STYLE_FLAG_BOLD`).
pub const FT_STYLE_FLAG_BOLD: i32 = 1 << 1;

/// TrueType SFNT platform ID for Apple Unicode (`TT_PLATFORM_APPLE_UNICODE`).
pub const TT_PLATFORM_APPLE_UNICODE: u16 = 0;
/// TrueType SFNT name ID for PostScript name (`TT_NAME_ID_PS_NAME`).
pub const TT_NAME_ID_PS_NAME: u16 = 6;

/// Upper weight threshold before CoreText match penalty accrues in `ScoreCTFontMatchResults`.
pub const CORETEXT_WEIGHT_PENALTY_THRESHOLD: f32 = 0.23;

/// Generic CSS/fontconfig family to CoreText local family mapping (`CoreTextGenericMapping`).
pub const CORE_TEXT_GENERIC_MAPPING: &[(&str, &str)] = &[
    ("cursive", "apple chancery"),
    ("fantasy", "papyrus"),
    ("monospace", "courier"),
    ("sans", "helvetica"),
    ("sans-serif", "helvetica"),
    ("serif", "times"),
];

/// Cached PostScript face entry extracted from a font file (`coretext_face_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoreTextFace {
    /// PostScript name of the face or named instance (`psz_name`).
    pub name: Option<String>,
    /// Combined `(instance_index << 16) | face_index` (`i_index`).
    pub index: i32,
    /// VLC font style bitmask (`i_flags`: `VLC_FONT_FLAG_BOLD` / `VLC_FONT_FLAG_ITALIC`).
    pub flags: i32,
}

/// Collection of faces cached per font file path (`coretext_faces_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CoreTextFaces {
    /// All discovered faces and named instances (`vec`).
    pub faces: Vec<CoreTextFace>,
    /// Number of top-level faces reported by FreeType (`i_faces`).
    pub face_count: i32,
}

/// Resolved font entry within a family (`vlc_font_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFont {
    /// Filesystem path to the font file (`psz_fontfile`).
    pub fontfile: String,
    /// Packed `(instance_index << 16) | face_index` (`i_index`).
    pub index: i32,
    /// Style flags (`i_flags`).
    pub flags: i32,
}

/// Font family containing resolved font variants (`vlc_family_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcFamily {
    /// Lowercase or requested family name (`psz_name`).
    pub name: String,
    /// Fonts belonging to this family (`p_fonts`).
    pub fonts: Vec<VlcFont>,
}

/// CoreText font descriptor traits (`kCTFontTraitsAttribute`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CtFontTraits {
    /// Normalized weight trait (`kCTFontWeightTrait`).
    pub weight: Option<f32>,
    /// Normalized width trait (`kCTFontWidthTrait`).
    pub width: Option<f32>,
    /// Symbolic italic trait (`kCTFontItalicTrait`).
    pub is_italic: bool,
}

/// Pure-Rust representation of a CoreText `CTFontDescriptorRef`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CtFontDescriptor {
    /// Font file POSIX path (`kCTFontURLAttribute` -> `CFURLCopyFileSystemPath`).
    pub url_path: Option<String>,
    /// PostScript name (`kCTFontNameAttribute`).
    pub postscript_name: Option<String>,
    /// Family name (`kCTFontFamilyNameAttribute`).
    pub family_name: Option<String>,
    /// Display name (`kCTFontDisplayNameAttribute`).
    pub display_name: Option<String>,
    /// Font traits dictionary (`kCTFontTraitsAttribute`).
    pub traits: CtFontTraits,
}

/// TrueType SFNT name table entry (`FT_SfntName`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SfntNameRecord {
    /// SFNT platform identifier (`platform_id`).
    pub platform_id: u16,
    /// SFNT name identifier (`name_id`).
    pub name_id: u16,
    /// Raw encoded name bytes (`string`, `string_len`).
    pub raw_bytes: Vec<u8>,
}

/// FreeType face metadata inspected by `getFacesInFontFile` (`FT_Face`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FtFaceInfo {
    /// Total faces in the font container (`num_faces`).
    pub num_faces: i32,
    /// Style flags in lower bits and named instance count in `style_flags >> 16`.
    pub style_flags: i32,
    /// Primary PostScript name (`FT_Get_Postscript_Name`).
    pub postscript_name: Option<String>,
    /// PostScript names for named instances `1..=i_instances`, if available.
    pub named_instance_ps_names: Vec<Option<String>>,
    /// SFNT name table records (`FT_Get_Sfnt_Name`).
    pub sfnt_names: Vec<SfntNameRecord>,
}

/// Backend abstraction supplying CoreText descriptors and FreeType face metadata.
pub trait CoreTextBackend {
    /// Loads a FreeType face at `face_index` from `file_path` (`doLoadFace`).
    fn load_face(&self, file_path: &str, face_index: i32) -> Option<FtFaceInfo>;

    /// Returns descriptors for the system UI font and its italic variant
    /// (`CTFontCreateUIFontForLanguage(kCTFontUIFontSystem, ...)` + `kCTFontItalicTrait`).
    fn system_ui_descriptors(&self) -> Vec<CtFontDescriptor>;

    /// Matches descriptors by family name, display name, or PostScript name
    /// (`CTFontCollectionCreateWithFontDescriptors` with duplicate removal).
    fn match_descriptors(&self, family_name: &str) -> Vec<CtFontDescriptor>;

    /// Finds a fallback font family name and descriptor for `codepoint` starting from `base_family`
    /// (`CTFontCreateForString` + `CTFontCopyFamilyName` + `CTFontCopyFontDescriptor`).
    fn find_fallback_font(
        &self,
        base_family: &str,
        codepoint: char,
    ) -> Option<(String, CtFontDescriptor)>;
}

/// Font selector state mirroring the CoreText fields of `vlc_font_select_t`.
#[derive(Debug, Default)]
pub struct VlcFontSelect {
    /// Master list of resolved families (`p_families`).
    pub families: Vec<VlcFamily>,
    /// Lowercase family key to index in `families` (`family_map`).
    pub family_map: HashMap<String, usize>,
    /// Font file path to cached face list (`fontfile_map`).
    pub fontfile_map: HashMap<String, CoreTextFaces>,
    /// Diagnostic messages recorded during font selection (`msg_Dbg` / `msg_Warn`).
    pub debug_logs: Vec<String>,
}

impl VlcFontSelect {
    /// Creates an empty font selector state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new family in `families` and registers it in `family_map` (`NewFamily`).
    pub fn new_family(&mut self, name: &str, key: &str) -> usize {
        let idx = self.families.len();
        self.families.push(VlcFamily {
            name: name.to_string(),
            fonts: Vec::new(),
        });
        self.family_map.insert(key.to_string(), idx);
        idx
    }

    /// Looks up a cached family by lowercase key.
    pub fn get_cached_family(&self, key: &str) -> Option<&VlcFamily> {
        self.family_map.get(key).map(|&idx| &self.families[idx])
    }
}

/// Releases and removes a font file cache entry (`CoreText_FreeFaces`).
pub fn coretext_free_faces(fs: &mut VlcFontSelect, file_path: &str) -> Option<CoreTextFaces> {
    fs.fontfile_map.remove(file_path)
}

/// Extracts the POSIX file system path from a CoreText font descriptor (`getPathForFontDescription`).
pub fn get_path_for_font_description(descriptor: &CtFontDescriptor) -> Option<&str> {
    descriptor.url_path.as_deref()
}

/// Decodes a big-endian UTF-16 byte slice into a Rust `String` (`FromCharset("UTF-16BE", ...)`).
pub fn decode_utf16be(bytes: &[u8]) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
        .collect();
    String::from_utf16(&units).ok()
}

/// Retrieves the PostScript name from a FreeType face (`getPostScriptName`).
///
/// Uses `postscript_name` when present, otherwise scans SFNT records for
/// `TT_PLATFORM_APPLE_UNICODE` + `TT_NAME_ID_PS_NAME` encoded as UTF-16BE.
pub fn get_postscript_name(face: &FtFaceInfo, instance_index: i32) -> Option<String> {
    if instance_index > 0 {
        let idx = (instance_index - 1) as usize;
        if let Some(Some(name)) = face.named_instance_ps_names.get(idx) {
            return Some(name.clone());
        }
    }
    if let Some(name) = &face.postscript_name {
        return Some(name.clone());
    }
    for record in &face.sfnt_names {
        if record.platform_id == TT_PLATFORM_APPLE_UNICODE
            && record.name_id == TT_NAME_ID_PS_NAME
        {
            if let Some(decoded) = decode_utf16be(&record.raw_bytes) {
                return Some(decoded);
            }
        }
    }
    None
}

/// Enumerates and caches all faces and named instances in a font file (`getFacesInFontFile`).
pub fn get_faces_in_font_file<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    file_path: &str,
) -> Option<&'a CoreTextFaces> {
    if !fs.fontfile_map.contains_key(file_path) {
        let loaded = load_faces_in_font_file(backend, file_path)?;
        fs.fontfile_map.insert(file_path.to_string(), loaded);
    }
    fs.fontfile_map.get(file_path)
}

fn load_faces_in_font_file(
    backend: &dyn CoreTextBackend,
    file_path: &str,
) -> Option<CoreTextFaces> {
    let mut faces_out = Vec::new();
    let mut total_faces = 1_i32;
    let mut i = 0_i32;

    while i < total_faces {
        let Some(face) = backend.load_face(file_path, i) else {
            if i == 0 {
                return None;
            }
            i += 1;
            continue;
        };

        total_faces = face.num_faces.max(1);
        let instances = (face.style_flags >> 16).max(0);
        let mut flags = 0_i32;
        if (face.style_flags & FT_STYLE_FLAG_BOLD) != 0 {
            flags |= VLC_FONT_FLAG_BOLD;
        }
        if (face.style_flags & FT_STYLE_FLAG_ITALIC) != 0 {
            flags |= VLC_FONT_FLAG_ITALIC;
        }

        for j in 0..=instances {
            // Mirror FT_Set_Named_Instance: if named instance table exists and slot fails, skip.
            if j > 0
                && !face.named_instance_ps_names.is_empty()
                && face
                    .named_instance_ps_names
                    .get((j - 1) as usize)
                    .is_none()
            {
                continue;
            }
            faces_out.push(CoreTextFace {
                name: get_postscript_name(&face, j),
                index: (j << 16) | i,
                flags,
            });
        }

        i += 1;
    }

    Some(CoreTextFaces {
        faces: faces_out,
        face_count: total_faces,
    })
}

/// Finds a cached face matching `postscript_name` in `file_path` (`getFaceByPostScriptName`).
///
/// Falls back to the sole face entry when `face_count == 1`.
pub fn get_face_by_postscript_name<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    file_path: &str,
    postscript_name: &str,
) -> Option<&'a CoreTextFace> {
    let faces = get_faces_in_font_file(fs, backend, file_path)?;
    if let Some(found) = faces
        .faces
        .iter()
        .find(|face| face.name.as_deref() == Some(postscript_name))
    {
        return Some(found);
    }
    if faces.face_count == 1 {
        faces.faces.first()
    } else {
        None
    }
}

/// Resolves the FreeType face entry corresponding to a CoreText descriptor (`getFaceForDescriptor`).
pub fn get_face_for_descriptor<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    file_path: &str,
    descriptor: &CtFontDescriptor,
) -> Option<&'a CoreTextFace> {
    let font_name = descriptor.postscript_name.as_deref()?;
    get_face_by_postscript_name(fs, backend, file_path, font_name)
}

/// Appends a resolved font face to a family (`addNewFontToFamily`).
pub fn add_new_font_to_family(
    fs: &mut VlcFontSelect,
    path: String,
    family_idx: usize,
    face: &CoreTextFace,
) {
    let face_name = face.name.as_deref().unwrap_or("<unnamed>");
    fs.debug_logs.push(format!(
        "New font: ({face_name}) {:x} path '{path}'",
        face.flags
    ));
    if let Some(family) = fs.families.get_mut(family_idx) {
        family.fonts.push(VlcFont {
            fontfile: path,
            index: face.index,
            flags: face.flags,
        });
    }
}

/// Resolves a CoreText descriptor and adds its font to `family_idx` (`addDescriptorToFamily`).
pub fn add_descriptor_to_family(
    fs: &mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    descriptor: &CtFontDescriptor,
    family_idx: usize,
) {
    let Some(path) = get_path_for_font_description(descriptor) else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let path_owned = path.to_string();
    if let Some(face) = get_face_for_descriptor(fs, backend, &path_owned, descriptor).cloned() {
        add_new_font_to_family(fs, path_owned, family_idx, &face);
    }
}

/// Translates generic CSS/font family aliases to macOS CoreText names (`CoreText_TranslateGenericFamily`).
pub fn coretext_translate_generic_family(family: &str) -> &str {
    for &(generic, local) in CORE_TEXT_GENERIC_MAPPING {
        if generic.eq_ignore_ascii_case(family) {
            return local;
        }
    }
    family
}

/// Scores a CoreText font descriptor for family match preference (`ScoreCTFontMatchResults`).
///
/// Lower scores indicate closer-to-regular weight and normal width.
pub fn score_ct_font_match_results(desc: &CtFontDescriptor) -> f32 {
    let mut score = 0.0_f32;
    if let Some(weight) = desc.traits.weight {
        if weight < 0.0 {
            score -= weight;
        } else if weight > CORETEXT_WEIGHT_PENALTY_THRESHOLD {
            score += weight - CORETEXT_WEIGHT_PENALTY_THRESHOLD;
        }
    }
    if let Some(width) = desc.traits.width {
        score += width.abs();
    }
    score
}

/// Comparator ordering two CoreText font descriptors by ascending match score (`SortCTFontMatchResults`).
pub fn sort_ct_font_match_results(
    desc1: &CtFontDescriptor,
    desc2: &CtFontDescriptor,
) -> Ordering {
    let score1 = score_ct_font_match_results(desc1);
    let score2 = score_ct_font_match_results(desc2);
    if score1 <= score2 {
        if score1 == score2 {
            Ordering::Equal
        } else {
            Ordering::Less
        }
    } else {
        Ordering::Greater
    }
}

fn resolve_system_family_idx(
    fs: &mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    lcname: &str,
) -> VlcResult<usize> {
    let descriptors = backend.system_ui_descriptors();
    if descriptors.is_empty() {
        return Err(VlcError::Generic(
            "CTFontCreateUIFontForLanguage returned no system UI font".to_string(),
        ));
    }
    let family_idx = fs.new_family(lcname, lcname);
    for desc in &descriptors {
        add_descriptor_to_family(fs, backend, desc, family_idx);
    }
    Ok(family_idx)
}

/// Populates the `"system-ui"` family from the CoreText UI font and its italic variant (`CoreText_GetSystemFamily`).
pub fn coretext_get_system_family<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    lcname: &str,
) -> VlcResult<&'a VlcFamily> {
    let family_idx = resolve_system_family_idx(fs, backend, lcname)?;
    Ok(&fs.families[family_idx])
}

/// Resolves and caches a font family by lowercase name via CoreText (`CoreText_GetFamily`).
pub fn coretext_get_family<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    lcname: &str,
) -> VlcResult<&'a VlcFamily> {
    let translated = coretext_translate_generic_family(lcname);

    let family_idx = if let Some(&idx) = fs.family_map.get(translated) {
        idx
    } else if translated == "system-ui" {
        resolve_system_family_idx(fs, backend, translated)?
    } else {
        fs.debug_logs
            .push(format!("Creating new family for '{translated}'"));

        let mut matched = backend.match_descriptors(translated);
        matched.sort_by(sort_ct_font_match_results);

        let idx = fs.new_family(translated, translated);
        for desc in &matched {
            add_descriptor_to_family(fs, backend, desc, idx);
        }
        idx
    };

    Ok(&fs.families[family_idx])
}

/// Resolves a fallback font family capable of rendering `codepoint` (`CoreText_GetFallbacks`).
///
/// Returns `Ok(None)` when CoreText returns a fallback font without a backing file path,
/// matching upstream `darwin.c` (`i_ret = VLC_SUCCESS; *pp_result = NULL`).
pub fn coretext_get_fallbacks<'a>(
    fs: &'a mut VlcFontSelect,
    backend: &dyn CoreTextBackend,
    lcname: &str,
    codepoint: u32,
) -> VlcResult<Option<&'a VlcFamily>> {
    let ch = char::from_u32(codepoint).ok_or_else(|| {
        VlcError::InvalidArg(format!("invalid Unicode codepoint: 0x{codepoint:X}"))
    })?;
    let translated = coretext_translate_generic_family(lcname);

    let Some((fallback_family_name, fallback_descriptor)) =
        backend.find_fallback_font(translated, ch)
    else {
        return Err(VlcError::Generic(format!(
            "CoreText fallback lookup failed for '{translated}' U+{codepoint:04X}"
        )));
    };

    let lc_fallback = fallback_family_name.to_lowercase();
    let family_idx = if let Some(&idx) = fs.family_map.get(&lc_fallback) {
        Some(idx)
    } else if let Some(font_path) =
        get_path_for_font_description(&fallback_descriptor).filter(|p| !p.is_empty())
    {
        let font_path_owned = font_path.to_string();
        let Some(face) =
            get_face_for_descriptor(fs, backend, &font_path_owned, &fallback_descriptor).cloned()
        else {
            return Err(VlcError::Generic(format!(
                "Failed to match fallback descriptor in '{font_path_owned}'"
            )));
        };

        fs.debug_logs
            .push(format!("Will deploy fallback font '{fallback_family_name}'"));

        let idx = fs.new_family(&lc_fallback, &lc_fallback);
        add_new_font_to_family(fs, font_path_owned, idx, &face);
        Some(idx)
    } else {
        None
    };

    Ok(family_idx.map(|idx| &fs.families[idx]))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockCoreTextBackend {
        faces: HashMap<(String, i32), FtFaceInfo>,
        families: HashMap<String, Vec<CtFontDescriptor>>,
        system_ui: Vec<CtFontDescriptor>,
        fallbacks: HashMap<(String, char), (String, CtFontDescriptor)>,
    }

    impl CoreTextBackend for MockCoreTextBackend {
        fn load_face(&self, file_path: &str, face_index: i32) -> Option<FtFaceInfo> {
            self.faces.get(&(file_path.to_string(), face_index)).cloned()
        }

        fn system_ui_descriptors(&self) -> Vec<CtFontDescriptor> {
            self.system_ui.clone()
        }

        fn match_descriptors(&self, family_name: &str) -> Vec<CtFontDescriptor> {
            self.families.get(family_name).cloned().unwrap_or_default()
        }

        fn find_fallback_font(
            &self,
            base_family: &str,
            codepoint: char,
        ) -> Option<(String, CtFontDescriptor)> {
            self.fallbacks
                .get(&(base_family.to_string(), codepoint))
                .cloned()
        }
    }

    #[test]
    fn test_translate_generic_family() {
        assert_eq!(coretext_translate_generic_family("sans-serif"), "helvetica");
        assert_eq!(coretext_translate_generic_family("SANS"), "helvetica");
        assert_eq!(coretext_translate_generic_family("Monospace"), "courier");
        assert_eq!(coretext_translate_generic_family("SERIF"), "times");
        assert_eq!(coretext_translate_generic_family("cursive"), "apple chancery");
        assert_eq!(coretext_translate_generic_family("fantasy"), "papyrus");
        assert_eq!(coretext_translate_generic_family("system-ui"), "system-ui");
        assert_eq!(coretext_translate_generic_family("menlo"), "menlo");
    }

    #[test]
    fn test_score_and_sort_ct_font_match_results() {
        let regular = CtFontDescriptor {
            postscript_name: Some("Helvetica".to_string()),
            traits: CtFontTraits {
                weight: Some(0.0),
                width: Some(0.0),
                is_italic: false,
            },
            ..Default::default()
        };
        let medium = CtFontDescriptor {
            postscript_name: Some("Helvetica-Medium".to_string()),
            traits: CtFontTraits {
                weight: Some(0.23),
                width: Some(0.0),
                is_italic: false,
            },
            ..Default::default()
        };
        let light_condensed = CtFontDescriptor {
            postscript_name: Some("Helvetica-LightCond".to_string()),
            traits: CtFontTraits {
                weight: Some(-0.4),
                width: Some(-0.2),
                is_italic: false,
            },
            ..Default::default()
        };
        let bold = CtFontDescriptor {
            postscript_name: Some("Helvetica-Bold".to_string()),
            traits: CtFontTraits {
                weight: Some(0.53),
                width: Some(0.0),
                is_italic: false,
            },
            ..Default::default()
        };

        assert!((score_ct_font_match_results(&regular) - 0.0).abs() < 1e-6);
        assert!((score_ct_font_match_results(&medium) - 0.0).abs() < 1e-6);
        assert!((score_ct_font_match_results(&light_condensed) - 0.6).abs() < 1e-6);
        assert!((score_ct_font_match_results(&bold) - 0.3).abs() < 1e-6);

        assert_eq!(sort_ct_font_match_results(&regular, &medium), Ordering::Equal);
        assert_eq!(sort_ct_font_match_results(&regular, &bold), Ordering::Less);
        assert_eq!(
            sort_ct_font_match_results(&light_condensed, &bold),
            Ordering::Greater
        );
    }

    #[test]
    fn test_faces_in_font_file_instances_and_sfnt_utf16be() {
        let mut faces = HashMap::new();
        faces.insert(
            ("/System/Library/Fonts/Test.ttc".to_string(), 0),
            FtFaceInfo {
                num_faces: 2,
                style_flags: (1 << 16) | FT_STYLE_FLAG_BOLD,
                postscript_name: Some("Test-Bold".to_string()),
                named_instance_ps_names: vec![Some("Test-Black".to_string())],
                sfnt_names: Vec::new(),
            },
        );
        let utf16be_ps: Vec<u8> = "Test-Italic"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        faces.insert(
            ("/System/Library/Fonts/Test.ttc".to_string(), 1),
            FtFaceInfo {
                num_faces: 2,
                style_flags: FT_STYLE_FLAG_ITALIC,
                postscript_name: None,
                named_instance_ps_names: Vec::new(),
                sfnt_names: vec![SfntNameRecord {
                    platform_id: TT_PLATFORM_APPLE_UNICODE,
                    name_id: TT_NAME_ID_PS_NAME,
                    raw_bytes: utf16be_ps,
                }],
            },
        );

        let backend = MockCoreTextBackend {
            faces,
            families: HashMap::new(),
            system_ui: Vec::new(),
            fallbacks: HashMap::new(),
        };
        let mut fs = VlcFontSelect::new();

        let cached = get_faces_in_font_file(&mut fs, &backend, "/System/Library/Fonts/Test.ttc")
            .expect("faces should load");
        assert_eq!(cached.face_count, 2);
        assert_eq!(cached.faces.len(), 3);
        assert_eq!(cached.faces[0].name.as_deref(), Some("Test-Bold"));
        assert_eq!(cached.faces[0].index, 0);
        assert_eq!(cached.faces[0].flags, VLC_FONT_FLAG_BOLD);
        assert_eq!(cached.faces[1].name.as_deref(), Some("Test-Black"));
        assert_eq!(cached.faces[1].index, 1 << 16);
        assert_eq!(cached.faces[2].name.as_deref(), Some("Test-Italic"));
        assert_eq!(cached.faces[2].index, 1);
        assert_eq!(cached.faces[2].flags, VLC_FONT_FLAG_ITALIC);

        let by_name = get_face_by_postscript_name(
            &mut fs,
            &backend,
            "/System/Library/Fonts/Test.ttc",
            "Test-Italic",
        )
        .expect("should resolve UTF-16BE PS name");
        assert_eq!(by_name.index, 1);

        let removed = coretext_free_faces(&mut fs, "/System/Library/Fonts/Test.ttc");
        assert!(removed.is_some());
        assert!(!fs.fontfile_map.contains_key("/System/Library/Fonts/Test.ttc"));
    }

    #[test]
    fn test_get_family_system_ui_and_fallbacks() {
        let mut faces = HashMap::new();
        faces.insert(
            ("/System/Library/Fonts/Helvetica.ttc".to_string(), 0),
            FtFaceInfo {
                num_faces: 1,
                style_flags: 0,
                postscript_name: Some("Helvetica".to_string()),
                ..Default::default()
            },
        );
        faces.insert(
            ("/System/Library/Fonts/HelveticaBold.ttc".to_string(), 0),
            FtFaceInfo {
                num_faces: 1,
                style_flags: FT_STYLE_FLAG_BOLD,
                postscript_name: Some("Helvetica-Bold".to_string()),
                ..Default::default()
            },
        );
        faces.insert(
            ("/System/Library/Fonts/SFNS.ttf".to_string(), 0),
            FtFaceInfo {
                num_faces: 1,
                style_flags: 0,
                postscript_name: Some(".SFNS-Regular".to_string()),
                ..Default::default()
            },
        );
        faces.insert(
            ("/System/Library/Fonts/AppleColorEmoji.ttc".to_string(), 0),
            FtFaceInfo {
                num_faces: 1,
                style_flags: 0,
                postscript_name: Some("AppleColorEmoji".to_string()),
                ..Default::default()
            },
        );

        let mut families = HashMap::new();
        families.insert(
            "helvetica".to_string(),
            vec![
                CtFontDescriptor {
                    url_path: Some("/System/Library/Fonts/HelveticaBold.ttc".to_string()),
                    postscript_name: Some("Helvetica-Bold".to_string()),
                    traits: CtFontTraits {
                        weight: Some(0.5),
                        width: Some(0.0),
                        is_italic: false,
                    },
                    ..Default::default()
                },
                CtFontDescriptor {
                    url_path: Some("/System/Library/Fonts/Helvetica.ttc".to_string()),
                    postscript_name: Some("Helvetica".to_string()),
                    traits: CtFontTraits {
                        weight: Some(0.0),
                        width: Some(0.0),
                        is_italic: false,
                    },
                    ..Default::default()
                },
            ],
        );

        let mut fallbacks = HashMap::new();
        fallbacks.insert(
            ("helvetica".to_string(), '😀'),
            (
                "Apple Color Emoji".to_string(),
                CtFontDescriptor {
                    url_path: Some("/System/Library/Fonts/AppleColorEmoji.ttc".to_string()),
                    postscript_name: Some("AppleColorEmoji".to_string()),
                    ..Default::default()
                },
            ),
        );
        fallbacks.insert(
            ("helvetica".to_string(), '𝄞'),
            (
                "LastResort".to_string(),
                CtFontDescriptor {
                    url_path: Some(String::new()),
                    postscript_name: Some("LastResort".to_string()),
                    ..Default::default()
                },
            ),
        );

        let backend = MockCoreTextBackend {
            faces,
            families,
            system_ui: vec![CtFontDescriptor {
                url_path: Some("/System/Library/Fonts/SFNS.ttf".to_string()),
                postscript_name: Some(".SFNS-Regular".to_string()),
                ..Default::default()
            }],
            fallbacks,
        };

        let mut fs = VlcFontSelect::new();

        let sans = coretext_get_family(&mut fs, &backend, "sans-serif")
            .expect("sans-serif family should resolve");
        assert_eq!(sans.name, "helvetica");
        assert_eq!(sans.fonts.len(), 2);
        assert_eq!(
            sans.fonts[0].fontfile,
            "/System/Library/Fonts/Helvetica.ttc"
        );
        assert_eq!(
            sans.fonts[1].fontfile,
            "/System/Library/Fonts/HelveticaBold.ttc"
        );
        assert_eq!(sans.fonts[1].flags, VLC_FONT_FLAG_BOLD);

        let sys = coretext_get_family(&mut fs, &backend, "system-ui")
            .expect("system-ui should resolve");
        assert_eq!(sys.fonts.len(), 1);
        assert_eq!(sys.fonts[0].fontfile, "/System/Library/Fonts/SFNS.ttf");

        let fb = coretext_get_fallbacks(&mut fs, &backend, "sans", '😀' as u32)
            .expect("fallback lookup should succeed")
            .expect("emoji fallback family should exist");
        assert_eq!(fb.name, "apple color emoji");
        assert_eq!(fb.fonts[0].fontfile, "/System/Library/Fonts/AppleColorEmoji.ttc");

        let empty_fb = coretext_get_fallbacks(&mut fs, &backend, "sans", '𝄞' as u32)
            .expect("empty path returns Ok(None)");
        assert!(empty_fb.is_none());
    }
}
