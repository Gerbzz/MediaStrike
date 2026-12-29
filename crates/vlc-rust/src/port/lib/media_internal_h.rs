//! Pure-Rust port of `videolan/vlc` `lib/media_internal.h`.
//!
//! Upstream provenance:
//! - File: `lib/media_internal.h` (and companion declarations from `libvlc_media_track.h` /
//!   `libvlc_video.h` needed for a self-contained pure-Rust representation)
//! - Copyright (C) 2005-2009, 2020 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::ops::Deref;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::{
    EsCategory, VlcError, VlcFourcc, VlcMeta, VlcRational, VlcResult, VlcTick, VLC_TICK_INVALID,
};

/// Internal parse state of a LibVLC media item (`libvlc_media_parsed_status_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcMediaParsedStatus {
    #[default]
    None = 0,
    Done = 1,
}

impl LibvlcMediaParsedStatus {
    #[inline]
    pub const fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Done,
            _ => Self::None,
        }
    }
}

/// Atomic wrapper for [`LibvlcMediaParsedStatus`], matching C `_Atomic libvlc_media_parsed_status_t`.
#[derive(Debug, Default)]
pub struct AtomicMediaParsedStatus {
    inner: AtomicU8,
}

impl AtomicMediaParsedStatus {
    #[inline]
    pub const fn new(status: LibvlcMediaParsedStatus) -> Self {
        Self {
            inner: AtomicU8::new(status as u8),
        }
    }

    #[inline]
    pub fn load(&self, ordering: Ordering) -> LibvlcMediaParsedStatus {
        LibvlcMediaParsedStatus::from_u8(self.inner.load(ordering))
    }

    #[inline]
    pub fn store(&self, status: LibvlcMediaParsedStatus, ordering: Ordering) {
        self.inner.store(status as u8, ordering);
    }

    #[inline]
    pub fn swap(&self, status: LibvlcMediaParsedStatus, ordering: Ordering) -> LibvlcMediaParsedStatus {
        LibvlcMediaParsedStatus::from_u8(self.inner.swap(status as u8, ordering))
    }

    #[inline]
    pub fn compare_exchange(
        &self,
        current: LibvlcMediaParsedStatus,
        new: LibvlcMediaParsedStatus,
        success: Ordering,
        failure: Ordering,
    ) -> Result<LibvlcMediaParsedStatus, LibvlcMediaParsedStatus> {
        self.inner
            .compare_exchange(current as u8, new as u8, success, failure)
            .map(LibvlcMediaParsedStatus::from_u8)
            .map_err(LibvlcMediaParsedStatus::from_u8)
    }
}

/// LibVLC track type (`libvlc_track_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcTrackType {
    #[default]
    Unknown = -1,
    Audio = 0,
    Video = 1,
    Text = 2,
}

/// Convert a [`LibvlcTrackType`] to a VLC core elementary stream category [`EsCategory`].
///
/// Mirrors `libvlc_track_type_to_escat()` in `lib/media_internal.h`.
#[inline]
pub const fn libvlc_track_type_to_escat(track_type: LibvlcTrackType) -> EsCategory {
    match track_type {
        LibvlcTrackType::Audio => EsCategory::Audio,
        LibvlcTrackType::Video => EsCategory::Video,
        LibvlcTrackType::Text => EsCategory::Spu,
        LibvlcTrackType::Unknown => EsCategory::Unknown,
    }
}

/// Convert a VLC core [`EsCategory`] back to [`LibvlcTrackType`].
#[inline]
pub const fn escat_to_libvlc_track_type(cat: EsCategory) -> LibvlcTrackType {
    match cat {
        EsCategory::Audio => LibvlcTrackType::Audio,
        EsCategory::Video => LibvlcTrackType::Video,
        EsCategory::Spu => LibvlcTrackType::Text,
        EsCategory::Unknown | EsCategory::Data => LibvlcTrackType::Unknown,
    }
}

/// Video orientation (`libvlc_video_orient_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoOrient {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Video projection mode (`libvlc_video_projection_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoProjection {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video stereoscopy / multiview mode (`libvlc_video_multiview_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoMultiview {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

