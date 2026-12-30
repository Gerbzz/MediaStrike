//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/ftcache.c`
//! (and its companion declarations in `modules/text_renderer/freetype/ftcache.h`):
//! FreeType2 font face, charmap, glyph, and outlined-glyph LRU cache.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/text_renderer/freetype/ftcache.c`)
//! - Copyright (C) 2020 - VideoLabs, VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::prelude::*;

/// Unsigned FreeType integer (`FT_UInt`).
pub type FtUInt = u32;

/// Signed FreeType integer (`FT_Int`).
pub type FtInt = i32;

/// Signed FreeType long integer (`FT_Long`), used for face `style_flags`.
pub type FtLong = i64;

/// FreeType error code (`FT_Error`, `0` = success).
pub type FtError = i32;

/// FreeType Unicode charmap encoding tag (`FT_ENCODING_UNICODE = 'unic'`).
pub const FT_ENCODING_UNICODE: u32 = u32::from_be_bytes(*b"unic");

/// Default FreeType glyph load flag (`FT_LOAD_DEFAULT`).
pub const FT_LOAD_DEFAULT: i32 = 0;

/// FreeType load flag suppressing embedded bitmaps (`FT_LOAD_NO_BITMAP`).
pub const FT_LOAD_NO_BITMAP: i32 = 1 << 3;

/// FreeType face style flag for italic faces (`FT_STYLE_FLAG_ITALIC`).
pub const FT_STYLE_FLAG_ITALIC: FtLong = 1 << 0;

/// FreeType face style flag for bold faces (`FT_STYLE_FLAG_BOLD`).
pub const FT_STYLE_FLAG_BOLD: FtLong = 1 << 1;

/// Initial dictionary capacity for `face_ids` in `vlc_ftcache_New`.
pub const DEFAULT_FACE_ID_MAP_CAPACITY: usize = 50;

/// Maximum entries passed to `vlc_lru_New` for derived outlined glyphs.
pub const DEFAULT_CUSTOM_GLYPH_LRU_MAX: usize = 128;

/// Maximum concurrent faces retained by `FTC_Manager_New`.
pub const FTC_MAX_FACES: usize = 4;

/// Maximum concurrent sizes retained by `FTC_Manager_New`.
pub const FTC_MAX_SIZES: usize = 8;

/// Opaque handle to a registered [`VlcFaceId`] within [`VlcFtCache`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct VlcFaceIdHandle(pub usize);

/// Font face identity stored in the face ID dictionary (`vlc_face_id_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFaceId {
    pub filename: String,
    pub idx: u32,
    pub charmap_index: i32,
}

impl VlcFaceId {
    /// Creates a new face ID with an unresolved `charmap_index` (`-1`).
    pub fn new(filename: impl Into<String>, idx: u32) -> Self {
        Self {
            filename: filename.into(),
            idx,
            charmap_index: -1,
        }
    }
}

/// Pixel dimensions for loading a scaled face (`vlc_ftcache_metrics_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Hash)]
pub struct VlcFtcacheMetrics {
    pub width_px: i32,
    pub height_px: i32,
}

impl VlcFtcacheMetrics {
    /// Creates a new metrics descriptor in pixels.
    pub const fn new(width_px: i32, height_px: i32) -> Self {
        Self {
            width_px,
            height_px,
        }
    }
}

/// FreeType cache scaler state (`FTC_ScalerRec`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct FtcScalerRec {
    pub face_id: Option<VlcFaceIdHandle>,
    pub width: i32,
    pub height: i32,
    pub pixel: i32,
    pub x_res: u32,
    pub y_res: u32,
}

/// Loaded FreeType font face metadata (`FT_Face` subset used by `ftcache`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtFace {
    pub family_name: String,
    pub style_flags: FtLong,
    pub num_glyphs: u32,
    pub active_charmap: Option<u32>,
    pub charmap_index: i32,
}

impl FtFace {
    /// Creates a face descriptor with an active Unicode charmap.
    pub fn new(family_name: impl Into<String>, style_flags: FtLong, num_glyphs: u32) -> Self {
        Self {
            family_name: family_name.into(),
            style_flags,
            num_glyphs,
            active_charmap: Some(FT_ENCODING_UNICODE),
            charmap_index: 0,
        }
    }
}

/// Loaded FreeType size instance (`FT_Size` subset used by `ftcache`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtSize {
    pub face: FtFace,
    pub width_px: i32,
    pub height_px: i32,
}

/// Cached or derived FreeType glyph (`FT_Glyph`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtGlyph {
    pub glyph_index: FtUInt,
    pub width_px: i32,
    pub height_px: i32,
    pub load_flags: i32,
    pub advance_x: i32,
    pub advance_y: i32,
    pub bitmap_bytes: Vec<u8>,
    pub is_outline: bool,
}

impl FtGlyph {
    /// Estimates the memory footprint of this glyph in bytes for cache budgeting.
    pub fn byte_size(&self) -> usize {
        std::mem::size_of::<Self>().saturating_add(self.bitmap_bytes.len())
    }
}

/// Identifier of an active cache node inside `FTC_ImageCache` (`FTC_Node`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct FtcNodeId(pub u64);

/// Glyph handle returned by `vlc_ftcache_GetGlyphForCurrentFace` (`vlc_ftcache_glyph_t`).
///
/// Always initialize with [`VlcFtcacheGlyph::init`] (or `Default`) and release via
/// [`VlcFtCache::glyph_release`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcFtcacheGlyph {
    pub p_glyph: Option<FtGlyph>,
    pub node_ref: Option<FtcNodeId>,
}

