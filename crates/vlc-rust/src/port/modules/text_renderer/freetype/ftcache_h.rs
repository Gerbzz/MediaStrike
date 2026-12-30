//! Pure-Rust port of `videolan/vlc` header `modules/text_renderer/freetype/ftcache.h`
//! (Font Face and glyph cache for FreeType2).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/text_renderer/freetype/ftcache.h`
//! - Copyright (C) 2020 - VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic failure status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Sentinel charmap index prior to Unicode charmap selection (`(unsigned int)-1`).
pub const CHARMAP_INDEX_INVALID: u32 = u32::MAX;

/// Default maximum cached faces in `FTC_Manager` (`ftcache.c`: `4`).
pub const FTC_MAX_FACES: usize = 4;

/// Default maximum cached sizes in `FTC_Manager` (`ftcache.c`: `8`).
pub const FTC_MAX_SIZES: usize = 8;

/// Default capacity of the custom/outlined glyph LRU cache (`ftcache.c`: `128`).
pub const CUSTOM_GLYPH_LRU_CAPACITY: usize = 128;

/// FreeType unsigned integer (`FT_UInt`).
pub type FtUInt = u32;
#[allow(non_camel_case_types)]
pub type FT_UInt = FtUInt;

/// FreeType signed long (`FT_Long`).
pub type FtLong = i64;
#[allow(non_camel_case_types)]
pub type FT_Long = FtLong;

/// FreeType face style flag: italic (`FT_STYLE_FLAG_ITALIC`).
pub const FT_STYLE_FLAG_ITALIC: FtLong = 1 << 0;

/// FreeType face style flag: bold (`FT_STYLE_FLAG_BOLD`).
pub const FT_STYLE_FLAG_BOLD: FtLong = 1 << 1;

/// FreeType encoding tag (`FT_Encoding`), e.g. Unicode `'unic'`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FtEncoding {
    Unicode,
    Symbol,
    Custom(VlcFourcc),
}

impl FtEncoding {
    /// FourCC representation matching FreeType's `FT_ENC_TAG` (`'unic'`, `'symb'`).
    pub const fn fourcc(self) -> VlcFourcc {
        match self {
            Self::Unicode => VlcFourcc::from_bytes(*b"unic"),
            Self::Symbol => VlcFourcc::from_bytes(*b"symb"),
            Self::Custom(cc) => cc,
        }
    }
}

/// Glyph storage format (`FT_Glyph_Format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FtGlyphFormat {
    #[default]
    None,
    Bitmap,
    Outline,
}

/// Pure-Rust representation of a FreeType glyph (`FT_Glyph`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtGlyph {
    pub glyph_index: FtUInt,
    pub format: FtGlyphFormat,
    pub width_px: i32,
    pub height_px: i32,
    pub advance_x: i64,
    pub advance_y: i64,
    pub left: i32,
    pub top: i32,
    pub pitch: i32,
    pub data: Vec<u8>,
}

impl FtGlyph {
    /// Creates a new glyph with the given index and format.
    pub fn new(glyph_index: FtUInt, format: FtGlyphFormat) -> Self {
        Self {
            glyph_index,
            format,
            ..Self::default()
        }
    }

    /// Estimated memory footprint in bytes for cache budget accounting.
    pub fn approx_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.data.len()
    }
}

/// Optional shared handle corresponding to C `FT_Glyph` pointers.
#[allow(non_camel_case_types)]
pub type FT_Glyph = Option<Arc<FtGlyph>>;

/// Character map table within an [`FtFace`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtCharmap {
    pub encoding: FtEncoding,
    pub index: u32,
    pub codepoints: HashMap<FtUInt, FtUInt>,
}

impl FtCharmap {
    /// Creates a new character map for the given encoding and index.
    pub fn new(encoding: FtEncoding, index: u32) -> Self {
        Self {
            encoding,
            index,
            codepoints: HashMap::new(),
        }
    }

    /// Inserts a Unicode codepoint -> glyph index mapping.
    pub fn insert(&mut self, codepoint: FtUInt, glyph_index: FtUInt) {
        self.codepoints.insert(codepoint, glyph_index);
    }

    /// Looks up a glyph index by codepoint (`0` when unmapped).
    pub fn lookup(&self, codepoint: FtUInt) -> FtUInt {
        self.codepoints.get(&codepoint).copied().unwrap_or(0)
    }
}

/// Pure-Rust representation of a loaded FreeType font face (`FT_Face`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtFace {
    pub family_name: String,
    pub style_name: String,
    pub style_flags: FtLong,
    pub charmaps: Vec<FtCharmap>,
    pub active_charmap: Option<usize>,
    pub glyphs: HashMap<FtUInt, FtGlyph>,
}

impl FtFace {
    /// Creates a new font face with family/style metadata and style flags.
    pub fn new(
        family_name: impl Into<String>,
        style_name: impl Into<String>,
        style_flags: FtLong,
    ) -> Self {
        Self {
            family_name: family_name.into(),
            style_name: style_name.into(),
            style_flags,
            charmaps: Vec::new(),
            active_charmap: None,
            glyphs: HashMap::new(),
        }
    }

