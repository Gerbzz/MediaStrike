//! Pure-Rust port of `videolan/vlc` `src/player/track.c`
//! (`player_track.c: Player track and program implementation`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/player/track.c` (and declarations in `src/player/player.h`, `include/vlc_player.h`)
//! - Copyright © 2018-2019 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Maximum valid `VlcTick` sentinel (`VLC_TICK_MAX` in `include/vlc_tick.h`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Video output / SPU channel ordering (`enum vlc_vout_order` in `include/vlc_vout.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Opaque handle representing a weak reference to a `vout_thread_t`.
pub type VlcVoutHandle = u64;

#[derive(Debug)]
struct VlcEsIdInner {
    input_id: i32,
    cat: EsCategory,
    str_id: String,
    stable: bool,
}

/// Reference-counted elementary stream identifier (`vlc_es_id_t`).
///
/// Equality matches VLC pointer identity (`Arc::ptr_eq`), while cloning
/// corresponds to `vlc_es_id_Hold` and dropping corresponds to `vlc_es_id_Release`.
#[derive(Debug, Clone)]
pub struct VlcEsId(Arc<VlcEsIdInner>);

impl VlcEsId {
    /// Creates a new ES track identifier.
    pub fn new(input_id: i32, cat: EsCategory, str_id: impl Into<String>, stable: bool) -> Self {
        Self(Arc::new(VlcEsIdInner {
            input_id,
            cat,
            str_id: str_id.into(),
            stable,
        }))
    }

    /// Increases the reference count and returns a held handle (`vlc_es_id_Hold`).
    pub fn hold(&self) -> Self {
        self.clone()
    }

    /// Returns the ES track input id (`vlc_es_id_GetInputId`).
    pub fn input_id(&self) -> i32 {
        self.0.input_id
    }

    /// Returns the ES category (`vlc_es_id_GetCat`).
    pub fn cat(&self) -> EsCategory {
        self.0.cat
    }

    /// Returns the unique string identifier (`vlc_es_id_GetStrId`).
    pub fn str_id(&self) -> &str {
        &self.0.str_id
    }

    /// Returns whether the string identifier is stable across playback instances
    /// (`vlc_es_id_IsStrIdStable`).
    pub fn is_str_id_stable(&self) -> bool {
        self.0.stable
    }

    /// Returns `true` if two `VlcEsId` handles point to the same underlying ID instance.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for VlcEsId {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl Eq for VlcEsId {}

/// Increases the ES track id reference count (`vlc_es_id_Hold`).
pub fn vlc_es_id_Hold(es: &VlcEsId) -> VlcEsId {
    es.hold()
}

/// Decreases the ES track id reference count (`vlc_es_id_Release`).
pub fn vlc_es_id_Release(id: VlcEsId) {
    drop(id);
}

/// Elementary stream format description (`es_format_t` in `include/vlc_es.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_priority: i32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub i_bitrate: u32,
    pub i_profile: i32,
    pub i_level: i32,
    pub b_packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            i_cat: EsCategory::Unknown,
            i_codec: VlcFourcc::default(),
            i_original_fourcc: VlcFourcc::default(),
            i_id: -1,
            i_group: -1,
            i_priority: 0,
            psz_language: None,
            psz_description: None,
            i_bitrate: 0,
            i_profile: -1,
            i_level: -1,
            b_packetized: false,
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` for the given category and codec (`es_format_Init`).
    pub fn init(i_cat: EsCategory, i_codec: VlcFourcc) -> Self {
        Self {
            i_cat,
            i_codec,
            ..Self::default()
        }
    }

    /// Deep-copies `src` into `self` (`es_format_Copy`).
    pub fn copy_from(&mut self, src: &Self) -> VlcResult<()> {
        *self = src.clone();
        Ok(())
    }

    /// Resets `self` and releases owned buffers (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Player program representation (`struct vlc_player_program` in `include/vlc_player.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerProgram {
    /// Id used for `vlc_player_SelectProgram`.
    pub group_id: i32,
    /// Program name, always valid.
    pub name: String,
    /// True if the program is selected.
    pub selected: bool,
    /// True if the program is scrambled.
    pub scrambled: bool,
}

/// Dynamic vector of player programs (`vlc_player_program_vector` in `src/player/player.h`).
pub type VlcPlayerProgramVector = Vec<VlcPlayerProgram>;

/// Duplicates `title` if present, or formats `id` as a decimal string
/// (`vlc_player_program_DupTitle`).
fn vlc_player_program_dup_title(id: i32, title: Option<&str>) -> String {
    match title {
        Some(t) => t.to_owned(),
        None => id.to_string(),
    }
}

impl VlcPlayerProgram {
    /// Allocates and initializes a new `VlcPlayerProgram` (`vlc_player_program_New`).
    pub fn new(id: i32, name: Option<&str>) -> Self {
        Self {
            group_id: id,
            name: vlc_player_program_dup_title(id, name),
            selected: false,
            scrambled: false,
        }
    }