impl VlcFtcacheGlyph {
    /// Initializes an empty glyph handle (`vlc_ftcache_Glyph_Init`).
    pub fn init(&mut self) {
        self.p_glyph = None;
        self.node_ref = None;
    }
}

/// Reference-counted handle to a derived custom glyph (`vlc_ftcache_custom_glyph_ref_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFtcacheCustomGlyphRef {
    glyph: Arc<FtGlyph>,
}

impl VlcFtcacheCustomGlyphRef {
    /// Borrows the underlying glyph.
    pub fn glyph(&self) -> &FtGlyph {
        &self.glyph
    }

    /// Returns the current strong reference count (including the LRU cache reference if cached).
    pub fn refcount(&self) -> usize {
        Arc::strong_count(&self.glyph)
    }
}

/// Custom modified glyph handle (`vlc_ftcache_custom_glyph_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcFtcacheCustomGlyph {
    pub p_glyph: Option<FtGlyph>,
    pub glyph_ref: Option<VlcFtcacheCustomGlyphRef>,
}

impl VlcFtcacheCustomGlyph {
    /// Initializes an empty custom glyph handle (`vlc_ftcache_Custom_Glyph_Init`).
    pub fn init(&mut self) {
        self.p_glyph = None;
        self.glyph_ref = None;
    }

    /// Releases the reference to the custom glyph and resets the handle
    /// (`vlc_ftcache_Custom_Glyph_Release`).
    pub fn release(&mut self) {
        self.init();
    }
}

/// Backend font-loading and FreeType2 rasterization interface used by [`VlcFtCache`].
///
/// Mirrors `doLoadFace`, `FT_Select_Charmap`, `FT_Get_Char_Index`, and glyph loading
/// without requiring C FFI bindings.
pub trait FtFontLoader {
    /// Loads a font face from `fontfile` at face index `idx` (`doLoadFace`).
    fn do_load_face(&mut self, fontfile: &str, idx: u32) -> VlcResult<FtFace>;

    /// Selects the requested charmap encoding (`FT_Select_Charmap`).
    fn select_charmap(&mut self, face: &mut FtFace, encoding: u32) -> VlcResult<()> {
        if encoding == FT_ENCODING_UNICODE && face.charmap_index >= 0 {
            face.active_charmap = Some(encoding);
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "failed to select charmap 0x{encoding:08x} for font face '{}'",
                face.family_name
            )))
        }
    }

    /// Resolves a Unicode `codepoint` to a glyph index (`FT_Get_Char_Index`).
    fn lookup_charmap(&mut self, face: &FtFace, charmap_index: i32, codepoint: FtUInt) -> FtUInt;

    /// Loads a glyph for `face` at the given pixel dimensions and `load_flags`.
    fn load_glyph(
        &mut self,
        face: &FtFace,
        width_px: i32,
        height_px: i32,
        load_flags: i32,
        glyph_index: FtUInt,
    ) -> VlcResult<FtGlyph>;
}

/// In-memory font record for [`MemoryFontLoader`].
#[derive(Debug, Clone)]
pub struct MemoryFontFace {
    pub face: FtFace,
    pub supports_unicode: bool,
    pub charmap: HashMap<FtUInt, FtUInt>,
}

impl MemoryFontFace {
    /// Creates an in-memory font face with Unicode support enabled.
    pub fn new(family_name: impl Into<String>, style_flags: FtLong, num_glyphs: u32) -> Self {
        Self {
            face: FtFace::new(family_name, style_flags, num_glyphs),
            supports_unicode: true,
            charmap: HashMap::new(),
        }
    }

    /// Maps a Unicode codepoint to a glyph index.
    pub fn map_codepoint(&mut self, codepoint: FtUInt, glyph_index: FtUInt) {
        self.charmap.insert(codepoint, glyph_index);
    }
}

/// Self-contained in-memory [`FtFontLoader`] suitable for standalone usage and tests.
#[derive(Debug, Default)]
pub struct MemoryFontLoader {
    fonts: HashMap<(String, u32), MemoryFontFace>,
    pub load_face_calls: usize,
    pub lookup_charmap_calls: usize,
    pub load_glyph_calls: usize,
}

impl MemoryFontLoader {
    /// Creates an empty in-memory font loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a font face under `(fontfile, idx)`.
    pub fn insert_font(&mut self, fontfile: impl Into<String>, idx: u32, face: MemoryFontFace) {
        self.fonts.insert((fontfile.into(), idx), face);
    }
}

impl FtFontLoader for MemoryFontLoader {
    fn do_load_face(&mut self, fontfile: &str, idx: u32) -> VlcResult<FtFace> {
        self.load_face_calls += 1;
        let entry = self
            .fonts
            .get(&(fontfile.to_owned(), idx))
            .ok_or_else(|| VlcError::NotFound(format!("{fontfile}#{idx}")))?;
        let mut face = entry.face.clone();
        if !entry.supports_unicode {
            face.active_charmap = None;
            face.charmap_index = -1;
        }
        Ok(face)
    }

