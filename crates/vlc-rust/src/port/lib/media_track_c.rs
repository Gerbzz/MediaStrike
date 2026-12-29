//! Pure-Rust port of `videolan/vlc` `lib/media_track.c` (LibVLC API media track).
//!
//! Upstream provenance:
//! - Source file: `lib/media_track.c` (alongside interface types from
//!   `include/vlc/libvlc_media_track.h`, `include/vlc/libvlc_video.h`,
//!   `lib/media_internal.h`, `include/vlc_es.h`, `include/vlc_viewpoint.h`)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::sync::Arc;

use crate::prelude::*;

/// Default viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Orientation constants mirroring `video_orientation_t` in `vlc_es.h`.
pub const ORIENT_TOP_LEFT: u32 = 0;
pub const ORIENT_TOP_RIGHT: u32 = 1;
pub const ORIENT_BOTTOM_LEFT: u32 = 2;
pub const ORIENT_BOTTOM_RIGHT: u32 = 3;
pub const ORIENT_LEFT_TOP: u32 = 4;
pub const ORIENT_LEFT_BOTTOM: u32 = 5;
pub const ORIENT_RIGHT_TOP: u32 = 6;
pub const ORIENT_RIGHT_BOTTOM: u32 = 7;

/// Projection constants mirroring `video_projection_mode_t` in `vlc_es.h`.
pub const PROJECTION_MODE_RECTANGULAR: u32 = 0;
pub const PROJECTION_MODE_EQUIRECTANGULAR: u32 = 1;
pub const PROJECTION_MODE_CUBEMAP_LAYOUT_STANDARD: u32 = 0x100;

/// Multiview constants mirroring `video_multiview_mode_t` in `vlc_es.h`.
pub const MULTIVIEW_2D: u32 = 0;
pub const MULTIVIEW_STEREO_SBS: u32 = 1;
pub const MULTIVIEW_STEREO_TB: u32 = 2;
pub const MULTIVIEW_STEREO_ROW: u32 = 3;
pub const MULTIVIEW_STEREO_COL: u32 = 4;
pub const MULTIVIEW_STEREO_FRAME: u32 = 5;
pub const MULTIVIEW_STEREO_CHECKERBOARD: u32 = 6;

/// LibVLC track category (`libvlc_track_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum libvlc_track_type_t {
    #[default]
    libvlc_track_unknown = -1,
    libvlc_track_audio = 0,
    libvlc_track_video = 1,
    libvlc_track_text = 2,
}

/// Video orientation (`libvlc_video_orient_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum libvlc_video_orient_t {
    #[default]
    libvlc_video_orient_top_left = ORIENT_TOP_LEFT,
    libvlc_video_orient_top_right = ORIENT_TOP_RIGHT,
    libvlc_video_orient_bottom_left = ORIENT_BOTTOM_LEFT,
    libvlc_video_orient_bottom_right = ORIENT_BOTTOM_RIGHT,
    libvlc_video_orient_left_top = ORIENT_LEFT_TOP,
    libvlc_video_orient_left_bottom = ORIENT_LEFT_BOTTOM,
    libvlc_video_orient_right_top = ORIENT_RIGHT_TOP,
    libvlc_video_orient_right_bottom = ORIENT_RIGHT_BOTTOM,
}

impl TryFrom<u32> for libvlc_video_orient_t {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            ORIENT_TOP_LEFT => Ok(Self::libvlc_video_orient_top_left),
            ORIENT_TOP_RIGHT => Ok(Self::libvlc_video_orient_top_right),
            ORIENT_BOTTOM_LEFT => Ok(Self::libvlc_video_orient_bottom_left),
            ORIENT_BOTTOM_RIGHT => Ok(Self::libvlc_video_orient_bottom_right),
            ORIENT_LEFT_TOP => Ok(Self::libvlc_video_orient_left_top),
            ORIENT_LEFT_BOTTOM => Ok(Self::libvlc_video_orient_left_bottom),
            ORIENT_RIGHT_TOP => Ok(Self::libvlc_video_orient_right_top),
            ORIENT_RIGHT_BOTTOM => Ok(Self::libvlc_video_orient_right_bottom),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid video orientation: {value}"
            ))),
        }
    }
}