/// Video viewpoint pose (`libvlc_video_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcVideoViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub field_of_view: f32,
}

impl Default for LibvlcVideoViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            field_of_view: 80.0,
        }
    }
}

/// Audio track properties (`libvlc_audio_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcAudioTrack {
    pub channels: u32,
    pub rate: u32,
}

/// Video track properties (`libvlc_video_track_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcVideoTrack {
    pub height: u32,
    pub width: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: LibvlcVideoOrient,
    pub projection: LibvlcVideoProjection,
    pub pose: LibvlcVideoViewpoint,
    pub multiview: LibvlcVideoMultiview,
}

impl Default for LibvlcVideoTrack {
    fn default() -> Self {
        Self {
            height: 0,
            width: 0,
            sar: VlcRational::default(),
            frame_rate: VlcRational::default(),
            orientation: LibvlcVideoOrient::default(),
            projection: LibvlcVideoProjection::default(),
            pose: LibvlcVideoViewpoint::default(),
            multiview: LibvlcVideoMultiview::default(),
        }
    }
}

/// Subtitle track properties (`libvlc_subtitle_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcSubtitleTrack {
    pub encoding: Option<String>,
}

/// Type-safe representation of the `u` union inside `libvlc_media_track_t` and `libvlc_media_trackpriv_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LibvlcMediaTrackData {
    #[default]
    None,
    Audio(LibvlcAudioTrack),
    Video(LibvlcVideoTrack),
    Subtitle(LibvlcSubtitleTrack),
}

/// Public LibVLC media track descriptor (`libvlc_media_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcMediaTrack {
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub track_type: LibvlcTrackType,
    pub profile: i32,
    pub level: i32,
    pub data: LibvlcMediaTrackData,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub str_id: Option<String>,
    pub id_stable: bool,
    pub name: Option<String>,
    pub selected: bool,
}

impl Default for LibvlcMediaTrack {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            track_type: LibvlcTrackType::Unknown,
            profile: -1,
            level: -1,
            data: LibvlcMediaTrackData::None,
            bitrate: 0,
            language: None,
            description: None,
            str_id: None,
            id_stable: false,
            name: None,
            selected: false,
        }
    }
}

/// Opaque elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub str_id: String,
    pub stable: bool,
    pub cat: EsCategory,
}

impl VlcEsId {
    pub fn new(str_id: impl Into<String>, stable: bool, cat: EsCategory) -> Self {
        Self {
            str_id: str_id.into(),
            stable,
            cat,
        }
    }
}

/// Private LibVLC media track container (`libvlc_media_trackpriv_t`).
///
/// In C, `libvlc_media_trackpriv_t` embeds `libvlc_media_track_t t` as its first member
/// and recovers the outer struct via `container_of(track, libvlc_media_trackpriv_t, t)`.
/// In safe Rust, `LibvlcMediaTrackPriv` owns `t` directly, implements [`Deref<Target = LibvlcMediaTrack>`],
/// and exposes explicit atomic reference counting via `rc`.
#[derive(Debug)]
pub struct LibvlcMediaTrackPriv {
    pub t: LibvlcMediaTrack,
    pub es_id: Option<Arc<VlcEsId>>,
    pub item_str_id: Option<String>,
    rc: AtomicUsize,
}

impl LibvlcMediaTrackPriv {
    /// Allocate a new private track wrapper with reference count initialized to 1.
    pub fn new() -> Self {
        Self {
            t: LibvlcMediaTrack::default(),
            es_id: None,
            item_str_id: None,
            rc: AtomicUsize::new(1),
        }
    }