    fn select_charmap(&mut self, face: &mut FtFace, encoding: u32) -> VlcResult<()> {
        if encoding == FT_ENCODING_UNICODE && face.charmap_index >= 0 {
            face.active_charmap = Some(encoding);
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "font face '{}' has no Unicode charmap",
                face.family_name
            )))
        }
    }

    fn lookup_charmap(&mut self, face: &FtFace, _charmap_index: i32, codepoint: FtUInt) -> FtUInt {
        self.lookup_charmap_calls += 1;
        for entry in self.fonts.values() {
            if entry.face.family_name == face.family_name
                && entry.face.style_flags == face.style_flags
            {
                return entry.charmap.get(&codepoint).copied().unwrap_or(0);
            }
        }
        0
    }

    fn load_glyph(
        &mut self,
        _face: &FtFace,
        width_px: i32,
        height_px: i32,
        load_flags: i32,
        glyph_index: FtUInt,
    ) -> VlcResult<FtGlyph> {
        self.load_glyph_calls += 1;
        let w = width_px.max(1);
        let h = height_px.max(1);
        Ok(FtGlyph {
            glyph_index,
            width_px,
            height_px,
            load_flags,
            advance_x: w,
            advance_y: 0,
            bitmap_bytes: vec![0xFF; (w as usize).min(64).saturating_mul((h as usize).min(64))],
            is_outline: (load_flags & FT_LOAD_NO_BITMAP) != 0,
        })
    }
}

#[derive(Debug, Clone)]
struct CachedFaceEntry {
    face_id: VlcFaceIdHandle,
    face: FtFace,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
struct SizeKey {
    face_id: VlcFaceIdHandle,
    width_px: i32,
    height_px: i32,
}

#[derive(Debug, Clone)]
struct CachedSizeEntry {
    key: SizeKey,
    size: FtSize,
}

/// Bounded face and size manager mirroring FreeType's `FTC_Manager`.
#[derive(Debug)]
struct FtcManager {
    max_faces: usize,
    max_sizes: usize,
    max_bytes: usize,
    faces: VecDeque<CachedFaceEntry>,
    sizes: VecDeque<CachedSizeEntry>,
}

impl FtcManager {
    fn new(max_faces: usize, max_sizes: usize, max_bytes: usize) -> Self {
        Self {
            max_faces: max_faces.max(1),
            max_sizes: max_sizes.max(1),
            max_bytes,
            faces: VecDeque::with_capacity(max_faces.max(1)),
            sizes: VecDeque::with_capacity(max_sizes.max(1)),
        }
    }

    fn lookup_face<'a, L: FtFontLoader>(
        &'a mut self,
        face_id: VlcFaceIdHandle,
        face_table: &mut [VlcFaceId],
        loader: &mut L,
    ) -> VlcResult<&'a FtFace> {
        if let Some(pos) = self.faces.iter().position(|e| e.face_id == face_id) {
            if pos > 0 {
                if let Some(entry) = self.faces.remove(pos) {
                    self.faces.push_front(entry);
                }
            }
        } else {
            let face = request_face(face_id, face_table, loader)?;
            while self.faces.len() >= self.max_faces {
                self.faces.pop_back();
            }
            self.faces.push_front(CachedFaceEntry { face_id, face });
        }
        Ok(&self.faces[0].face)
    }

    fn lookup_size<'a, L: FtFontLoader>(
        &'a mut self,
        scaler: &FtcScalerRec,
        face_table: &mut [VlcFaceId],
        loader: &mut L,
    ) -> VlcResult<&'a FtSize> {
        let face_id = scaler
            .face_id
            .ok_or_else(|| VlcError::InvalidArg("scaler has no active face_id".to_owned()))?;
        let key = SizeKey {
            face_id,
            width_px: scaler.width,
            height_px: scaler.height,
        };
        if let Some(pos) = self.sizes.iter().position(|e| e.key == key) {
            if pos > 0 {
                if let Some(entry) = self.sizes.remove(pos) {
                    self.sizes.push_front(entry);
                }
            }
        } else {
            let face = self.lookup_face(face_id, face_table, loader)?.clone();
            while self.sizes.len() >= self.max_sizes {
                self.sizes.pop_back();
            }
            let size = FtSize {
                face,
                width_px: scaler.width,
                height_px: scaler.height,
            };
            self.sizes.push_front(CachedSizeEntry { key, size });
        }
        Ok(&self.sizes[0].size)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
struct ImageCacheKey {
    face_id: VlcFaceIdHandle,
    width_px: i32,
    height_px: i32,
    load_flags: i32,
    glyph_index: FtUInt,
}

#[derive(Debug, Clone)]
struct ImageCacheNode {
    key: ImageCacheKey,
    glyph: FtGlyph,
    byte_size: usize,
    refcount: usize,
    in_cache: bool,
}

/// Bounded glyph image cache mirroring FreeType's `FTC_ImageCache`.
#[derive(Debug)]
struct FtcImageCache {
    next_node_id: u64,
    current_bytes: usize,
    nodes: HashMap<FtcNodeId, ImageCacheNode>,
    key_to_node: HashMap<ImageCacheKey, FtcNodeId>,
    lru_order: VecDeque<FtcNodeId>,
}

impl FtcImageCache {
    fn new() -> Self {
        Self {
            next_node_id: 1,
            current_bytes: 0,
            nodes: HashMap::new(),
            key_to_node: HashMap::new(),
            lru_order: VecDeque::new(),
        }
    }

    fn promote_node(&mut self, node_id: FtcNodeId) {
        if let Some(pos) = self.lru_order.iter().position(|&id| id == node_id) {
            self.lru_order.remove(pos);
        }
        self.lru_order.push_front(node_id);
    }