/// Video projection (`libvlc_video_projection_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum libvlc_video_projection_t {
    #[default]
    libvlc_video_projection_rectangular = PROJECTION_MODE_RECTANGULAR,
    libvlc_video_projection_equirectangular = PROJECTION_MODE_EQUIRECTANGULAR,
    libvlc_video_projection_cubemap_layout_standard = PROJECTION_MODE_CUBEMAP_LAYOUT_STANDARD,
}

impl TryFrom<u32> for libvlc_video_projection_t {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            PROJECTION_MODE_RECTANGULAR => Ok(Self::libvlc_video_projection_rectangular),
            PROJECTION_MODE_EQUIRECTANGULAR => Ok(Self::libvlc_video_projection_equirectangular),
            PROJECTION_MODE_CUBEMAP_LAYOUT_STANDARD => {
                Ok(Self::libvlc_video_projection_cubemap_layout_standard)
            }
            _ => Err(VlcError::InvalidArg(format!(
                "invalid video projection mode: {value}"
            ))),
        }
    }
}

/// Video stereoscopy / multiview mode (`libvlc_video_multiview_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum libvlc_video_multiview_t {
    #[default]
    libvlc_video_multiview_2d = MULTIVIEW_2D,
    libvlc_video_multiview_stereo_sbs = MULTIVIEW_STEREO_SBS,
    libvlc_video_multiview_stereo_tb = MULTIVIEW_STEREO_TB,
    libvlc_video_multiview_stereo_row = MULTIVIEW_STEREO_ROW,
    libvlc_video_multiview_stereo_col = MULTIVIEW_STEREO_COL,
    libvlc_video_multiview_stereo_frame = MULTIVIEW_STEREO_FRAME,
    libvlc_video_multiview_stereo_checkerboard = MULTIVIEW_STEREO_CHECKERBOARD,
}

impl TryFrom<u32> for libvlc_video_multiview_t {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            MULTIVIEW_2D => Ok(Self::libvlc_video_multiview_2d),
            MULTIVIEW_STEREO_SBS => Ok(Self::libvlc_video_multiview_stereo_sbs),
            MULTIVIEW_STEREO_TB => Ok(Self::libvlc_video_multiview_stereo_tb),
            MULTIVIEW_STEREO_ROW => Ok(Self::libvlc_video_multiview_stereo_row),
            MULTIVIEW_STEREO_COL => Ok(Self::libvlc_video_multiview_stereo_col),
            MULTIVIEW_STEREO_FRAME => Ok(Self::libvlc_video_multiview_stereo_frame),
            MULTIVIEW_STEREO_CHECKERBOARD => Ok(Self::libvlc_video_multiview_stereo_checkerboard),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid video multiview mode: {value}"
            ))),
        }
    }
}

/// Core viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct vlc_viewpoint_t {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for vlc_viewpoint_t {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// Extract Euler angles `(yaw, pitch, roll)` from a `vlc_viewpoint_t` (`vlc_viewpoint_to_euler`).
pub const fn vlc_viewpoint_to_euler(vp: &vlc_viewpoint_t) -> (f32, f32, f32) {
    (vp.yaw, vp.pitch, vp.roll)
}

/// LibVLC video viewpoint (`libvlc_video_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct libvlc_video_viewpoint_t {
    pub f_yaw: f32,
    pub f_pitch: f32,
    pub f_roll: f32,
    pub f_field_of_view: f32,
}

impl Default for libvlc_video_viewpoint_t {
    fn default() -> Self {
        Self {
            f_yaw: 0.0,
            f_pitch: 0.0,
            f_roll: 0.0,
            f_field_of_view: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// LibVLC audio track descriptor (`libvlc_audio_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct libvlc_audio_track_t {
    pub i_channels: u32,
    pub i_rate: u32,
}

/// LibVLC video track descriptor (`libvlc_video_track_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct libvlc_video_track_t {
    pub i_height: u32,
    pub i_width: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate_num: u32,
    pub i_frame_rate_den: u32,
    pub i_orientation: libvlc_video_orient_t,
    pub i_projection: libvlc_video_projection_t,
    pub pose: libvlc_video_viewpoint_t,
    pub i_multiview: libvlc_video_multiview_t,
}

/// LibVLC subtitle track descriptor (`libvlc_subtitle_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct libvlc_subtitle_track_t {
    pub psz_encoding: Option<String>,
}