    /// Updates a program's title using `id` and `name` (`vlc_player_program_Update`).
    pub fn update(&mut self, id: i32, name: Option<&str>) -> VlcResult<()> {
        self.name = vlc_player_program_dup_title(id, name);
        Ok(())
    }

    /// Duplicates this program, preserving `group_id`, `name`, `selected`, and `scrambled`
    /// (`vlc_player_program_Dup`).
    pub fn dup(&self) -> Self {
        let mut copy = Self::new(self.group_id, Some(&self.name));
        copy.selected = self.selected;
        copy.scrambled = self.scrambled;
        copy
    }
}

/// Creates a new player program (`vlc_player_program_New`).
pub fn vlc_player_program_New(id: i32, name: Option<&str>) -> VlcPlayerProgram {
    VlcPlayerProgram::new(id, name)
}

/// Updates an existing player program's title (`vlc_player_program_Update`).
pub fn vlc_player_program_Update(
    prgm: &mut VlcPlayerProgram,
    id: i32,
    name: Option<&str>,
) -> VlcResult<()> {
    prgm.update(id, name)
}

/// Duplicates a player program (`vlc_player_program_Dup`).
pub fn vlc_player_program_Dup(src: &VlcPlayerProgram) -> VlcPlayerProgram {
    src.dup()
}

/// Deletes a duplicated player program (`vlc_player_program_Delete`).
pub fn vlc_player_program_Delete(prgm: VlcPlayerProgram) {
    drop(prgm);
}

/// Finds a program by `group_id` in `vec`, optionally storing its index in `idx`
/// (`vlc_player_program_vector_FindById`).
pub fn vlc_player_program_vector_FindById<'a>(
    vec: &'a VlcPlayerProgramVector,
    id: i32,
    idx: Option<&mut usize>,
) -> Option<&'a VlcPlayerProgram> {
    for (i, prgm) in vec.iter().enumerate() {
        if prgm.group_id == id {
            if let Some(out_idx) = idx {
                *out_idx = i;
            }
            return Some(prgm);
        }
    }
    None
}

/// Mutable counterpart of `vlc_player_program_vector_FindById`.
pub fn vlc_player_program_vector_find_by_id_mut<'a>(
    vec: &'a mut VlcPlayerProgramVector,
    id: i32,
    idx: Option<&mut usize>,
) -> Option<&'a mut VlcPlayerProgram> {
    for (i, prgm) in vec.iter_mut().enumerate() {
        if prgm.group_id == id {
            if let Some(out_idx) = idx {
                *out_idx = i;
            }
            return Some(prgm);
        }
    }
    None
}

/// Public player track structure (`struct vlc_player_track` in `include/vlc_player.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrack {
    /// ES identifier used for player actions.
    pub es_id: VlcEsId,
    /// Track name, always valid.
    pub name: String,
    /// Elementary stream format.
    pub fmt: EsFormat,
    /// True if the track is selected.
    pub selected: bool,
}

/// Internal player track structure (`struct vlc_player_track_priv` in `src/player/player.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrackPriv {
    /// Public track data.
    pub t: VlcPlayerTrack,
    /// Weak reference to associated video output, if any.
    pub vout: Option<VlcVoutHandle>,
    /// Track delay (`VLC_TICK_MAX` when unset).
    pub delay: VlcTick,
    /// Valid only when selected and category is `EsCategory::Video` or `EsCategory::Spu`.
    pub vout_order: VlcVoutOrder,
    /// Used to decide whether to persist the track selection.
    pub selected_by_user: bool,
}