    /// Selects the first charmap matching `encoding` (`FT_Select_Charmap`).
    pub fn select_charmap(&mut self, encoding: FtEncoding) -> i32 {
        if let Some((pos, _)) = self
            .charmaps
            .iter()
            .enumerate()
            .find(|(_, cm)| cm.encoding == encoding)
        {
            self.active_charmap = Some(pos);
            VLC_SUCCESS
        } else {
            VLC_EGENERIC
        }
    }

    /// Returns the active charmap index (`FT_Get_Charmap_Index`), or `0` if none.
    pub fn active_charmap_index(&self) -> u32 {
        self.active_charmap
            .and_then(|pos| self.charmaps.get(pos))
            .map(|cm| cm.index)
            .unwrap_or(0)
    }

    /// Looks up a glyph index in the specified charmap (or active charmap).
    pub fn lookup_charmap(&self, charmap_index: u32, codepoint: FtUInt) -> FtUInt {
        if let Some(cm) = self.charmaps.iter().find(|cm| cm.index == charmap_index) {
            return cm.lookup(codepoint);
        }
        self.active_charmap
            .and_then(|pos| self.charmaps.get(pos))
            .map(|cm| cm.lookup(codepoint))
            .unwrap_or(0)
    }

    /// Resolves and scales a glyph for the requested pixel metrics.
    pub fn load_glyph(&self, glyph_index: FtUInt, width_px: i32, height_px: i32) -> Option<FtGlyph> {
        let base = self.glyphs.get(&glyph_index)?;
        let mut scaled = base.clone();
        if width_px > 0 && scaled.width_px == 0 {
            scaled.width_px = width_px;
        }
        if height_px > 0 && scaled.height_px == 0 {
            scaled.height_px = height_px;
        }
        Some(scaled)
    }
}

/// Type alias mirroring `FT_Face` when borrowed from the cache.
#[allow(non_camel_case_types)]
pub type FT_Face<'a> = Option<&'a FtFace>;

/// Callback type used by [`FtLibrary`] to load faces on cache miss.
pub type FaceLoaderFn = Arc<dyn Fn(&str, u32) -> Option<FtFace> + Send + Sync>;

/// Pure-Rust representation of `FT_Library`.
#[derive(Clone, Default)]
pub struct FtLibrary {
    registered_faces: HashMap<String, FtFace>,
    loader: Option<FaceLoaderFn>,
}

impl fmt::Debug for FtLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FtLibrary")
            .field("registered_faces_count", &self.registered_faces.len())
            .field("has_loader", &self.loader.is_some())
            .finish()
    }
}

impl FtLibrary {
    /// Creates an empty FreeType library registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a custom face loader invoked on cache misses.
    pub fn with_loader(mut self, loader: FaceLoaderFn) -> Self {
        self.loader = Some(loader);
        self
    }

    /// Registers an in-memory [`FtFace`] for `(filename, idx)`.
    pub fn register_face(&mut self, filename: &str, idx: u32, face: FtFace) {
        self.registered_faces
            .insert(face_storage_key(filename, idx), face);
    }

    /// Loads a face for `(filename, idx)` from registered faces or the loader callback.
    pub fn load_face(&self, filename: &str, idx: u32) -> Option<FtFace> {
        let key = face_storage_key(filename, idx);
        if let Some(face) = self.registered_faces.get(&key) {
            return Some(face.clone());
        }
        self.loader.as_ref().and_then(|cb| cb(filename, idx))
    }
}

/// Alias matching FreeType's `FT_Library`.
#[allow(non_camel_case_types)]
pub type FT_Library = FtLibrary;

/// Lightweight parent VLC object metadata (`vlc_object_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    pub object_name: String,
}

impl VlcObject {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
        }
    }
}

#[allow(non_camel_case_types)]
pub type vlc_object_t = VlcObject;

/// Font face identifier (`vlc_face_id_t`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcFaceId {
    pub psz_filename: String,
    pub idx: u32,
    pub charmap_index: u32,
}

impl VlcFaceId {
    /// Creates a new face ID with an uninitialized charmap index.
    pub fn new(filename: impl Into<String>, idx: u32) -> Self {
        Self {
            psz_filename: filename.into(),
            idx,
            charmap_index: CHARMAP_INDEX_INVALID,
        }
    }

    /// Returns the canonical dictionary lookup key (`"<filename>#<idx>"`).
    pub fn cache_key(&self) -> String {
        face_storage_key(&self.psz_filename, self.idx)
    }
}

#[allow(non_camel_case_types)]
pub type vlc_face_id_t = VlcFaceId;

/// Pixel size metrics for face loading and outlined glyph caching (`vlc_ftcache_metrics_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Hash)]
pub struct VlcFtCacheMetrics {
    pub width_px: i32,
    pub height_px: i32,
}

impl VlcFtCacheMetrics {
    pub const fn new(width_px: i32, height_px: i32) -> Self {
        Self {
            width_px,
            height_px,
        }
    }
}