/// Category-specific payload mirroring `union libvlc_media_track_data` in `libvlc_media_track_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum libvlc_media_track_data_t {
    #[default]
    None,
    Audio(libvlc_audio_track_t),
    Video(libvlc_video_track_t),
    Subtitle(libvlc_subtitle_track_t),
}

/// Public LibVLC media track descriptor (`libvlc_media_track_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct libvlc_media_track_t {
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_type: libvlc_track_type_t,
    pub i_profile: i32,
    pub i_level: i32,
    pub u: libvlc_media_track_data_t,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub psz_id: Option<String>,
    pub id_stable: bool,
    pub psz_name: Option<String>,
    pub selected: bool,
}

impl libvlc_media_track_t {
    /// Returns the audio track details if `i_type == libvlc_track_audio`.
    pub fn audio(&self) -> Option<&libvlc_audio_track_t> {
        match &self.u {
            libvlc_media_track_data_t::Audio(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the video track details if `i_type == libvlc_track_video`.
    pub fn video(&self) -> Option<&libvlc_video_track_t> {
        match &self.u {
            libvlc_media_track_data_t::Video(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the subtitle track details if `i_type == libvlc_track_text`.
    pub fn subtitle(&self) -> Option<&libvlc_subtitle_track_t> {
        match &self.u {
            libvlc_media_track_data_t::Subtitle(s) => Some(s),
            _ => None,
        }
    }
}

/// Core video format subset used by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct video_format_t {
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub orientation: u32,
    pub projection_mode: u32,
    pub pose: vlc_viewpoint_t,
    pub multiview_mode: u32,
}

/// Core audio format subset used by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct audio_format_t {
    pub i_channels: u8,
    pub i_rate: u32,
}

/// Core subtitle format subset used by `libvlc_media_trackpriv_from_es`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct subs_format_t {
    pub psz_encoding: Option<String>,
}

/// Core elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct es_format_t {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_profile: i32,
    pub i_level: i32,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub video: video_format_t,
    pub audio: audio_format_t,
    pub subs: subs_format_t,
}

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct vlc_es_id_t {
    pub input_id: i32,
    pub cat: EsCategory,
    pub str_id: String,
    pub str_id_stable: bool,
}

impl vlc_es_id_t {
    pub fn new(
        input_id: i32,
        cat: EsCategory,
        str_id: impl Into<String>,
        str_id_stable: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            input_id,
            cat,
            str_id: str_id.into(),
            str_id_stable,
        })
    }
}

/// Hold an ES identifier (`vlc_es_id_Hold`).
pub fn vlc_es_id_Hold(es_id: &Arc<vlc_es_id_t>) -> Arc<vlc_es_id_t> {
    Arc::clone(es_id)
}

/// Release an ES identifier (`vlc_es_id_Release`).
pub fn vlc_es_id_Release(es_id: Arc<vlc_es_id_t>) {
    drop(es_id);
}

/// Get the string identifier (`vlc_es_id_GetStrId`).
pub fn vlc_es_id_GetStrId(es_id: &vlc_es_id_t) -> &str {
    &es_id.str_id
}

/// Return whether the string identifier is stable (`vlc_es_id_IsStrIdStable`).
pub fn vlc_es_id_IsStrIdStable(es_id: &vlc_es_id_t) -> bool {
    es_id.str_id_stable
}

/// Input item ES entry (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct input_item_es {
    pub es: es_format_t,
    pub id: String,
    pub id_stable: bool,
}

/// Input item track source (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct input_item_t {
    pub es_vec: Vec<input_item_es>,
}

/// Player track entry (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq)]
pub struct vlc_player_track {
    pub es_id: Arc<vlc_es_id_t>,
    pub name: String,
    pub fmt: es_format_t,
    pub selected: bool,
}

/// Player track container (`vlc_player_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct vlc_player_t {
    pub tracks: Vec<vlc_player_track>,
}

impl vlc_player_t {
    /// Returns the number of tracks matching `cat` (`vlc_player_GetTrackCount`).
    pub fn get_track_count(&self, cat: EsCategory) -> usize {
        self.tracks.iter().filter(|t| t.fmt.i_cat == cat).count()
    }

    /// Returns the `index`-th track in category `cat` (`vlc_player_GetTrackAt`).
    pub fn get_track_at(&self, cat: EsCategory, index: usize) -> Option<&vlc_player_track> {
        self.tracks
            .iter()
            .filter(|t| t.fmt.i_cat == cat)
            .nth(index)
    }
}