    fn evict_for_budget(&mut self, max_bytes: usize, incoming_bytes: usize) {
        let mut idx = self.lru_order.len();
        while self.current_bytes.saturating_add(incoming_bytes) > max_bytes && idx > 0 {
            idx -= 1;
            let candidate_id = self.lru_order[idx];
            let can_evict = self
                .nodes
                .get(&candidate_id)
                .is_some_and(|n| n.in_cache && n.refcount <= 1);
            if can_evict {
                self.lru_order.remove(idx);
                if let Some(removed) = self.nodes.remove(&candidate_id) {
                    self.key_to_node.remove(&removed.key);
                    self.current_bytes = self.current_bytes.saturating_sub(removed.byte_size);
                }
            }
        }
    }

    fn lookup_scaler<L: FtFontLoader>(
        &mut self,
        manager: &mut FtcManager,
        face_table: &mut [VlcFaceId],
        loader: &mut L,
        scaler: &FtcScalerRec,
        load_flags: i32,
        glyph_index: FtUInt,
    ) -> VlcResult<(FtGlyph, FtcNodeId)> {
        let face_id = scaler
            .face_id
            .ok_or_else(|| VlcError::InvalidArg("no active face loaded".to_owned()))?;
        let key = ImageCacheKey {
            face_id,
            width_px: scaler.width,
            height_px: scaler.height,
            load_flags,
            glyph_index,
        };

        if let Some(&node_id) = self.key_to_node.get(&key) {
            self.promote_node(node_id);
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.refcount += 1;
                return Ok((node.glyph.clone(), node_id));
            }
        }

        let size = manager.lookup_size(scaler, face_table, loader)?;
        let glyph = loader.load_glyph(
            &size.face,
            scaler.width,
            scaler.height,
            load_flags,
            glyph_index,
        )?;
        let byte_size = glyph.byte_size().max(1);

        self.evict_for_budget(manager.max_bytes, byte_size);

        let node_id = FtcNodeId(self.next_node_id);
        self.next_node_id += 1;

        let keep_in_cache = self.current_bytes.saturating_add(byte_size) <= manager.max_bytes;
        let node = ImageCacheNode {
            key,
            glyph: glyph.clone(),
            byte_size,
            refcount: if keep_in_cache { 2 } else { 1 },
            in_cache: keep_in_cache,
        };

        if keep_in_cache {
            self.current_bytes = self.current_bytes.saturating_add(byte_size);
            self.key_to_node.insert(key, node_id);
            self.lru_order.push_front(node_id);
        }
        self.nodes.insert(node_id, node);

        Ok((glyph, node_id))
    }

    fn node_unref(&mut self, node_id: FtcNodeId, max_bytes: usize) {
        let should_remove = if let Some(node) = self.nodes.get_mut(&node_id) {
            node.refcount = node.refcount.saturating_sub(1);
            node.refcount == 0
        } else {
            false
        };

        if should_remove {
            if let Some(pos) = self.lru_order.iter().position(|&id| id == node_id) {
                self.lru_order.remove(pos);
            }
            if let Some(removed) = self.nodes.remove(&node_id) {
                self.key_to_node.remove(&removed.key);
                if removed.in_cache {
                    self.current_bytes = self.current_bytes.saturating_sub(removed.byte_size);
                }
            }
        } else {
            self.evict_for_budget(max_bytes, 0);
        }
    }

    fn node_refcount(&self, node_id: FtcNodeId) -> usize {
        self.nodes.get(&node_id).map_or(0, |n| n.refcount)
    }

    fn cached_count(&self) -> usize {
        self.key_to_node.len()
    }

    fn clear(&mut self) {
        self.nodes.clear();
        self.key_to_node.clear();
        self.lru_order.clear();
        self.current_bytes = 0;
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
struct CMapCacheKey {
    face_id: VlcFaceIdHandle,
    charmap_index: i32,
    codepoint: FtUInt,
}

/// Charmap lookup cache mirroring FreeType's `FTC_CMapCache`.
#[derive(Debug)]
struct FtcCMapCache {
    max_entries: usize,
    entries: HashMap<CMapCacheKey, FtUInt>,
    lru_order: VecDeque<CMapCacheKey>,
}

impl FtcCMapCache {
    fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            entries: HashMap::new(),
            lru_order: VecDeque::new(),
        }
    }

    fn lookup<L: FtFontLoader>(
        &mut self,
        manager: &mut FtcManager,
        face_table: &mut [VlcFaceId],
        loader: &mut L,
        face_id: VlcFaceIdHandle,
        charmap_index: i32,
        codepoint: FtUInt,
    ) -> FtUInt {
        let resolved_cmap = if charmap_index < 0 {
            if manager.lookup_face(face_id, face_table, loader).is_err() {
                return 0;
            }
            face_table
                .get(face_id.0)
                .map_or(0, |f| f.charmap_index.max(0))
        } else {
            charmap_index
        };

        let key = CMapCacheKey {
            face_id,
            charmap_index: resolved_cmap,
            codepoint,
        };

        if let Some(&glyph_idx) = self.entries.get(&key) {
            if let Some(pos) = self.lru_order.iter().position(|&k| k == key) {
                self.lru_order.remove(pos);
            }
            self.lru_order.push_front(key);
            return glyph_idx;
        }

        let Ok(face) = manager.lookup_face(face_id, face_table, loader) else {
            return 0;
        };
        let glyph_idx = loader.lookup_charmap(face, resolved_cmap, codepoint);

        if self.entries.len() >= self.max_entries {
            if let Some(evicted) = self.lru_order.pop_back() {
                self.entries.remove(&evicted);
            }
        }
        self.entries.insert(key, glyph_idx);
        self.lru_order.push_front(key);
        glyph_idx
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.lru_order.clear();
    }
}