#[allow(non_camel_case_types)]
pub type vlc_ftcache_metrics_t = VlcFtCacheMetrics;

/// Cache node handle (`FTC_Node`) tracking a glyph entry in the image cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtcNode {
    pub key: GlyphCacheKey,
    pub generation: u64,
    pub refcount_token: Arc<()>,
}

#[allow(non_camel_case_types)]
pub type FTC_Node = Option<FtcNode>;

/// Glyph managed by the cache (`vlc_ftcache_glyph_t`).
///
/// Always initialize via [`VlcFtCacheGlyph::init`] / [`vlc_ftcache_Glyph_Init`]
/// and release via [`VlcFtCache::glyph_release`] / [`vlc_ftcache_Glyph_Release`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcFtCacheGlyph {
    pub p_glyph: Option<Arc<FtGlyph>>,
    pub cache_ref: Option<FtcNode>,
}

impl VlcFtCacheGlyph {
    /// Initializes/resets a glyph handle (`vlc_ftcache_Glyph_Init`).
    pub fn init(&mut self) {
        self.p_glyph = None;
        self.cache_ref = None;
    }

    /// Returns `true` if a glyph is currently held.
    pub fn has_glyph(&self) -> bool {
        self.p_glyph.is_some()
    }
}

#[allow(non_camel_case_types)]
pub type vlc_ftcache_glyph_t = VlcFtCacheGlyph;

/// Reference-counted custom/outlined glyph cache handle (`vlc_ftcache_custom_glyph_ref_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcFtCacheCustomGlyphRef {
    pub key: String,
    pub glyph: Arc<FtGlyph>,
}

impl VlcFtCacheCustomGlyphRef {
    /// Returns the current strong reference count (including the LRU cache entry).
    pub fn refcount(&self) -> usize {
        Arc::strong_count(&self.glyph)
    }
}

#[allow(non_camel_case_types)]
pub type vlc_ftcache_custom_glyph_ref_t = Option<VlcFtCacheCustomGlyphRef>;

/// Custom modified glyph returned by the outlined glyph cache (`vlc_ftcache_custom_glyph_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcFtCacheCustomGlyph {
    pub p_glyph: Option<Arc<FtGlyph>>,
    pub cache_ref: Option<VlcFtCacheCustomGlyphRef>,
}

impl VlcFtCacheCustomGlyph {
    /// Initializes/resets a custom glyph handle (`vlc_ftcache_Custom_Glyph_Init`).
    pub fn init(&mut self) {
        self.p_glyph = None;
        self.cache_ref = None;
    }

    /// Releases the custom glyph reference (`vlc_ftcache_Custom_Glyph_Release`).
    pub fn release(&mut self) {
        self.init();
    }
}

#[allow(non_camel_case_types)]
pub type vlc_ftcache_custom_glyph_t = VlcFtCacheCustomGlyph;

/// Key for an image-cache glyph entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GlyphCacheKey {
    pub face_key: String,
    pub width_px: i32,
    pub height_px: i32,
    pub glyph_index: FtUInt,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SizeCacheKey {
    face_key: String,
    width_px: i32,
    height_px: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CMapCacheKey {
    face_key: String,
    charmap_index: u32,
    codepoint: FtUInt,
}

#[derive(Debug, Clone)]
struct CachedImageEntry {
    glyph: Arc<FtGlyph>,
    bytes: usize,
    generation: u64,
    token: Arc<()>,
}

/// Self-contained safe-Rust LRU cache with explicit capacity.
#[derive(Debug, Clone)]
struct LruMap<K, V> {
    capacity: usize,
    entries: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K, V> LruMap<K, V>
where
    K: Eq + std::hash::Hash + Clone,
{
    fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn touch(&mut self, key: &K) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
    }

    fn get(&mut self, key: &K) -> Option<&V> {
        if self.entries.contains_key(key) {
            self.touch(key);
            self.entries.get(key)
        } else {
            None
        }
    }

    fn insert(&mut self, key: K, value: V) {
        if self.capacity == 0 {
            return;
        }
        if self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), value);
            self.touch(&key);
            return;
        }
        while self.entries.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, value);
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Debug, Clone, Default)]
struct FtcScaler {
    face_id: Option<VlcFaceId>,
    width_px: i32,
    height_px: i32,
    pixel: bool,
    x_res: u32,
    y_res: u32,
}

/// Font face and glyph cache (`vlc_ftcache_t`).
pub struct VlcFtCache {
    obj: Option<VlcObject>,
    library: FtLibrary,
    max_bytes: usize,
    face_ids: HashMap<String, VlcFaceId>,
    scaler: FtcScaler,
    face_cache: LruMap<String, FtFace>,
    size_cache: LruMap<SizeCacheKey, ()>,
    charmap_cache: HashMap<CMapCacheKey, FtUInt>,
    image_cache: HashMap<GlyphCacheKey, CachedImageEntry>,
    image_lru_order: VecDeque<GlyphCacheKey>,
    image_bytes: usize,
    next_generation: u64,
    glyphs_lrucache: LruMap<String, VlcFtCacheCustomGlyphRef>,
    style_flags: FtLong,
}