/// Convert `libvlc_track_type_t` to `EsCategory` (`libvlc_track_type_to_escat`).
pub const fn libvlc_track_type_to_escat(i_type: libvlc_track_type_t) -> EsCategory {
    match i_type {
        libvlc_track_type_t::libvlc_track_audio => EsCategory::Audio,
        libvlc_track_type_t::libvlc_track_video => EsCategory::Video,
        libvlc_track_type_t::libvlc_track_text => EsCategory::Spu,
        libvlc_track_type_t::libvlc_track_unknown => EsCategory::Unknown,
    }
}

/// Convert `EsCategory` to `libvlc_track_type_t`.
pub const fn libvlc_track_type_from_escat(cat: EsCategory) -> libvlc_track_type_t {
    match cat {
        EsCategory::Audio => libvlc_track_type_t::libvlc_track_audio,
        EsCategory::Video => libvlc_track_type_t::libvlc_track_video,
        EsCategory::Spu => libvlc_track_type_t::libvlc_track_text,
        EsCategory::Unknown | EsCategory::Data => libvlc_track_type_t::libvlc_track_unknown,
    }
}

/// Internal refcounted track wrapper (`libvlc_media_trackpriv_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct libvlc_media_trackpriv_t {
    pub t: libvlc_media_track_t,
    pub es_id: Option<Arc<vlc_es_id_t>>,
    pub item_str_id: Option<String>,
}

/// List of retained media tracks (`libvlc_media_tracklist_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct libvlc_media_tracklist_t {
    tracks: Vec<Arc<libvlc_media_trackpriv_t>>,
}

/// Populate `trackpriv` from an elementary stream format (`libvlc_media_trackpriv_from_es`).
pub fn libvlc_media_trackpriv_from_es(
    trackpriv: &mut libvlc_media_trackpriv_t,
    es: &es_format_t,
) -> VlcResult<()> {
    let track = &mut trackpriv.t;

    track.i_codec = es.i_codec;
    track.i_original_fourcc = es.i_original_fourcc;
    track.i_id = es.i_id;

    track.i_profile = es.i_profile;
    track.i_level = es.i_level;

    track.i_bitrate = es.i_bitrate;
    track.psz_language = es.psz_language.clone();
    track.psz_description = es.psz_description.clone();
    track.psz_id = None;
    track.id_stable = false;
    track.psz_name = None;
    track.selected = false;

    match es.i_cat {
        EsCategory::Unknown | EsCategory::Data => {
            track.i_type = libvlc_track_type_t::libvlc_track_unknown;
            track.u = libvlc_media_track_data_t::None;
        }
        EsCategory::Video => {
            let i_orientation = libvlc_video_orient_t::try_from(es.video.orientation)?;
            let i_projection = libvlc_video_projection_t::try_from(es.video.projection_mode)?;
            let i_multiview = libvlc_video_multiview_t::try_from(es.video.multiview_mode)?;
            let (f_yaw, f_pitch, f_roll) = vlc_viewpoint_to_euler(&es.video.pose);

            track.i_type = libvlc_track_type_t::libvlc_track_video;
            track.u = libvlc_media_track_data_t::Video(libvlc_video_track_t {
                i_height: es.video.i_visible_height,
                i_width: es.video.i_visible_width,
                i_sar_num: es.video.i_sar_num,
                i_sar_den: es.video.i_sar_den,
                i_frame_rate_num: es.video.i_frame_rate,
                i_frame_rate_den: es.video.i_frame_rate_base,
                i_orientation,
                i_projection,
                pose: libvlc_video_viewpoint_t {
                    f_yaw,
                    f_pitch,
                    f_roll,
                    f_field_of_view: es.video.pose.fov,
                },
                i_multiview,
            });
        }
        EsCategory::Audio => {
            track.i_type = libvlc_track_type_t::libvlc_track_audio;
            track.u = libvlc_media_track_data_t::Audio(libvlc_audio_track_t {
                i_channels: u32::from(es.audio.i_channels),
                i_rate: es.audio.i_rate,
            });
        }
        EsCategory::Spu => {
            track.i_type = libvlc_track_type_t::libvlc_track_text;
            track.u = libvlc_media_track_data_t::Subtitle(libvlc_subtitle_track_t {
                psz_encoding: es.subs.psz_encoding.clone(),
            });
        }
    }

    Ok(())
}