/// Bounded LRU cache for derived outlined glyphs (`vlc_lru` with `max = 128`).
#[derive(Debug)]
struct CustomGlyphLru {
    max: usize,
    entries: HashMap<String, Arc<FtGlyph>>,
    order: VecDeque<String>,
}

impl CustomGlyphLru {
    fn new(max: usize) -> Self {
        Self {
            max: max.max(1),
            entries: HashMap::with_capacity(max.max(1)),
            order: VecDeque::with_capacity(max.max(1)),
        }
    }

    fn get(&mut self, key: &str) -> Option<VlcFtcacheCustomGlyphRef> {
        let entry = self.entries.get(key)?.clone();
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_front(key.to_owned());
        Some(VlcFtcacheCustomGlyphRef { glyph: entry })
    }

    fn insert(&mut self, key: String, glyph: FtGlyph) -> VlcFtcacheCustomGlyphRef {
        let shared = Arc::new(glyph);
        if self.entries.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
            self.entries.insert(key.clone(), Arc::clone(&shared));
            self.order.push_front(key);
        } else {
            self.entries.insert(key.clone(), Arc::clone(&shared));
            self.order.push_front(key);
            // Match `vlc_lru_Insert`: evict oldest when entry count reaches `max`.
            if self.entries.len() >= self.max {
                if let Some(evicted_key) = self.order.pop_back() {
                    self.entries.remove(&evicted_key);
                }
            }
        }
        VlcFtcacheCustomGlyphRef { glyph: shared }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

/// Selects the Unicode charmap on `face` and records `charmap_index` on `faceid`
/// (`vlc_ftcache_SetCharmap`).
fn vlc_ftcache_set_charmap<L: FtFontLoader>(
    faceid: &mut VlcFaceId,
    face: &mut FtFace,
    loader: &mut L,
) -> VlcResult<()> {
    loader.select_charmap(face, FT_ENCODING_UNICODE)?;
    faceid.charmap_index = if face.active_charmap.is_some() {
        face.charmap_index.max(0)
    } else {
        0
    };
    Ok(())
}

/// Callback invoked by `FtcManager` on face cache miss (`RequestFace`).
fn request_face<L: FtFontLoader>(
    face_id: VlcFaceIdHandle,
    face_table: &mut [VlcFaceId],
    loader: &mut L,
) -> VlcResult<FtFace> {
    let faceid = face_table
        .get_mut(face_id.0)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid face handle {}", face_id.0)))?;
    let mut face = loader.do_load_face(&faceid.filename, faceid.idx)?;
    vlc_ftcache_set_charmap(faceid, &mut face, loader)?;
    Ok(face)
}

/// FreeType2 font face, charmap, glyph, and outlined-glyph cache (`vlc_ftcache_t`).
#[derive(Debug)]
pub struct VlcFtCache<L: FtFontLoader> {
    loader: L,
    face_ids: HashMap<String, VlcFaceIdHandle>,
    face_entries: Vec<VlcFaceId>,
    scaler: FtcScalerRec,
    cachemanager: FtcManager,
    image_cache: FtcImageCache,
    charmap_cache: FtcCMapCache,
    glyphs_lrucache: CustomGlyphLru,
    style_flags: FtLong,
}

impl<L: FtFontLoader> VlcFtCache<L> {
    /// Creates a new `VlcFtCache` with `max_kb` kilobytes of FreeType cache budget
    /// (`vlc_ftcache_New`).
    pub fn new(loader: L, max_kb: u32) -> VlcResult<Self> {
        let max_bytes = (max_kb as usize).saturating_mul(1024);
        if max_bytes == 0 {
            return Err(VlcError::InvalidArg(
                "ftcache max_kb must be greater than 0".to_owned(),
            ));
        }

        let cachemanager = FtcManager::new(FTC_MAX_FACES, FTC_MAX_SIZES, max_bytes);
        let image_cache = FtcImageCache::new();
        let charmap_cache = FtcCMapCache::new(1024);
        let glyphs_lrucache = CustomGlyphLru::new(DEFAULT_CUSTOM_GLYPH_LRU_MAX);

        let mut scaler = FtcScalerRec::default();
        scaler.pixel = 1;
        scaler.x_res = 0;
        scaler.y_res = 0;

        Ok(Self {
            loader,
            face_ids: HashMap::with_capacity(DEFAULT_FACE_ID_MAP_CAPACITY),
            face_entries: Vec::with_capacity(DEFAULT_FACE_ID_MAP_CAPACITY),
            scaler,
            cachemanager,
            image_cache,
            charmap_cache,
            glyphs_lrucache,
            style_flags: 0,
        })
    }

    /// Destroys the cache and releases all cached entries (`vlc_ftcache_Delete`).
    pub fn delete(mut self) {
        self.clear_all();
    }

    fn clear_all(&mut self) {
        self.glyphs_lrucache.clear();
        self.image_cache.clear();
        self.charmap_cache.clear();
        self.cachemanager.sizes.clear();
        self.cachemanager.faces.clear();
        self.face_ids.clear();
        self.face_entries.clear();
    }

    /// Borrows the underlying font loader.
    pub fn loader(&self) -> &L {
        &self.loader
    }

    /// Mutably borrows the underlying font loader.
    pub fn loader_mut(&mut self) -> &mut L {
        &mut self.loader
    }

    /// Returns the `VlcFaceId` record for a handle, if valid.
    pub fn face_id_info(&self, handle: VlcFaceIdHandle) -> Option<&VlcFaceId> {
        self.face_entries.get(handle.0)
    }