impl fmt::Debug for VlcFtCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcFtCache")
            .field("obj", &self.obj)
            .field("max_bytes", &self.max_bytes)
            .field("face_ids_count", &self.face_ids.len())
            .field("cached_faces", &self.face_cache.len())
            .field("cached_glyphs", &self.image_cache.len())
            .field("cached_custom_glyphs", &self.glyphs_lrucache.len())
            .field("style_flags", &self.style_flags)
            .finish()
    }
}

#[allow(non_camel_case_types)]
pub type vlc_ftcache_t = VlcFtCache;

fn face_storage_key(filename: &str, idx: u32) -> String {
    format!("{filename}#{idx}")
}

fn custom_glyph_key(
    faceid: &VlcFaceId,
    index: FtUInt,
    metrics: &VlcFtCacheMetrics,
    style: FtLong,
    radius: i32,
) -> String {
    format!(
        "{}#{}#{}#{},{},{},{:x},{}",
        faceid.psz_filename,
        faceid.idx,
        faceid.charmap_index,
        index,
        metrics.width_px,
        metrics.height_px,
        style,
        radius
    )
}

impl VlcFtCache {
    /// Creates a new font face and glyph cache (`vlc_ftcache_New`).
    ///
    /// `max_kb` specifies the memory budget (in KiB) for the glyph cache (`maxkb << 10`).
    pub fn new(obj: Option<VlcObject>, library: FtLibrary, max_kb: u32) -> VlcResult<Self> {
        let max_bytes = (max_kb as usize)
            .checked_shl(10)
            .ok_or_else(|| VlcError::InvalidArg("max_kb overflows cache byte budget".into()))?;
        Ok(Self {
            obj,
            library,
            max_bytes,
            face_ids: HashMap::new(),
            scaler: FtcScaler {
                face_id: None,
                width_px: 0,
                height_px: 0,
                pixel: true,
                x_res: 0,
                y_res: 0,
            },
            face_cache: LruMap::new(FTC_MAX_FACES),
            size_cache: LruMap::new(FTC_MAX_SIZES),
            charmap_cache: HashMap::new(),
            image_cache: HashMap::new(),
            image_lru_order: VecDeque::new(),
            image_bytes: 0,
            next_generation: 1,
            glyphs_lrucache: LruMap::new(CUSTOM_GLYPH_LRU_CAPACITY),
            style_flags: 0,
        })
    }

    /// Consumes and releases the cache (`vlc_ftcache_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Returns the optional parent VLC object attached to this cache.
    pub fn object(&self) -> Option<&VlcObject> {
        self.obj.as_ref()
    }

    /// Returns the configured byte budget for cached glyphs.
    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Returns the current style flags of the active face.
    pub fn style_flags(&self) -> FtLong {
        self.style_flags
    }

    /// Returns a mutable reference to the underlying [`FtLibrary`].
    pub fn library_mut(&mut self) -> &mut FtLibrary {
        &mut self.library
    }

    /// Returns whether the scaler operates in pixel mode and its `(x_res, y_res)` DPI.
    pub fn scaler_params(&self) -> (bool, u32, u32) {
        (self.scaler.pixel, self.scaler.x_res, self.scaler.y_res)
    }

    /// Looks up or creates a [`VlcFaceId`] for `(fontfile, idx)` (`vlc_ftcache_GetFaceID`).
    pub fn get_face_id(&mut self, fontfile: &str, idx: i32) -> Option<VlcFaceId> {
        let idx_u32 = idx as u32;
        let key = face_storage_key(fontfile, idx_u32);
        if let Some(existing) = self.face_ids.get(&key) {
            return Some(existing.clone());
        }
        let face_id = VlcFaceId::new(fontfile, idx_u32);
        self.face_ids.insert(key, face_id.clone());
        Some(face_id)
    }

    /// Returns the currently active face ID and, if requested, its pixel metrics
    /// (`vlc_ftcache_GetActiveFaceInfo`).
    pub fn get_active_face_info(
        &self,
        metrics: Option<&mut VlcFtCacheMetrics>,
    ) -> Option<&VlcFaceId> {
        if let Some(m) = metrics {
            m.width_px = self.scaler.width_px;
            m.height_px = self.scaler.height_px;
        }
        self.scaler.face_id.as_ref()
    }

    /// Ensures the face identified by `faceid` is present in `face_cache` and has a
    /// Unicode charmap selected (`RequestFace` + `vlc_ftcache_SetCharmap`).
    fn ensure_face_loaded(&mut self, faceid: &mut VlcFaceId) -> Result<String, i32> {
        let key = faceid.cache_key();
        if let Some(existing_face) = self.face_cache.get(&key) {
            if faceid.charmap_index == CHARMAP_INDEX_INVALID {
                let cm_idx = existing_face.active_charmap_index();
                faceid.charmap_index = cm_idx;
                if let Some(stored) = self.face_ids.get_mut(&key) {
                    stored.charmap_index = cm_idx;
                }
            }
            return Ok(key);
        }

        let mut face = self
            .library
            .load_face(&faceid.psz_filename, faceid.idx)
            .ok_or(VLC_EGENERIC)?;

        if face.select_charmap(FtEncoding::Unicode) != VLC_SUCCESS {
            return Err(VLC_EGENERIC);
        }

        let cm_idx = face.active_charmap_index();
        faceid.charmap_index = cm_idx;
        self.face_ids.insert(key.clone(), faceid.clone());
        self.face_cache.insert(key.clone(), face);
        Ok(key)
    }