fn libvlc_media_trackpriv_new() -> libvlc_media_trackpriv_t {
    libvlc_media_trackpriv_t {
        t: libvlc_media_track_t::default(),
        es_id: None,
        item_str_id: None,
    }
}

/// Clean owned fields of a track (`libvlc_media_track_clean`).
pub fn libvlc_media_track_clean(track: &mut libvlc_media_track_t) {
    track.psz_language = None;
    track.psz_description = None;
    track.psz_name = None;
    match &mut track.u {
        libvlc_media_track_data_t::Audio(_) => {}
        libvlc_media_track_data_t::Video(_) => {}
        libvlc_media_track_data_t::Subtitle(sub) => {
            sub.psz_encoding = None;
        }
        libvlc_media_track_data_t::None => {}
    }
}

/// Retain a single track reference (`libvlc_media_track_retain`).
pub fn libvlc_media_track_retain(
    track: &Arc<libvlc_media_trackpriv_t>,
) -> Arc<libvlc_media_trackpriv_t> {
    Arc::clone(track)
}

/// Release a single track reference (`libvlc_media_track_release`).
pub fn libvlc_media_track_release(track: Arc<libvlc_media_trackpriv_t>) {
    drop(track);
}

fn libvlc_media_tracklist_alloc(count: usize) -> VlcResult<libvlc_media_tracklist_t> {
    let ptr_bytes = count
        .checked_mul(std::mem::size_of::<Arc<libvlc_media_trackpriv_t>>())
        .ok_or(VlcError::NoMem)?;
    let _total_bytes = ptr_bytes
        .checked_add(std::mem::size_of::<libvlc_media_tracklist_t>())
        .ok_or(VlcError::NoMem)?;

    Ok(libvlc_media_tracklist_t {
        tracks: Vec::with_capacity(count),
    })
}

/// Build a tracklist of a specific type from an `input_item_t` (`libvlc_media_tracklist_from_item`).
pub fn libvlc_media_tracklist_from_item(
    item: &input_item_t,
    track_type: libvlc_track_type_t,
) -> VlcResult<libvlc_media_tracklist_t> {
    let cat = libvlc_track_type_to_escat(track_type);
    let count = item
        .es_vec
        .iter()
        .filter(|item_es| item_es.es.i_cat == cat)
        .count();

    let mut list = libvlc_media_tracklist_alloc(count)?;
    if count == 0 {
        return Ok(list);
    }

    for item_es in &item.es_vec {
        if item_es.es.i_cat == cat {
            let mut trackpriv = libvlc_media_trackpriv_new();
            libvlc_media_trackpriv_from_es(&mut trackpriv, &item_es.es)?;
            trackpriv.item_str_id = Some(item_es.id.clone());
            trackpriv.t.psz_id = trackpriv.item_str_id.clone();
            trackpriv.t.id_stable = item_es.id_stable;
            list.tracks.push(Arc::new(trackpriv));
        }
    }

    Ok(list)
}

fn libvlc_media_trackpriv_from_player_track(
    trackpriv: &mut libvlc_media_trackpriv_t,
    track: &vlc_player_track,
) -> VlcResult<()> {
    libvlc_media_trackpriv_from_es(trackpriv, &track.fmt)?;

    let held_id = vlc_es_id_Hold(&track.es_id);
    trackpriv.t.psz_id = Some(vlc_es_id_GetStrId(&held_id).to_string());
    trackpriv.t.id_stable = vlc_es_id_IsStrIdStable(&held_id);
    trackpriv.t.psz_name = Some(track.name.clone());
    trackpriv.t.selected = track.selected;
    trackpriv.es_id = Some(held_id);

    Ok(())
}

/// Create a retained track from a `vlc_player_track` (`libvlc_media_track_create_from_player_track`).
pub fn libvlc_media_track_create_from_player_track(
    track: &vlc_player_track,
) -> VlcResult<Arc<libvlc_media_trackpriv_t>> {
    let mut trackpriv = libvlc_media_trackpriv_new();
    libvlc_media_trackpriv_from_player_track(&mut trackpriv, track)?;
    Ok(Arc::new(trackpriv))
}