/// Dynamic vector of internal player tracks (`vlc_player_track_vector` in `src/player/player.h`).
pub type VlcPlayerTrackVector = Vec<VlcPlayerTrackPriv>;

impl VlcPlayerTrackPriv {
    /// Creates a new `VlcPlayerTrackPriv`, holding `id` and copying `fmt`
    /// (`vlc_player_track_priv_New`).
    pub fn new(id: &VlcEsId, name: &str, fmt: &EsFormat) -> Self {
        Self {
            t: VlcPlayerTrack {
                es_id: id.hold(),
                name: name.to_owned(),
                fmt: fmt.clone(),
                selected: false,
            },
            vout: None,
            delay: VLC_TICK_MAX,
            vout_order: VlcVoutOrder::None,
            selected_by_user: false,
        }
    }

    /// Updates `name` (when changed) and `fmt` (`vlc_player_track_priv_Update`).
    pub fn update(&mut self, name: &str, fmt: &EsFormat) -> VlcResult<()> {
        if name != self.t.name {
            self.t.name = name.to_owned();
        }
        let mut fmtdup = EsFormat::default();
        fmtdup.copy_from(fmt)?;
        self.t.fmt.clean();
        self.t.fmt = fmtdup;
        Ok(())
    }
}

impl VlcPlayerTrack {
    /// Duplicates a public track (`vlc_player_track_Dup`).
    ///
    /// Holds `src.es_id` and preserves `selected` while returning an independent copy.
    pub fn dup(&self) -> Self {
        let mut duppriv = VlcPlayerTrackPriv::new(&self.es_id, &self.name, &self.fmt);
        duppriv.t.selected = self.selected;
        duppriv.t
    }
}

/// Creates a new internal track (`vlc_player_track_priv_New`).
pub fn vlc_player_track_priv_New(
    id: &VlcEsId,
    name: &str,
    fmt: &EsFormat,
) -> VlcPlayerTrackPriv {
    VlcPlayerTrackPriv::new(id, name, fmt)
}

/// Deletes an internal track and releases its ES format, name, and ES id
/// (`vlc_player_track_priv_Delete`).
pub fn vlc_player_track_priv_Delete(mut trackpriv: VlcPlayerTrackPriv) {
    trackpriv.t.fmt.clean();
    drop(trackpriv);
}

/// Deletes a duplicated public track (`vlc_player_track_Delete`).
pub fn vlc_player_track_Delete(mut track: VlcPlayerTrack) {
    track.fmt.clean();
    drop(track);
}

/// Duplicates a public track (`vlc_player_track_Dup`).
pub fn vlc_player_track_Dup(src: &VlcPlayerTrack) -> VlcPlayerTrack {
    src.dup()
}

/// Updates an internal track's name and ES format (`vlc_player_track_priv_Update`).
pub fn vlc_player_track_priv_Update(
    trackpriv: &mut VlcPlayerTrackPriv,
    name: &str,
    fmt: &EsFormat,
) -> VlcResult<()> {
    trackpriv.update(name, fmt)
}

/// Finds a track in `vec` matching `id` by ES id identity, optionally writing its index to `idx`
/// (`vlc_player_track_vector_FindById`).
pub fn vlc_player_track_vector_FindById<'a>(
    vec: &'a VlcPlayerTrackVector,
    id: &VlcEsId,
    idx: Option<&mut usize>,
) -> Option<&'a VlcPlayerTrackPriv> {
    for (i, trackpriv) in vec.iter().enumerate() {
        if trackpriv.t.es_id == *id {
            if let Some(out_idx) = idx {
                *out_idx = i;
            }
            return Some(trackpriv);
        }
    }
    None
}

/// Mutable counterpart of `vlc_player_track_vector_FindById`.
pub fn vlc_player_track_vector_find_by_id_mut<'a>(
    vec: &'a mut VlcPlayerTrackVector,
    id: &VlcEsId,
    idx: Option<&mut usize>,
) -> Option<&'a mut VlcPlayerTrackPriv> {
    for (i, trackpriv) in vec.iter_mut().enumerate() {
        if trackpriv.t.es_id == *id {
            if let Some(out_idx) = idx {
                *out_idx = i;
            }
            return Some(trackpriv);
        }
    }
    None
}