    /// Loads and activates a face at the given pixel size (`vlc_ftcache_LoadFaceByID`).
    ///
    /// Warning: Do not store the returned `&FtFace`; faces are cache-managed and may
    /// be evicted when changing faces.
    pub fn load_face_by_id(
        &mut self,
        faceid: &mut VlcFaceId,
        metrics: &VlcFtCacheMetrics,
    ) -> Option<&FtFace> {
        self.scaler.width_px = metrics.width_px;
        self.scaler.height_px = metrics.height_px;

        let Ok(key) = self.ensure_face_loaded(faceid) else {
            self.scaler.face_id = None;
            self.scaler.width_px = 0;
            self.scaler.height_px = 0;
            return None;
        };

        self.scaler.face_id = Some(faceid.clone());
        self.size_cache.insert(
            SizeCacheKey {
                face_key: key.clone(),
                width_px: metrics.width_px,
                height_px: metrics.height_px,
            },
            (),
        );

        let face = self.face_cache.get(&key)?;
        self.style_flags = face.style_flags;
        Some(face)
    }

    /// Loads and activates a face without setting pixel size (`vlc_ftcache_LoadFaceByIDNoSize`).
    pub fn load_face_by_id_no_size(&mut self, faceid: &mut VlcFaceId) -> i32 {
        let Ok(key) = self.ensure_face_loaded(faceid) else {
            return VLC_EGENERIC;
        };
        let Some(face) = self.face_cache.get(&key) else {
            return VLC_EGENERIC;
        };
        self.style_flags = face.style_flags;
        self.scaler.face_id = Some(faceid.clone());
        self.scaler.width_px = 0;
        self.scaler.height_px = 0;
        VLC_SUCCESS
    }

    /// Looks up the glyph index for `codepoint` in `faceid`'s charmap (`vlc_ftcache_LookupCMapIndex`).
    pub fn lookup_cmap_index(&mut self, faceid: &mut VlcFaceId, codepoint: FtUInt) -> FtUInt {
        let Ok(face_key) = self.ensure_face_loaded(faceid) else {
            return 0;
        };
        let cmap_key = CMapCacheKey {
            face_key: face_key.clone(),
            charmap_index: faceid.charmap_index,
            codepoint,
        };
        if let Some(&glyph_idx) = self.charmap_cache.get(&cmap_key) {
            return glyph_idx;
        }
        let glyph_idx = self
            .face_cache
            .get(&face_key)
            .map(|face| face.lookup_charmap(faceid.charmap_index, codepoint))
            .unwrap_or(0);
        self.charmap_cache.insert(cmap_key, glyph_idx);
        glyph_idx
    }

    /// Looks up or loads a glyph for the currently active face (`vlc_ftcache_GetGlyphForCurrentFace`).
    ///
    /// Note: upstream `ftcache.h` names the index parameter `charmap_index`, while
    /// `ftcache.c` passes the glyph `index` to `FTC_ImageCache_LookupScaler`.
    pub fn get_glyph_for_current_face(
        &mut self,
        glyph_index: FtUInt,
        glyph: &mut VlcFtCacheGlyph,
        style_flags: Option<&mut FtLong>,
    ) -> i32 {
        let Some(active_face) = self.scaler.face_id.clone() else {
            return VLC_EGENERIC;
        };
        let face_key = active_face.cache_key();
        let cache_key = GlyphCacheKey {
            face_key: face_key.clone(),
            width_px: self.scaler.width_px,
            height_px: self.scaler.height_px,
            glyph_index,
        };

        if let Some(entry) = self.image_cache.get(&cache_key).cloned() {
            self.touch_image_key(&cache_key);
            glyph.p_glyph = Some(Arc::clone(&entry.glyph));
            glyph.cache_ref = Some(FtcNode {
                key: cache_key,
                generation: entry.generation,
                refcount_token: Arc::clone(&entry.token),
            });
            if let Some(out_flags) = style_flags {
                *out_flags = self.style_flags;
            }
            return VLC_SUCCESS;
        }

        let mut active_id = active_face;
        if self.ensure_face_loaded(&mut active_id).is_err() {
            return VLC_EGENERIC;
        }
        let Some(loaded_glyph) = self
            .face_cache
            .get(&face_key)
            .and_then(|face| face.load_glyph(glyph_index, self.scaler.width_px, self.scaler.height_px))
        else {
            return VLC_EGENERIC;
        };

        let entry_bytes = loaded_glyph.approx_bytes();
        let arc_glyph = Arc::new(loaded_glyph);
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1);
        let token = Arc::new(());