/// Build a tracklist from a `vlc_player_t` (`libvlc_media_tracklist_from_player`).
pub fn libvlc_media_tracklist_from_player(
    player: &vlc_player_t,
    track_type: libvlc_track_type_t,
    selected: bool,
) -> VlcResult<libvlc_media_tracklist_t> {
    let cat = libvlc_track_type_to_escat(track_type);
    let total_count = player.get_track_count(cat);

    let count = if selected {
        let mut selected_count = 0usize;
        for i in 0..total_count {
            let track = player
                .get_track_at(cat, i)
                .ok_or_else(|| VlcError::InvalidArg("missing player track".into()))?;
            if track.selected {
                selected_count += 1;
            }
        }
        selected_count
    } else {
        total_count
    };

    let mut list = libvlc_media_tracklist_alloc(count)?;
    if count == 0 {
        return Ok(list);
    }

    for i in 0..total_count {
        let track = player
            .get_track_at(cat, i)
            .ok_or_else(|| VlcError::InvalidArg("missing player track".into()))?;
        if selected && !track.selected {
            continue;
        }
        let mut trackpriv = libvlc_media_trackpriv_new();
        libvlc_media_trackpriv_from_player_track(&mut trackpriv, track)?;
        list.tracks.push(Arc::new(trackpriv));
    }

    Ok(list)
}

/// Get the number of tracks in a tracklist (`libvlc_media_tracklist_count`).
pub fn libvlc_media_tracklist_count(list: &libvlc_media_tracklist_t) -> usize {
    list.tracks.len()
}

/// Get a track at a specific index (`libvlc_media_tracklist_at`).
pub fn libvlc_media_tracklist_at(
    list: &libvlc_media_tracklist_t,
    idx: usize,
) -> Option<&libvlc_media_track_t> {
    list.tracks.get(idx).map(|trackpriv| &trackpriv.t)
}

/// Get a retained track handle at a specific index so it can outlive the tracklist.
pub fn libvlc_media_tracklist_priv_at(
    list: &libvlc_media_tracklist_t,
    idx: usize,
) -> Option<Arc<libvlc_media_trackpriv_t>> {
    list.tracks.get(idx).map(libvlc_media_track_retain)
}