    /// Increment the atomic reference count (`vlc_atomic_rc_inc`).
    #[inline]
    pub fn retain(&self) -> usize {
        self.rc.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Decrement the atomic reference count (`vlc_atomic_rc_dec`).
    /// Returns `true` when the last reference has been released.
    #[inline]
    pub fn release(&self) -> bool {
        self.rc.fetch_sub(1, Ordering::AcqRel) == 1
    }

    /// Read the current atomic reference count.
    #[inline]
    pub fn ref_count(&self) -> usize {
        self.rc.load(Ordering::Acquire)
    }

    /// Access the public track view (`&libvlc_media_track_t`).
    #[inline]
    pub fn as_track(&self) -> &LibvlcMediaTrack {
        &self.t
    }

    /// Mutably access the public track view (`&mut libvlc_media_track_t`).
    #[inline]
    pub fn as_track_mut(&mut self) -> &mut LibvlcMediaTrack {
        &mut self.t
    }
}

impl Default for LibvlcMediaTrackPriv {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for LibvlcMediaTrackPriv {
    fn clone(&self) -> Self {
        Self {
            t: self.t.clone(),
            es_id: self.es_id.clone(),
            item_str_id: self.item_str_id.clone(),
            rc: AtomicUsize::new(1),
        }
    }
}

impl Deref for LibvlcMediaTrackPriv {
    type Target = LibvlcMediaTrack;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

/// Safe Rust equivalent of `libvlc_media_track_to_priv` returning the inner track reference
/// from a private track wrapper (or recovering the wrapper when passed `&LibvlcMediaTrackPriv`).
#[inline]
pub fn libvlc_media_track_to_priv(track: &LibvlcMediaTrackPriv) -> &LibvlcMediaTrackPriv {
    track
}

/// Video format subset of `es_format_t` needed by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: LibvlcVideoOrient,
    pub projection_mode: LibvlcVideoProjection,
    pub pose: LibvlcVideoViewpoint,
    pub multiview_mode: LibvlcVideoMultiview,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::default(),
            frame_rate: VlcRational::default(),
            orientation: LibvlcVideoOrient::default(),
            projection_mode: LibvlcVideoProjection::default(),
            pose: LibvlcVideoViewpoint::default(),
            multiview_mode: LibvlcVideoMultiview::default(),
        }
    }
}

/// Audio format subset of `es_format_t` needed by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
}

/// Subtitle format subset of `es_format_t` needed by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubsFormat {
    pub encoding: Option<String>,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub profile: i32,
    pub level: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            id: -1,
            profile: -1,
            level: -1,
            bitrate: 0,
            language: None,
            description: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            subs: SubsFormat::default(),
        }
    }
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

/// Populate `trackpriv` from an elementary stream format (`libvlc_media_trackpriv_from_es`).
pub fn libvlc_media_trackpriv_from_es(trackpriv: &mut LibvlcMediaTrackPriv, es: &EsFormat) {
    let track = &mut trackpriv.t;
    track.codec = es.codec;
    track.original_fourcc = es.original_fourcc;
    track.id = es.id;
    track.profile = es.profile;
    track.level = es.level;
    track.bitrate = es.bitrate;
    track.language = es.language.clone();
    track.description = es.description.clone();
    track.str_id = None;
    track.id_stable = false;
    track.name = None;
    track.selected = false;

    match es.cat {
        EsCategory::Video => {
            track.track_type = LibvlcTrackType::Video;
            track.data = LibvlcMediaTrackData::Video(LibvlcVideoTrack {
                height: es.video.visible_height,
                width: es.video.visible_width,
                sar: es.video.sar,
                frame_rate: es.video.frame_rate,
                orientation: es.video.orientation,
                projection: es.video.projection_mode,
                pose: es.video.pose,
                multiview: es.video.multiview_mode,
            });
        }
        EsCategory::Audio => {
            track.track_type = LibvlcTrackType::Audio;
            track.data = LibvlcMediaTrackData::Audio(LibvlcAudioTrack {
                channels: es.audio.channels,
                rate: es.audio.rate,
            });
        }
        EsCategory::Spu => {
            track.track_type = LibvlcTrackType::Text;
            track.data = LibvlcMediaTrackData::Subtitle(LibvlcSubtitleTrack {
                encoding: es.subs.encoding.clone(),
            });
        }
        EsCategory::Unknown | EsCategory::Data => {
            track.track_type = LibvlcTrackType::Unknown;
            track.data = LibvlcMediaTrackData::None;
        }
    }
}