        self.insert_image_entry(
            cache_key.clone(),
            CachedImageEntry {
                glyph: Arc::clone(&arc_glyph),
                bytes: entry_bytes,
                generation,
                token: Arc::clone(&token),
            },
        );

        glyph.p_glyph = Some(arc_glyph);
        glyph.cache_ref = Some(FtcNode {
            key: cache_key,
            generation,
            refcount_token: token,
        });
        if let Some(out_flags) = style_flags {
            *out_flags = self.style_flags;
        }
        VLC_SUCCESS
    }

    fn touch_image_key(&mut self, key: &GlyphCacheKey) {
        if let Some(pos) = self.image_lru_order.iter().position(|k| k == key) {
            self.image_lru_order.remove(pos);
        }
        self.image_lru_order.push_back(key.clone());
    }

    fn insert_image_entry(&mut self, key: GlyphCacheKey, entry: CachedImageEntry) {
        if self.max_bytes == 0 {
            return;
        }
        if let Some(old) = self.image_cache.remove(&key) {
            self.image_bytes = self.image_bytes.saturating_sub(old.bytes);
            if let Some(pos) = self.image_lru_order.iter().position(|k| k == &key) {
                self.image_lru_order.remove(pos);
            }
        }
        while self.image_bytes.saturating_add(entry.bytes) > self.max_bytes {
            let Some(oldest_key) = self.image_lru_order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.image_cache.remove(&oldest_key) {
                self.image_bytes = self.image_bytes.saturating_sub(evicted.bytes);
            }
        }
        self.image_bytes = self.image_bytes.saturating_add(entry.bytes);
        self.image_lru_order.push_back(key.clone());
        self.image_cache.insert(key, entry);
    }

    /// Releases a glyph previously obtained from the cache (`vlc_ftcache_Glyph_Release`).
    pub fn glyph_release(&mut self, glyph: &mut VlcFtCacheGlyph) {
        if let Some(node) = glyph.cache_ref.take() {
            let _ = node.refcount_token;
            glyph.p_glyph = None;
        } else if glyph.p_glyph.take().is_some() {
            // Uncached standalone glyph dropped cleanly.
        }
    }

    /// Retrieves or creates a refcounted outlined/custom glyph (`vlc_ftcache_GetOutlinedGlyph`).
    #[allow(clippy::too_many_arguments)]
    pub fn get_outlined_glyph<F>(
        &mut self,
        faceid: &VlcFaceId,
        index: FtUInt,
        metrics: &VlcFtCacheMetrics,
        style: FtLong,
        radius: i32,
        source_glyph: &FtGlyph,
        mut create_outline: F,
        out_ref: &mut Option<VlcFtCacheCustomGlyphRef>,
    ) -> Option<Arc<FtGlyph>>
    where
        F: FnMut(&FtGlyph) -> Result<FtGlyph, i32>,
    {
        let key = custom_glyph_key(faceid, index, metrics, style, radius);
        if let Some(existing) = self.glyphs_lrucache.get(&key).cloned() {
            let glyph = Arc::clone(&existing.glyph);
            *out_ref = Some(existing);
            return Some(glyph);
        }

        match create_outline(source_glyph) {
            Ok(outlined) => {
                let arc_glyph = Arc::new(outlined);
                let cache_ref = VlcFtCacheCustomGlyphRef {
                    key: key.clone(),
                    glyph: Arc::clone(&arc_glyph),
                };
                self.glyphs_lrucache.insert(key, cache_ref.clone());
                *out_ref = Some(cache_ref);
                Some(arc_glyph)
            }
            Err(_) => {
                *out_ref = None;
                None
            }
        }
    }

    /// Returns the number of entries currently stored in the custom glyph LRU cache.
    pub fn custom_glyph_cache_len(&self) -> usize {
        self.glyphs_lrucache.len()
    }

    /// Returns the number of entries currently stored in the image glyph cache.
    pub fn image_cache_len(&self) -> usize {
        self.image_cache.len()
    }
}

/// C-compatible constructor (`vlc_ftcache_New`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_New(
    obj: Option<VlcObject>,
    library: FtLibrary,
    max_kb: u32,
) -> Option<Box<VlcFtCache>> {
    VlcFtCache::new(obj, library, max_kb).ok().map(Box::new)
}

/// C-compatible destructor (`vlc_ftcache_Delete`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_Delete(ftcache: Option<Box<VlcFtCache>>) {
    if let Some(cache) = ftcache {
        cache.delete();
    }
}

/// C-compatible glyph initializer (`vlc_ftcache_Glyph_Init`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_Glyph_Init(glyph: &mut VlcFtCacheGlyph) {
    glyph.init();
}

/// C-compatible glyph release (`vlc_ftcache_Glyph_Release`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_Glyph_Release(ftcache: &mut VlcFtCache, glyph: &mut VlcFtCacheGlyph) {
    ftcache.glyph_release(glyph);
}