/// Returns `fmt.i_id` of the first selected track in `tracks`, or `-1` if none is selected
/// (`vlc_player_GetFirstSelectedTrackId`).
pub fn vlc_player_GetFirstSelectedTrackId(tracks: &VlcPlayerTrackVector) -> i32 {
    for t in tracks {
        if t.t.selected {
            return t.t.fmt.i_id;
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_lifecycle_and_lookup() {
        let mut p1 = vlc_player_program_New(101, None);
        assert_eq!(p1.group_id, 101);
        assert_eq!(p1.name, "101");
        assert!(!p1.selected);
        assert!(!p1.scrambled);

        p1.selected = true;
        p1.scrambled = true;
        let dup = vlc_player_program_Dup(&p1);
        assert_eq!(dup, p1);

        vlc_player_program_Update(&mut p1, 101, Some("Main Program")).unwrap();
        assert_eq!(p1.name, "Main Program");
        assert_eq!(p1.group_id, 101);

        let vec = vec![vlc_player_program_New(1, Some("News")), p1];
        let mut idx = 0;
        let found = vlc_player_program_vector_FindById(&vec, 101, Some(&mut idx)).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(found.name, "Main Program");
        assert!(vlc_player_program_vector_FindById(&vec, 999, None).is_none());

        vlc_player_program_Delete(dup);
    }

    #[test]
    fn track_priv_init_update_and_dup() {
        let id = VlcEsId::new(1, EsCategory::Audio, "audio/1", true);
        let mut fmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        fmt.i_id = 7;
        fmt.psz_language = Some("eng".to_owned());

        let mut tp = vlc_player_track_priv_New(&id, "English AAC", &fmt);
        assert_eq!(tp.delay, VLC_TICK_MAX);
        assert!(tp.vout.is_none());
        assert_eq!(tp.vout_order, VlcVoutOrder::None);
        assert!(!tp.selected_by_user);
        assert!(!tp.t.selected);
        assert_eq!(tp.t.name, "English AAC");
        assert_eq!(tp.t.fmt.i_id, 7);
        assert!(tp.t.es_id.ptr_eq(&id));

        tp.t.selected = true;
        let dup = vlc_player_track_Dup(&tp.t);
        assert!(dup.selected);
        assert!(dup.es_id.ptr_eq(&id));
        assert_eq!(dup.name, "English AAC");

        let mut fmt2 = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"ac3 "));
        fmt2.i_id = 8;
        vlc_player_track_priv_Update(&mut tp, "English AC3", &fmt2).unwrap();
        assert_eq!(tp.t.name, "English AC3");
        assert_eq!(tp.t.fmt.i_id, 8);
        assert_eq!(tp.t.fmt.i_codec, VlcFourcc::from_bytes(*b"ac3 "));

        vlc_player_track_Delete(dup);
        vlc_player_track_priv_Delete(tp);
    }

    #[test]
    fn track_vector_find_and_first_selected() {
        let id1 = VlcEsId::new(1, EsCategory::Video, "video/0", true);
        let id2 = VlcEsId::new(2, EsCategory::Video, "video/1", true);
        let id_other = VlcEsId::new(2, EsCategory::Video, "video/1", true);

        let mut fmt1 = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"H264"));
        fmt1.i_id = 10;
        let mut fmt2 = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"HEVC"));
        fmt2.i_id = 20;

        let t1 = vlc_player_track_priv_New(&id1, "Track 1", &fmt1);
        let mut t2 = vlc_player_track_priv_New(&id2, "Track 2", &fmt2);

        let mut tracks: VlcPlayerTrackVector = vec![t1];
        assert_eq!(vlc_player_GetFirstSelectedTrackId(&tracks), -1);

        t2.t.selected = true;
        tracks.push(t2);
        assert_eq!(vlc_player_GetFirstSelectedTrackId(&tracks), 20);

        let mut idx = 0;
        let found = vlc_player_track_vector_FindById(&tracks, &id2, Some(&mut idx)).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(found.t.name, "Track 2");
        assert!(vlc_player_track_vector_FindById(&tracks, &id_other, None).is_none());
    }
}