/// Player track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerTrack {
    pub es_id: Arc<VlcEsId>,
    pub name: String,
    pub fmt: EsFormat,
    pub selected: bool,
}

/// Create a [`LibvlcMediaTrackPriv`] from a [`VlcPlayerTrack`].
///
/// Mirrors `libvlc_media_track_create_from_player_track()` declared in `lib/media_internal.h`.
pub fn libvlc_media_track_create_from_player_track(
    track: &VlcPlayerTrack,
) -> Arc<LibvlcMediaTrackPriv> {
    let mut trackpriv = LibvlcMediaTrackPriv::new();
    libvlc_media_trackpriv_from_es(&mut trackpriv, &track.fmt);
    trackpriv.es_id = Some(Arc::clone(&track.es_id));
    trackpriv.t.str_id = Some(track.es_id.str_id.clone());
    trackpriv.t.id_stable = track.es_id.stable;
    trackpriv.t.name = Some(track.name.clone());
    trackpriv.t.selected = track.selected;
    Arc::new(trackpriv)
}

/// Input item elementary stream entry (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemEs {
    pub es: EsFormat,
    pub id: String,
    pub id_stable: bool,
}

/// Input item tree node (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemNode {
    pub item: Arc<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: Arc<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// Core VLC input item (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub es_vec: Vec<InputItemEs>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            es_vec: Vec::new(),
        }
    }
}

/// List of tracks (`libvlc_media_tracklist_t`).
#[derive(Debug, Clone, Default)]
pub struct LibvlcMediaTracklist {
    tracks: Vec<Arc<LibvlcMediaTrackPriv>>,
}

impl LibvlcMediaTracklist {
    pub fn new(tracks: Vec<Arc<LibvlcMediaTrackPriv>>) -> Self {
        Self { tracks }
    }

    #[inline]
    pub fn count(&self) -> usize {
        self.tracks.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    #[inline]
    pub fn get(&self, index: usize) -> Option<&Arc<LibvlcMediaTrackPriv>> {
        self.tracks.get(index)
    }

    /// Fetch a track at `index` (`libvlc_media_tracklist_at`), returning an error if out of bounds.
    pub fn at(&self, index: usize) -> VlcResult<&Arc<LibvlcMediaTrackPriv>> {
        self.tracks.get(index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "tracklist index {index} out of range (len {})",
                self.tracks.len()
            ))
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<LibvlcMediaTrackPriv>> {
        self.tracks.iter()
    }
}

/// Build a [`LibvlcMediaTracklist`] from an [`InputItem`] filtered by `track_type`.
///
/// Mirrors `libvlc_media_tracklist_from_item()` declared in `lib/media_internal.h`.
pub fn libvlc_media_tracklist_from_item(
    item: &InputItem,
    track_type: LibvlcTrackType,
) -> LibvlcMediaTracklist {
    let cat = libvlc_track_type_to_escat(track_type);
    let mut tracks = Vec::new();
    for item_es in &item.es_vec {
        if item_es.es.cat == cat {
            let mut trackpriv = LibvlcMediaTrackPriv::new();
            libvlc_media_trackpriv_from_es(&mut trackpriv, &item_es.es);
            trackpriv.item_str_id = Some(item_es.id.clone());
            trackpriv.t.str_id = Some(item_es.id.clone());
            trackpriv.t.id_stable = item_es.id_stable;
            tracks.push(Arc::new(trackpriv));
        }
    }
    LibvlcMediaTracklist::new(tracks)
}

/// Lightweight player track registry (`vlc_player_t`) for tracklist construction.
#[derive(Debug, Clone, Default)]
pub struct VlcPlayer {
    pub tracks: Vec<VlcPlayerTrack>,
}

/// Build a [`LibvlcMediaTracklist`] from a [`VlcPlayer`] filtered by `track_type` and `selected`.
///
/// Mirrors `libvlc_media_tracklist_from_player()` declared in `lib/media_internal.h`.
pub fn libvlc_media_tracklist_from_player(
    player: &VlcPlayer,
    track_type: LibvlcTrackType,
    selected_only: bool,
) -> LibvlcMediaTracklist {
    let cat = libvlc_track_type_to_escat(track_type);
    let tracks = player
        .tracks
        .iter()
        .filter(|t| t.fmt.cat == cat && (!selected_only || t.selected))
        .map(libvlc_media_track_create_from_player_track)
        .collect();
    LibvlcMediaTracklist::new(tracks)
}

/// Preparser request handle (`vlc_preparser_req`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparserReq {
    pub id: u64,
    pub cancelled: bool,
}