/// C-compatible face ID lookup/allocation (`vlc_ftcache_GetFaceID`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_GetFaceID(
    ftcache: &mut VlcFtCache,
    psz_fontfile: &str,
    i_idx: i32,
) -> Option<VlcFaceId> {
    ftcache.get_face_id(psz_fontfile, i_idx)
}

/// C-compatible active face & metrics query (`vlc_ftcache_GetActiveFaceInfo`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_GetActiveFaceInfo<'a>(
    ftcache: &'a VlcFtCache,
    metrics: Option<&mut VlcFtCacheMetrics>,
) -> Option<&'a VlcFaceId> {
    ftcache.get_active_face_info(metrics)
}

/// C-compatible glyph lookup for the currently active face (`vlc_ftcache_GetGlyphForCurrentFace`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_GetGlyphForCurrentFace(
    ftcache: &mut VlcFtCache,
    charmap_index: FtUInt,
    glyph: &mut VlcFtCacheGlyph,
    style_flags: Option<&mut FtLong>,
) -> i32 {
    ftcache.get_glyph_for_current_face(charmap_index, glyph, style_flags)
}

/// C-compatible codepoint-to-glyph-index lookup (`vlc_ftcache_LookupCMapIndex`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_LookupCMapIndex(
    ftcache: &mut VlcFtCache,
    faceid: &mut VlcFaceId,
    codepoint: FtUInt,
) -> FtUInt {
    ftcache.lookup_cmap_index(faceid, codepoint)
}

/// C-compatible face load with pixel metrics (`vlc_ftcache_LoadFaceByID`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_LoadFaceByID<'a>(
    ftcache: &'a mut VlcFtCache,
    faceid: &mut VlcFaceId,
    metrics: &VlcFtCacheMetrics,
) -> Option<&'a FtFace> {
    ftcache.load_face_by_id(faceid, metrics)
}

/// C-compatible face load without pixel metrics (`vlc_ftcache_LoadFaceByIDNoSize`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_LoadFaceByIDNoSize(
    ftcache: &mut VlcFtCache,
    faceid: &mut VlcFaceId,
) -> i32 {
    ftcache.load_face_by_id_no_size(faceid)
}

/// C-compatible outlined/custom glyph lookup & caching (`vlc_ftcache_GetOutlinedGlyph`).
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn vlc_ftcache_GetOutlinedGlyph<F>(
    ftcache: &mut VlcFtCache,
    faceid: &VlcFaceId,
    index: FtUInt,
    metrics: &VlcFtCacheMetrics,
    style: FtLong,
    radius: i32,
    sourceglyph: &FtGlyph,
    create_outline: F,
    p_ref: &mut Option<VlcFtCacheCustomGlyphRef>,
) -> FT_Glyph
where
    F: FnMut(&FtGlyph) -> Result<FtGlyph, i32>,
{
    ftcache.get_outlined_glyph(
        faceid,
        index,
        metrics,
        style,
        radius,
        sourceglyph,
        create_outline,
        p_ref,
    )
}

/// C-compatible custom glyph initializer (`vlc_ftcache_Custom_Glyph_Init`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_Custom_Glyph_Init(glyph: &mut VlcFtCacheCustomGlyph) {
    glyph.init();
}