/// Release a tracklist and all track references it owns (`libvlc_media_tracklist_delete`).
pub fn libvlc_media_tracklist_delete(list: libvlc_media_tracklist_t) {
    drop(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_es() -> es_format_t {
        es_format_t {
            i_cat: EsCategory::Video,
            i_codec: VlcFourcc::from_bytes(*b"H264"),
            i_original_fourcc: VlcFourcc::from_bytes(*b"avc1"),
            i_id: 1,
            i_profile: 100,
            i_level: 41,
            i_bitrate: 4_500_000,
            psz_language: Some("eng".into()),
            psz_description: Some("Main Video".into()),
            video: video_format_t {
                i_visible_width: 1920,
                i_visible_height: 1080,
                i_sar_num: 1,
                i_sar_den: 1,
                i_frame_rate: 60000,
                i_frame_rate_base: 1001,
                orientation: ORIENT_RIGHT_TOP,
                projection_mode: PROJECTION_MODE_EQUIRECTANGULAR,
                pose: vlc_viewpoint_t {
                    yaw: 15.0,
                    pitch: -5.0,
                    roll: 2.5,
                    fov: 90.0,
                },
                multiview_mode: MULTIVIEW_STEREO_SBS,
            },
            ..Default::default()
        }
    }

    #[test]
    fn test_track_type_to_escat_mapping() {
        assert_eq!(
            libvlc_track_type_to_escat(libvlc_track_type_t::libvlc_track_audio),
            EsCategory::Audio
        );
        assert_eq!(
            libvlc_track_type_to_escat(libvlc_track_type_t::libvlc_track_video),
            EsCategory::Video
        );
        assert_eq!(
            libvlc_track_type_to_escat(libvlc_track_type_t::libvlc_track_text),
            EsCategory::Spu
        );
        assert_eq!(
            libvlc_track_type_to_escat(libvlc_track_type_t::libvlc_track_unknown),
            EsCategory::Unknown
        );
        assert_eq!(
            libvlc_track_type_from_escat(EsCategory::Spu),
            libvlc_track_type_t::libvlc_track_text
        );
        assert_eq!(
            libvlc_track_type_from_escat(EsCategory::Data),
            libvlc_track_type_t::libvlc_track_unknown
        );
    }

    #[test]
    fn test_tracklist_from_item_filters_and_copies_fields() {
        let item = input_item_t {
            es_vec: vec![
                input_item_es {
                    es: sample_video_es(),
                    id: "video/0".into(),
                    id_stable: true,
                },
                input_item_es {
                    es: es_format_t {
                        i_cat: EsCategory::Audio,
                        i_codec: VlcFourcc::from_bytes(*b"mp4a"),
                        i_id: 2,
                        i_bitrate: 192_000,
                        psz_language: Some("fra".into()),
                        audio: audio_format_t {
                            i_channels: 6,
                            i_rate: 48_000,
                        },
                        ..Default::default()
                    },
                    id: "audio/1".into(),
                    id_stable: false,
                },
                input_item_es {
                    es: es_format_t {
                        i_cat: EsCategory::Spu,
                        i_codec: VlcFourcc::from_bytes(*b"subt"),
                        i_id: 3,
                        subs: subs_format_t {
                            psz_encoding: Some("UTF-8".into()),
                        },
                        ..Default::default()
                    },
                    id: "spu/2".into(),
                    id_stable: true,
                },
            ],
        };

        let vlist =
            libvlc_media_tracklist_from_item(&item, libvlc_track_type_t::libvlc_track_video)
                .unwrap();
        assert_eq!(libvlc_media_tracklist_count(&vlist), 1);
        let vt = libvlc_media_tracklist_at(&vlist, 0).unwrap();
        assert_eq!(vt.i_type, libvlc_track_type_t::libvlc_track_video);
        assert_eq!(vt.psz_id.as_deref(), Some("video/0"));
        assert!(vt.id_stable);
        assert_eq!(vt.psz_language.as_deref(), Some("eng"));
        assert_eq!(vt.psz_description.as_deref(), Some("Main Video"));
        let v = vt.video().unwrap();
        assert_eq!(v.i_width, 1920);
        assert_eq!(v.i_height, 1080);
        assert_eq!(v.i_frame_rate_num, 60000);
        assert_eq!(v.i_frame_rate_den, 1001);
        assert_eq!(
            v.i_orientation,
            libvlc_video_orient_t::libvlc_video_orient_right_top
        );
        assert_eq!(
            v.i_projection,
            libvlc_video_projection_t::libvlc_video_projection_equirectangular
        );
        assert_eq!(v.pose.f_yaw, 15.0);
        assert_eq!(v.pose.f_pitch, -5.0);
        assert_eq!(v.pose.f_roll, 2.5);
        assert_eq!(v.pose.f_field_of_view, 90.0);
        assert_eq!(
            v.i_multiview,
            libvlc_video_multiview_t::libvlc_video_multiview_stereo_sbs
        );

        let alist =
            libvlc_media_tracklist_from_item(&item, libvlc_track_type_t::libvlc_track_audio)
                .unwrap();
        assert_eq!(libvlc_media_tracklist_count(&alist), 1);
        let a = libvlc_media_tracklist_at(&alist, 0)
            .unwrap()
            .audio()
            .unwrap();
        assert_eq!(a.i_channels, 6);
        assert_eq!(a.i_rate, 48_000);

        let slist =
            libvlc_media_tracklist_from_item(&item, libvlc_track_type_t::libvlc_track_text)
                .unwrap();
        assert_eq!(libvlc_media_tracklist_count(&slist), 1);
        let s = libvlc_media_tracklist_at(&slist, 0)
            .unwrap()
            .subtitle()
            .unwrap();
        assert_eq!(s.psz_encoding.as_deref(), Some("UTF-8"));
    }

    #[test]
    fn test_track_from_player_and_selected_filtering() {
        let es1 = vlc_es_id_t::new(1, EsCategory::Audio, "audio/1", true);
        let es2 = vlc_es_id_t::new(2, EsCategory::Audio, "audio/2", false);
        let player = vlc_player_t {
            tracks: vec![
                vlc_player_track {
                    es_id: Arc::clone(&es1),
                    name: "Track 1 - English".into(),
                    fmt: es_format_t {
                        i_cat: EsCategory::Audio,
                        i_codec: VlcFourcc::from_bytes(*b"a52 "),
                        audio: audio_format_t {
                            i_channels: 2,
                            i_rate: 44_100,
                        },
                        ..Default::default()
                    },
                    selected: false,
                },
                vlc_player_track {
                    es_id: Arc::clone(&es2),
                    name: "Track 2 - Director".into(),
                    fmt: es_format_t {
                        i_cat: EsCategory::Audio,
                        i_codec: VlcFourcc::from_bytes(*b"opus"),
                        audio: audio_format_t {
                            i_channels: 2,
                            i_rate: 48_000,
                        },
                        ..Default::default()
                    },
                    selected: true,
                },
            ],
        };

        let all = libvlc_media_tracklist_from_player(
            &player,
            libvlc_track_type_t::libvlc_track_audio,
            false,
        )
        .unwrap();
        assert_eq!(libvlc_media_tracklist_count(&all), 2);

        let only_selected = libvlc_media_tracklist_from_player(
            &player,
            libvlc_track_type_t::libvlc_track_audio,
            true,
        )
        .unwrap();
        assert_eq!(libvlc_media_tracklist_count(&only_selected), 1);
        let t = libvlc_media_tracklist_at(&only_selected, 0).unwrap();
        assert_eq!(t.psz_id.as_deref(), Some("audio/2"));
        assert!(!t.id_stable);
        assert_eq!(t.psz_name.as_deref(), Some("Track 2 - Director"));
        assert!(t.selected);

        let single = libvlc_media_track_create_from_player_track(&player.tracks[0]).unwrap();
        assert_eq!(single.t.psz_id.as_deref(), Some("audio/1"));
        assert!(single.t.id_stable);
        assert!(!single.t.selected);
        // `es1` is held by `es1`, `player.tracks[0]`, `all.tracks[0]`, and `single`.
        assert_eq!(Arc::strong_count(&es1), 4);
        libvlc_media_track_release(single);
        assert_eq!(Arc::strong_count(&es1), 3);
        libvlc_media_tracklist_delete(all);
        assert_eq!(Arc::strong_count(&es1), 2);
    }

    #[test]
    fn test_track_retain_outlives_tracklist_delete() {
        let item = input_item_t {
            es_vec: vec![input_item_es {
                es: es_format_t {
                    i_cat: EsCategory::Audio,
                    i_codec: VlcFourcc::from_bytes(*b"flac"),
                    audio: audio_format_t {
                        i_channels: 2,
                        i_rate: 96_000,
                    },
                    ..Default::default()
                },
                id: "audio/0".into(),
                id_stable: true,
            }],
        };

        let list = libvlc_media_tracklist_from_item(&item, libvlc_track_type_t::libvlc_track_audio)
            .unwrap();
        let held = libvlc_media_tracklist_priv_at(&list, 0).unwrap();
        assert_eq!(Arc::strong_count(&held), 2);

        libvlc_media_tracklist_delete(list);
        assert_eq!(Arc::strong_count(&held), 1);
        assert_eq!(held.t.psz_id.as_deref(), Some("audio/0"));
        assert_eq!(held.t.audio().unwrap().i_rate, 96_000);

        libvlc_media_track_release(held);
    }

    #[test]
    fn test_tracklist_alloc_overflow_and_invalid_video_enums() {
        assert_eq!(
            libvlc_media_tracklist_alloc(usize::MAX),
            Err(VlcError::NoMem)
        );

        let mut bad_es = sample_video_es();
        bad_es.video.orientation = 99;
        let mut priv_track = libvlc_media_trackpriv_new();
        assert!(matches!(
            libvlc_media_trackpriv_from_es(&mut priv_track, &bad_es),
            Err(VlcError::InvalidArg(_))
        ));

        bad_es = sample_video_es();
        bad_es.video.projection_mode = 2;
        assert!(matches!(
            libvlc_media_trackpriv_from_es(&mut priv_track, &bad_es),
            Err(VlcError::InvalidArg(_))
        ));

        bad_es = sample_video_es();
        bad_es.video.multiview_mode = 42;
        assert!(matches!(
            libvlc_media_trackpriv_from_es(&mut priv_track, &bad_es),
            Err(VlcError::InvalidArg(_))
        ));

        let empty = libvlc_media_tracklist_alloc(0).unwrap();
        assert_eq!(libvlc_media_tracklist_count(&empty), 0);
        assert!(libvlc_media_tracklist_at(&empty, 0).is_none());
    }
}