    /// Returns the current scaler configuration.
    pub fn scaler(&self) -> &FtcScalerRec {
        &self.scaler
    }

    /// Returns the active face's `style_flags`.
    pub fn style_flags(&self) -> FtLong {
        self.style_flags
    }

    /// Looks up or inserts a face ID for `(fontfile, idx)` (`vlc_ftcache_GetFaceID`).
    pub fn get_face_id(&mut self, fontfile: &str, idx: i32) -> VlcFaceIdHandle {
        let key = format!("{fontfile}#{idx}");
        if let Some(&existing) = self.face_ids.get(&key) {
            return existing;
        }
        let handle = VlcFaceIdHandle(self.face_entries.len());
        self.face_entries.push(VlcFaceId::new(fontfile, idx as u32));
        self.face_ids.insert(key, handle);
        handle
    }

    /// Returns the currently active face ID handle and pixel metrics
    /// (`vlc_ftcache_GetActiveFaceInfo`).
    pub fn get_active_face_info(
        &self,
        metrics: Option<&mut VlcFtcacheMetrics>,
    ) -> Option<VlcFaceIdHandle> {
        if let Some(m) = metrics {
            m.width_px = self.scaler.width;
            m.height_px = self.scaler.height;
        }
        self.scaler.face_id
    }

    /// Loads a face at the specified pixel `metrics` (`vlc_ftcache_LoadFaceByID`).
    ///
    /// On failure, resets the active scaler `face_id`, `width`, and `height`.
    pub fn load_face_by_id(
        &mut self,
        face_id: VlcFaceIdHandle,
        metrics: &VlcFtcacheMetrics,
    ) -> VlcResult<&FtFace> {
        self.scaler.face_id = Some(face_id);
        self.scaler.width = metrics.width_px;
        self.scaler.height = metrics.height_px;

        match self
            .cachemanager
            .lookup_size(&self.scaler, &mut self.face_entries, &mut self.loader)
        {
            Ok(size) => {
                self.style_flags = size.face.style_flags;
                Ok(&size.face)
            }
            Err(err) => {
                self.scaler.face_id = None;
                self.scaler.width = 0;
                self.scaler.height = 0;
                Err(err)
            }
        }
    }

    /// Loads a face without setting a pixel size (`vlc_ftcache_LoadFaceByIDNoSize`).
    pub fn load_face_by_id_no_size(&mut self, face_id: VlcFaceIdHandle) -> VlcResult<()> {
        let face = self.cachemanager.lookup_face(
            face_id,
            &mut self.face_entries,
            &mut self.loader,
        )?;
        self.style_flags = face.style_flags;
        self.scaler.face_id = Some(face_id);
        self.scaler.width = 0;
        self.scaler.height = 0;
        Ok(())
    }

    /// Looks up a Unicode `codepoint` in the cached charmap (`vlc_ftcache_LookupCMapIndex`).
    pub fn lookup_cmap_index(&mut self, face_id: VlcFaceIdHandle, codepoint: FtUInt) -> FtUInt {
        let Some(cmap_idx) = self.face_entries.get(face_id.0).map(|f| f.charmap_index) else {
            return 0;
        };
        self.charmap_cache.lookup(
            &mut self.cachemanager,
            &mut self.face_entries,
            &mut self.loader,
            face_id,
            cmap_idx,
            codepoint,
        )
    }

    /// Looks up and returns a cached glyph for the current active face and scaler
    /// (`vlc_ftcache_GetGlyphForCurrentFace`).
    pub fn get_glyph_for_current_face(
        &mut self,
        index: FtUInt,
        glyph: &mut VlcFtcacheGlyph,
        styleflags: Option<&mut FtLong>,
    ) -> VlcResult<()> {
        let (loaded, node_id) = self.image_cache.lookup_scaler(
            &mut self.cachemanager,
            &mut self.face_entries,
            &mut self.loader,
            &self.scaler,
            FT_LOAD_NO_BITMAP | FT_LOAD_DEFAULT,
            index,
        )?;
        glyph.p_glyph = Some(loaded);
        glyph.node_ref = Some(node_id);
        if let Some(flags) = styleflags {
            *flags = self.style_flags;
        }
        Ok(())
    }

    /// Releases a [`VlcFtcacheGlyph`] handle (`vlc_ftcache_Glyph_Release`).
    pub fn glyph_release(&mut self, g: &mut VlcFtcacheGlyph) {
        if let Some(node_id) = g.node_ref.take() {
            self.image_cache
                .node_unref(node_id, self.cachemanager.max_bytes);
            g.p_glyph = None;
        } else if g.p_glyph.take().is_some() {
            // Uncached glyph ownership dropped.
        }
    }

    /// Initializes a [`VlcFtcacheGlyph`] (`vlc_ftcache_Glyph_Init`).
    pub fn glyph_init(g: &mut VlcFtcacheGlyph) {
        g.init();
    }

    /// Initializes a [`VlcFtcacheCustomGlyph`] (`vlc_ftcache_Custom_Glyph_Init`).
    pub fn custom_glyph_init(g: &mut VlcFtcacheCustomGlyph) {
        g.init();
    }

    /// Releases a [`VlcFtcacheCustomGlyph`] (`vlc_ftcache_Custom_Glyph_Release`).
    pub fn custom_glyph_release(g: &mut VlcFtcacheCustomGlyph) {
        g.release();
    }