/// Sub-item media list (`libvlc_media_list_t`) referenced by [`LibvlcMedia::subitems`].
#[derive(Debug, Default)]
pub struct LibvlcMediaList {
    pub items: Vec<Arc<LibvlcMedia>>,
}

impl LibvlcMediaList {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, media: Arc<LibvlcMedia>) {
        self.items.push(media);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// LibVLC media descriptor (`struct libvlc_media_t`).
///
/// A media wraps its [`InputItem`] (sharing ownership via [`Arc`]), optional sub-items
/// [`LibvlcMediaList`], optional user data, an atomic [`LibvlcMediaParsedStatus`],
/// and an optional preparser request handle.
#[derive(Debug)]
pub struct LibvlcMedia {
    pub input_item: Arc<InputItem>,
    pub subitems: Mutex<Option<LibvlcMediaList>>,
    pub user_data: Mutex<Option<Arc<dyn Any + Send + Sync>>>,
    pub parsed_status: AtomicMediaParsedStatus,
    pub req: Mutex<Option<VlcPreparserReq>>,
}

/// Create a [`LibvlcMedia`] wrapping an existing [`InputItem`].
///
/// Mirrors `libvlc_media_new_from_input_item()` declared in `lib/media_internal.h`.
pub fn libvlc_media_new_from_input_item(input_item: Arc<InputItem>) -> Arc<LibvlcMedia> {
    Arc::new(LibvlcMedia {
        input_item,
        subitems: Mutex::new(None),
        user_data: Mutex::new(None),
        parsed_status: AtomicMediaParsedStatus::new(LibvlcMediaParsedStatus::None),
        req: Mutex::new(None),
    })
}

/// Attach a parsed [`InputItemNode`] subtree onto `media`'s sub-item list recursively.
///
/// Mirrors `libvlc_media_add_subtree()` declared in `lib/media_internal.h`.
pub fn libvlc_media_add_subtree(media: &LibvlcMedia, node: &InputItemNode) {
    if node.children.is_empty() {
        return;
    }

    let mut guard = match media.subitems.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let list = guard.get_or_insert_with(LibvlcMediaList::new);
    for child in &node.children {
        let child_media = libvlc_media_new_from_input_item(Arc::clone(&child.item));
        libvlc_media_add_subtree(&child_media, child);
        list.push(child_media);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_type_to_escat_mapping() {
        assert_eq!(libvlc_track_type_to_escat(LibvlcTrackType::Audio), EsCategory::Audio);
        assert_eq!(libvlc_track_type_to_escat(LibvlcTrackType::Video), EsCategory::Video);
        assert_eq!(libvlc_track_type_to_escat(LibvlcTrackType::Text), EsCategory::Spu);
        assert_eq!(libvlc_track_type_to_escat(LibvlcTrackType::Unknown), EsCategory::Unknown);

        assert_eq!(escat_to_libvlc_track_type(EsCategory::Audio), LibvlcTrackType::Audio);
        assert_eq!(escat_to_libvlc_track_type(EsCategory::Video), LibvlcTrackType::Video);
        assert_eq!(escat_to_libvlc_track_type(EsCategory::Spu), LibvlcTrackType::Text);
        assert_eq!(escat_to_libvlc_track_type(EsCategory::Data), LibvlcTrackType::Unknown);
    }

    #[test]
    fn parsed_status_atomic_transitions() {
        let item = Arc::new(InputItem::new("file:///sample.mkv", "sample.mkv"));
        let media = libvlc_media_new_from_input_item(item);

        assert_eq!(
            media.parsed_status.load(Ordering::Acquire),
            LibvlcMediaParsedStatus::None
        );
        let prev = media.parsed_status.compare_exchange(
            LibvlcMediaParsedStatus::None,
            LibvlcMediaParsedStatus::Done,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        assert_eq!(prev, Ok(LibvlcMediaParsedStatus::None));
        assert_eq!(
            media.parsed_status.load(Ordering::Acquire),
            LibvlcMediaParsedStatus::Done
        );
    }

    #[test]
    fn trackpriv_from_es_and_item_tracklist() {
        let mut video_es = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        video_es.id = 1;
        video_es.bitrate = 4_000_000;
        video_es.language = Some("eng".to_string());
        video_es.video.visible_width = 1920;
        video_es.video.visible_height = 1080;
        video_es.video.sar = VlcRational::new(1, 1);
        video_es.video.frame_rate = VlcRational::new(60_000, 1001);
        video_es.video.projection_mode = LibvlcVideoProjection::Equirectangular;

        let mut audio_es = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        audio_es.id = 2;
        audio_es.audio.channels = 2;
        audio_es.audio.rate = 48_000;

        let mut item = InputItem::new("file:///movie.mp4", "movie.mp4");
        item.es_vec.push(InputItemEs {
            es: video_es,
            id: "video/1".to_string(),
            id_stable: true,
        });
        item.es_vec.push(InputItemEs {
            es: audio_es,
            id: "audio/2".to_string(),
            id_stable: true,
        });

        let video_list = libvlc_media_tracklist_from_item(&item, LibvlcTrackType::Video);
        assert_eq!(video_list.count(), 1);
        let trackpriv = video_list.at(0).expect("video track present");
        let priv_ref = libvlc_media_track_to_priv(trackpriv);
        assert_eq!(priv_ref.track_type, LibvlcTrackType::Video);
        assert_eq!(priv_ref.str_id.as_deref(), Some("video/1"));
        assert!(priv_ref.id_stable);
        match &priv_ref.data {
            LibvlcMediaTrackData::Video(v) => {
                assert_eq!(v.width, 1920);
                assert_eq!(v.height, 1080);
                assert_eq!(v.projection, LibvlcVideoProjection::Equirectangular);
            }
            other => panic!("expected video track data, got {other:?}"),
        }
        assert!(video_list.at(1).is_err());
    }

    #[test]
    fn player_tracklist_and_subtree_attachment() {
        let es_id = Arc::new(VlcEsId::new("spu/0", true, EsCategory::Spu));
        let mut sub_es = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        sub_es.subs.encoding = Some("UTF-8".to_string());

        let player = VlcPlayer {
            tracks: vec![
                VlcPlayerTrack {
                    es_id: Arc::clone(&es_id),
                    name: "English Subtitles".to_string(),
                    fmt: sub_es,
                    selected: true,
                },
                VlcPlayerTrack {
                    es_id: Arc::new(VlcEsId::new("spu/1", false, EsCategory::Spu)),
                    name: "French Subtitles".to_string(),
                    fmt: EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")),
                    selected: false,
                },
            ],
        };

        let selected = libvlc_media_tracklist_from_player(&player, LibvlcTrackType::Text, true);
        assert_eq!(selected.count(), 1);
        let t = selected.at(0).unwrap();
        assert!(t.selected);
        assert_eq!(t.name.as_deref(), Some("English Subtitles"));
        assert_eq!(t.retain(), 2);
        assert!(!t.release());
        assert!(t.release());

        let root_item = Arc::new(InputItem::new("file:///dir", "dir"));
        let child_item = Arc::new(InputItem::new("file:///dir/ep1.mkv", "ep1.mkv"));
        let mut root_node = InputItemNode::new(Arc::clone(&root_item));
        root_node.children.push(InputItemNode::new(child_item));

        let media = libvlc_media_new_from_input_item(root_item);
        libvlc_media_add_subtree(&media, &root_node);
        let subitems = media.subitems.lock().unwrap();
        assert_eq!(subitems.as_ref().map(|l| l.len()), Some(1));
    }
}