/// C-compatible custom glyph release (`vlc_ftcache_Custom_Glyph_Release`).
#[allow(non_snake_case)]
pub fn vlc_ftcache_Custom_Glyph_Release(glyph: &mut VlcFtCacheCustomGlyph) {
    glyph.release();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_library() -> FtLibrary {
        let mut lib = FtLibrary::new();
        let mut face = FtFace::new("DejaVu Sans", "Bold", FT_STYLE_FLAG_BOLD);
        let mut unicode_cm = FtCharmap::new(FtEncoding::Unicode, 2);
        unicode_cm.insert('A' as u32, 36);
        unicode_cm.insert('B' as u32, 37);
        face.charmaps.push(FtCharmap::new(FtEncoding::Symbol, 0));
        face.charmaps.push(unicode_cm);

        let mut glyph_a = FtGlyph::new(36, FtGlyphFormat::Outline);
        glyph_a.advance_x = 640;
        glyph_a.data = vec![1, 2, 3, 4];
        face.glyphs.insert(36, glyph_a);

        lib.register_face("/fonts/DejaVuSans-Bold.ttf", 0, face);
        lib
    }

    #[test]
    fn face_id_load_cmap_and_active_info() {
        let mut cache = vlc_ftcache_New(Some(VlcObject::new("freetype")), sample_library(), 512)
            .expect("cache creation should succeed");

        let mut face_id =
            vlc_ftcache_GetFaceID(&mut cache, "/fonts/DejaVuSans-Bold.ttf", 0).unwrap();
        assert_eq!(face_id.charmap_index, CHARMAP_INDEX_INVALID);

        let metrics = VlcFtCacheMetrics::new(24, 24);
        let loaded = vlc_ftcache_LoadFaceByID(&mut cache, &mut face_id, &metrics)
            .expect("registered face should load");
        assert_eq!(loaded.family_name, "DejaVu Sans");
        assert_eq!(face_id.charmap_index, 2);

        let mut active_metrics = VlcFtCacheMetrics::default();
        let active_id =
            vlc_ftcache_GetActiveFaceInfo(&cache, Some(&mut active_metrics)).unwrap();
        assert_eq!(active_id.psz_filename, "/fonts/DejaVuSans-Bold.ttf");
        assert_eq!(active_metrics, metrics);

        assert_eq!(
            vlc_ftcache_LookupCMapIndex(&mut cache, &mut face_id, 'A' as u32),
            36
        );
        assert_eq!(
            vlc_ftcache_LookupCMapIndex(&mut cache, &mut face_id, 'Z' as u32),
            0
        );

        vlc_ftcache_Delete(Some(cache));
    }

    #[test]
    fn current_face_glyph_and_release() {
        let mut cache = vlc_ftcache_New(None, sample_library(), 256).unwrap();
        let mut face_id =
            vlc_ftcache_GetFaceID(&mut cache, "/fonts/DejaVuSans-Bold.ttf", 0).unwrap();
        assert_eq!(vlc_ftcache_LoadFaceByIDNoSize(&mut cache, &mut face_id), VLC_SUCCESS);

        let mut glyph = VlcFtCacheGlyph::default();
        vlc_ftcache_Glyph_Init(&mut glyph);
        assert!(!glyph.has_glyph());

        let mut style = 0;
        let rc = vlc_ftcache_GetGlyphForCurrentFace(&mut cache, 36, &mut glyph, Some(&mut style));
        assert_eq!(rc, VLC_SUCCESS);
        assert_eq!(style, FT_STYLE_FLAG_BOLD);
        assert!(glyph.has_glyph());
        assert_eq!(glyph.p_glyph.as_ref().unwrap().glyph_index, 36);
        assert_eq!(cache.image_cache_len(), 1);

        vlc_ftcache_Glyph_Release(&mut cache, &mut glyph);
        assert!(!glyph.has_glyph());
        assert!(glyph.cache_ref.is_none());
    }

    #[test]
    fn outlined_glyph_caching_and_refcounting() {
        let mut cache = vlc_ftcache_New(None, sample_library(), 256).unwrap();
        let mut face_id =
            vlc_ftcache_GetFaceID(&mut cache, "/fonts/DejaVuSans-Bold.ttf", 0).unwrap();
        face_id.charmap_index = 2;

        let metrics = VlcFtCacheMetrics::new(32, 32);
        let source = FtGlyph::new(36, FtGlyphFormat::Outline);

        let mut custom_calls = 0usize;
        let mut ref1 = None;
        let g1 = vlc_ftcache_GetOutlinedGlyph(
            &mut cache,
            &face_id,
            36,
            &metrics,
            FT_STYLE_FLAG_BOLD,
            3,
            &source,
            |src| {
                custom_calls += 1;
                let mut out = src.clone();
                out.format = FtGlyphFormat::Bitmap;
                out.data = vec![0xff; 8];
                Ok(out)
            },
            &mut ref1,
        )
        .expect("outline callback should succeed");
        assert_eq!(custom_calls, 1);
        assert_eq!(g1.format, FtGlyphFormat::Bitmap);
        assert_eq!(ref1.as_ref().unwrap().refcount(), 3); // cache + ref1 + g1

        let mut ref2 = None;
        let g2 = vlc_ftcache_GetOutlinedGlyph(
            &mut cache,
            &face_id,
            36,
            &metrics,
            FT_STYLE_FLAG_BOLD,
            3,
            &source,
            |_| Err(VLC_EGENERIC),
            &mut ref2,
        )
        .expect("second lookup should hit LRU cache");
        assert_eq!(custom_calls, 1);
        assert!(Arc::ptr_eq(&g1, &g2));

        let mut custom = VlcFtCacheCustomGlyph {
            p_glyph: Some(g1),
            cache_ref: ref1,
        };
        vlc_ftcache_Custom_Glyph_Release(&mut custom);
        assert!(custom.p_glyph.is_none());
        assert!(custom.cache_ref.is_none());
        assert_eq!(cache.custom_glyph_cache_len(), 1);
    }

    #[test]
    fn missing_face_clears_scaler_and_handles_errors() {
        let mut cache = vlc_ftcache_New(None, FtLibrary::new(), 128).unwrap();
        let mut missing = vlc_ftcache_GetFaceID(&mut cache, "/missing.ttf", 0).unwrap();
        let metrics = VlcFtCacheMetrics::new(16, 16);

        assert!(vlc_ftcache_LoadFaceByID(&mut cache, &mut missing, &metrics).is_none());
        assert!(vlc_ftcache_GetActiveFaceInfo(&cache, None).is_none());
        assert_eq!(
            vlc_ftcache_LoadFaceByIDNoSize(&mut cache, &mut missing),
            VLC_EGENERIC
        );

        let mut glyph = VlcFtCacheGlyph::default();
        assert_eq!(
            vlc_ftcache_GetGlyphForCurrentFace(&mut cache, 1, &mut glyph, None),
            VLC_EGENERIC
        );
    }
}