    /// Returns an outlined glyph from the 128-entry custom-glyph LRU cache, or creates it
    /// via `create_outline` and caches it (`vlc_ftcache_GetOutlinedGlyph`).
    pub fn get_outlined_glyph<F>(
        &mut self,
        face_id: VlcFaceIdHandle,
        index: FtUInt,
        metrics: &VlcFtcacheMetrics,
        style: FtLong,
        radius: i32,
        source_glyph: &FtGlyph,
        create_outline: F,
    ) -> VlcResult<VlcFtcacheCustomGlyphRef>
    where
        F: FnOnce(&FtGlyph) -> VlcResult<FtGlyph>,
    {
        let faceid = self
            .face_entries
            .get(face_id.0)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid face handle {}", face_id.0)))?;

        let key = format!(
            "{}#{}#{}#{},{},{},{:x},{}",
            faceid.filename,
            faceid.idx,
            faceid.charmap_index,
            index,
            metrics.width_px,
            metrics.height_px,
            style as u64,
            radius
        );

        if let Some(hit) = self.glyphs_lrucache.get(&key) {
            return Ok(hit);
        }

        let outlined = create_outline(source_glyph)?;
        Ok(self.glyphs_lrucache.insert(key, outlined))
    }

    /// Returns the number of cached image nodes currently held in `FTC_ImageCache`.
    pub fn cached_image_count(&self) -> usize {
        self.image_cache.cached_count()
    }

    /// Returns the reference count of a specific `FTC_ImageCache` node.
    pub fn image_node_refcount(&self, node_id: FtcNodeId) -> usize {
        self.image_cache.node_refcount(node_id)
    }

    /// Returns the number of custom outlined glyphs currently retained in the LRU cache.
    pub fn custom_glyph_cache_len(&self) -> usize {
        self.glyphs_lrucache.len()
    }
}

impl<L: FtFontLoader> Drop for VlcFtCache<L> {
    fn drop(&mut self) {
        self.clear_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_loader() -> MemoryFontLoader {
        let mut loader = MemoryFontLoader::new();

        let mut regular = MemoryFontFace::new("DejaVu Sans", 0, 1024);
        regular.map_codepoint('A' as u32, 36);
        regular.map_codepoint('B' as u32, 37);
        loader.insert_font("DejaVuSans.ttf", 0, regular);

        let mut bold = MemoryFontFace::new("DejaVu Sans", FT_STYLE_FLAG_BOLD, 1024);
        bold.map_codepoint('A' as u32, 136);
        loader.insert_font("DejaVuSans.ttf", 1, bold);

        let mut no_cmap = MemoryFontFace::new("SymbolOnly", 0, 16);
        no_cmap.supports_unicode = false;
        loader.insert_font("Broken.ttf", 0, no_cmap);

        loader
    }

    #[test]
    fn test_face_id_dedup_and_active_info() {
        let mut cache = VlcFtCache::new(sample_loader(), 64).expect("cache creation");
        assert_eq!(cache.scaler().pixel, 1);

        let h0_a = cache.get_face_id("DejaVuSans.ttf", 0);
        let h0_b = cache.get_face_id("DejaVuSans.ttf", 0);
        let h1 = cache.get_face_id("DejaVuSans.ttf", 1);
        assert_eq!(h0_a, h0_b);
        assert_ne!(h0_a, h1);

        let mut metrics = VlcFtcacheMetrics::default();
        assert_eq!(cache.get_active_face_info(Some(&mut metrics)), None);
        assert_eq!(metrics, VlcFtcacheMetrics::new(0, 0));

        let req_metrics = VlcFtcacheMetrics::new(16, 24);
        let face = cache
            .load_face_by_id(h1, &req_metrics)
            .expect("load bold face");
        assert_eq!(face.style_flags, FT_STYLE_FLAG_BOLD);
        assert_eq!(cache.style_flags(), FT_STYLE_FLAG_BOLD);

        assert_eq!(cache.get_active_face_info(Some(&mut metrics)), Some(h1));
        assert_eq!(metrics, req_metrics);
        assert_eq!(cache.face_id_info(h1).unwrap().charmap_index, 0);
    }

    #[test]
    fn test_load_face_error_resets_scaler_and_no_size_mode() {
        let mut cache = VlcFtCache::new(sample_loader(), 64).expect("cache creation");
        let good = cache.get_face_id("DejaVuSans.ttf", 0);
        let missing = cache.get_face_id("Missing.ttf", 0);
        let broken = cache.get_face_id("Broken.ttf", 0);

        cache
            .load_face_by_id(good, &VlcFtcacheMetrics::new(12, 18))
            .expect("valid face loads");
        assert!(cache.load_face_by_id(missing, &VlcFtcacheMetrics::new(20, 20)).is_err());

        let mut metrics = VlcFtcacheMetrics::new(99, 99);
        assert_eq!(cache.get_active_face_info(Some(&mut metrics)), None);
        assert_eq!(metrics, VlcFtcacheMetrics::new(0, 0));

        // Face without Unicode charmap must fail SetCharmap and reset scaler.
        assert!(cache.load_face_by_id(broken, &VlcFtcacheMetrics::new(10, 10)).is_err());
        assert_eq!(cache.get_active_face_info(Some(&mut metrics)), None);
        assert_eq!(metrics, VlcFtcacheMetrics::new(0, 0));

        // LoadFaceByIDNoSize sets active face with zero width/height.
        cache
            .load_face_by_id_no_size(good)
            .expect("load face no size");
        assert_eq!(cache.get_active_face_info(Some(&mut metrics)), Some(good));
        assert_eq!(metrics, VlcFtcacheMetrics::new(0, 0));
    }

    #[test]
    fn test_cmap_and_glyph_cache_and_release() {
        let mut cache = VlcFtCache::new(sample_loader(), 64).expect("cache creation");
        let face_id = cache.get_face_id("DejaVuSans.ttf", 0);
        cache
            .load_face_by_id(face_id, &VlcFtcacheMetrics::new(16, 16))
            .expect("load face");

        let idx_a1 = cache.lookup_cmap_index(face_id, 'A' as u32);
        let idx_a2 = cache.lookup_cmap_index(face_id, 'A' as u32);
        assert_eq!(idx_a1, 36);
        assert_eq!(idx_a2, 36);
        assert_eq!(cache.loader().lookup_charmap_calls, 1);

        let mut g1 = VlcFtcacheGlyph::default();
        let mut g2 = VlcFtcacheGlyph::default();
        let mut flags = 0;

        cache
            .get_glyph_for_current_face(idx_a1, &mut g1, Some(&mut flags))
            .expect("first glyph lookup");
        cache
            .get_glyph_for_current_face(idx_a1, &mut g2, None)
            .expect("cached glyph lookup");

        assert_eq!(cache.loader().load_glyph_calls, 1);
        assert_eq!(flags, 0);
        assert_eq!(
            g1.p_glyph.as_ref().unwrap().load_flags,
            FT_LOAD_NO_BITMAP | FT_LOAD_DEFAULT
        );
        let node_id = g1.node_ref.expect("cached node ref");
        assert_eq!(cache.image_node_refcount(node_id), 3);

        cache.glyph_release(&mut g1);
        assert!(g1.p_glyph.is_none() && g1.node_ref.is_none());
        assert_eq!(cache.image_node_refcount(node_id), 2);

        cache.glyph_release(&mut g2);
        assert_eq!(cache.image_node_refcount(node_id), 1);
        assert_eq!(cache.cached_image_count(), 1);
    }

    #[test]
    fn test_outlined_glyph_lru_and_refcounting() {
        let mut cache = VlcFtCache::new(sample_loader(), 64).expect("cache creation");
        let face_id = cache.get_face_id("DejaVuSans.ttf", 0);
        let metrics = VlcFtcacheMetrics::new(24, 24);
        cache.load_face_by_id(face_id, &metrics).expect("load face");

        let source = FtGlyph {
            glyph_index: 36,
            width_px: 24,
            height_px: 24,
            is_outline: true,
            ..FtGlyph::default()
        };

        let mut build_calls = 0usize;
        let ref1 = cache
            .get_outlined_glyph(face_id, 36, &metrics, FT_STYLE_FLAG_BOLD, 2, &source, |src| {
                build_calls += 1;
                let mut out = src.clone();
                out.bitmap_bytes = vec![1, 2, 3, 4];
                Ok(out)
            })
            .expect("outline creation");
        assert_eq!(build_calls, 1);
        assert_eq!(ref1.refcount(), 2);

        let ref2 = cache
            .get_outlined_glyph(face_id, 36, &metrics, FT_STYLE_FLAG_BOLD, 2, &source, |_| {
                build_calls += 1;
                Ok(FtGlyph::default())
            })
            .expect("outline cache hit");
        assert_eq!(build_calls, 1);
        assert_eq!(ref1.refcount(), 3);
        assert_eq!(ref2.glyph().bitmap_bytes, vec![1, 2, 3, 4]);

        let mut handle = VlcFtcacheCustomGlyph {
            p_glyph: Some(ref1.glyph().clone()),
            glyph_ref: Some(ref1),
        };
        VlcFtCache::<MemoryFontLoader>::custom_glyph_release(&mut handle);
        assert!(handle.p_glyph.is_none() && handle.glyph_ref.is_none());
        assert_eq!(ref2.refcount(), 2);

        drop(ref2);
        assert_eq!(cache.custom_glyph_cache_len(), 1);

        // Failing create_outline callback must not insert into LRU.
        let err = cache.get_outlined_glyph(face_id, 99, &metrics, 0, 1, &source, |_| {
            Err(VlcError::Generic("outline failed".to_owned()))
        });
        assert!(err.is_err());
        assert_eq!(cache.custom_glyph_cache_len(), 1);
    }

    #[test]
    fn test_outlined_glyph_lru_eviction_at_capacity() {
        let mut cache = VlcFtCache::new(sample_loader(), 64).expect("cache creation");
        let face_id = cache.get_face_id("DejaVuSans.ttf", 0);
        let metrics = VlcFtcacheMetrics::new(16, 16);
        cache.load_face_by_id(face_id, &metrics).expect("load face");

        let source = FtGlyph::default();
        let first_ref = cache
            .get_outlined_glyph(face_id, 0, &metrics, 0, 1, &source, |_| {
                Ok(FtGlyph {
                    glyph_index: 0,
                    ..FtGlyph::default()
                })
            })
            .expect("first outlined glyph");
        assert_eq!(first_ref.refcount(), 2);

        for i in 1..DEFAULT_CUSTOM_GLYPH_LRU_MAX as FtUInt {
            let _ = cache
                .get_outlined_glyph(face_id, i, &metrics, 0, 1, &source, |s| Ok(s.clone()))
                .expect("insert outlined glyph");
        }

        // At DEFAULT_CUSTOM_GLYPH_LRU_MAX insertions, the oldest entry is evicted from LRU,
        // leaving `first_ref` alive solely via the caller's strong reference.
        assert_eq!(cache.custom_glyph_cache_len(), DEFAULT_CUSTOM_GLYPH_LRU_MAX - 1);
        assert_eq!(first_ref.refcount(), 1);
    }
}
