//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media_track.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_media_track.h` (LibVLC external media track API)
//! - Copyright (C) 1998-2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides safe, idiomatic Rust representations of `libvlc_track_type_t`,
//! `libvlc_audio_track_t`, `libvlc_video_viewpoint_t`, `libvlc_video_track_t`,
//! `libvlc_subtitle_track_t`, `libvlc_media_track_t`, and `libvlc_media_tracklist_t`,
//! together with reference-counted track retention/release and bounds-checked
//! tracklist accessors.

use std::sync::Arc;

use crate::prelude::*;

/// Default vertical field of view in degrees for [`LibvlcVideoViewpoint`].
pub const LIBVLC_VIDEO_VIEWPOINT_DEFAULT_FOV: f32 = 80.0;

/// Media track category (`libvlc_track_type_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcTrackType {
    /// Unknown or non-AV/subtitle elementary stream (`libvlc_track_unknown = -1`).
    #[default]
    Unknown = -1,
    /// Audio track (`libvlc_track_audio = 0`).
    Audio = 0,
    /// Video track (`libvlc_track_video = 1`).
    Video = 1,
    /// Subtitle / text track (`libvlc_track_text = 2`).
    Text = 2,
}

impl LibvlcTrackType {
    /// Convert from the raw C `libvlc_track_type_t` integer discriminant.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            -1 => Some(Self::Unknown),
            0 => Some(Self::Audio),
            1 => Some(Self::Video),
            2 => Some(Self::Text),
            _ => None,
        }
    }

    /// Return the raw C `libvlc_track_type_t` integer discriminant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Map to the core VLC elementary stream category (`EsCategory`).
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Unknown => EsCategory::Unknown,
            Self::Audio => EsCategory::Audio,
            Self::Video => EsCategory::Video,
            Self::Text => EsCategory::Spu,
        }
    }

    /// Map from a core VLC elementary stream category (`EsCategory`).
    pub const fn from_es_category(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Audio => Self::Audio,
            EsCategory::Video => Self::Video,
            EsCategory::Spu => Self::Text,
            EsCategory::Unknown | EsCategory::Data => Self::Unknown,
        }
    }
}

impl TryFrom<i32> for LibvlcTrackType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown libvlc_track_type_t: {value}")))
    }
}

impl From<EsCategory> for LibvlcTrackType {
    fn from(cat: EsCategory) -> Self {
        Self::from_es_category(cat)
    }
}

impl From<LibvlcTrackType> for EsCategory {
    fn from(track_type: LibvlcTrackType) -> Self {
        track_type.to_es_category()
    }
}

/// Video orientation (`libvlc_video_orient_t` from `libvlc_video.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoOrient {
    /// Normal. Top line represents top, left column left.
    #[default]
    TopLeft = 0,
    /// Flipped horizontally.
    TopRight = 1,
    /// Flipped vertically.
    BottomLeft = 2,
    /// Rotated 180 degrees.
    BottomRight = 3,
    /// Transposed.
    LeftTop = 4,
    /// Rotated 90 degrees clockwise (or 270 anti-clockwise).
    LeftBottom = 5,
    /// Rotated 90 degrees anti-clockwise.
    RightTop = 6,
    /// Anti-transposed.
    RightBottom = 7,
}

impl LibvlcVideoOrient {
    /// Convert from the raw C `libvlc_video_orient_t` integer value.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::LeftBottom),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }
}

impl TryFrom<u32> for LibvlcVideoOrient {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown libvlc_video_orient_t: {value}")))
    }
}

/// Video spherical/cubemap projection (`libvlc_video_projection_t` from `libvlc_video.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoProjection {
    /// Standard planar rectangular video.
    #[default]
    Rectangular = 0,
    /// 360-degree spherical equirectangular projection.
    Equirectangular = 1,
    /// Standard cubemap layout (`0x100`).
    CubemapLayoutStandard = 0x100,
}

impl LibvlcVideoProjection {
    /// Convert from the raw C `libvlc_video_projection_t` integer value.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            0x100 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }
}

impl TryFrom<u32> for LibvlcVideoProjection {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown libvlc_video_projection_t: {value}"))
        })
    }
}

/// Video stereoscopic multiview mode (`libvlc_video_multiview_t` from `libvlc_video.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoMultiview {
    /// No stereoscopy: 2D picture.
    #[default]
    Mode2d = 0,
    /// Side-by-side stereo.
    StereoSbs = 1,
    /// Top-bottom stereo.
    StereoTb = 2,
    /// Row-sequential stereo.
    StereoRow = 3,
    /// Column-sequential stereo.
    StereoCol = 4,
    /// Frame-sequential stereo.
    StereoFrame = 5,
    /// Checkerboard pattern stereo.
    StereoCheckerboard = 6,
}

impl LibvlcVideoMultiview {
    /// Convert from the raw C `libvlc_video_multiview_t` integer value.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Mode2d),
            1 => Some(Self::StereoSbs),
            2 => Some(Self::StereoTb),
            3 => Some(Self::StereoRow),
            4 => Some(Self::StereoCol),
            5 => Some(Self::StereoFrame),
            6 => Some(Self::StereoCheckerboard),
            _ => None,
        }
    }
}

impl TryFrom<u32> for LibvlcVideoMultiview {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown libvlc_video_multiview_t: {value}"))
        })
    }
}

/// Audio track properties (`libvlc_audio_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcAudioTrack {
    /// Number of audio channels (`i_channels`).
    pub channels: u32,
    /// Audio sample rate in Hz (`i_rate`).
    pub rate: u32,
}

impl LibvlcAudioTrack {
    /// Create a new audio track descriptor.
    pub const fn new(channels: u32, rate: u32) -> Self {
        Self { channels, rate }
    }
}

/// 360/VR video viewpoint (`libvlc_video_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcVideoViewpoint {
    /// Viewpoint yaw in degrees, in `]-180; 180]` (`f_yaw`).
    pub yaw: f32,
    /// Viewpoint pitch in degrees, in `]-90; 90]` (`f_pitch`).
    pub pitch: f32,
    /// Viewpoint roll in degrees, in `]-180; 180]` (`f_roll`).
    pub roll: f32,
    /// Field of view in degrees, in `]0; 180[` (default `80.0`, `f_field_of_view`).
    pub field_of_view: f32,
}

impl Default for LibvlcVideoViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            field_of_view: LIBVLC_VIDEO_VIEWPOINT_DEFAULT_FOV,
        }
    }
}

impl LibvlcVideoViewpoint {
    /// Create a viewpoint initialized to `(0, 0, 0)` orientation and `80.0` deg FOV.
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            field_of_view: LIBVLC_VIDEO_VIEWPOINT_DEFAULT_FOV,
        }
    }

    /// Create a viewpoint with explicit angles and field of view.
    pub const fn with_angles(yaw: f32, pitch: f32, roll: f32, field_of_view: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            field_of_view,
        }
    }

    /// Check whether all viewpoint components are finite and within the LibVLC documented ranges:
    /// - `yaw` in `]-180, 180]`
    /// - `pitch` in `]-90, 90]`
    /// - `roll` in `]-180, 180]`
    /// - `field_of_view` in `]0, 180[`
    pub fn is_valid(&self) -> bool {
        self.yaw.is_finite()
            && self.yaw > -180.0
            && self.yaw <= 180.0
            && self.pitch.is_finite()
            && self.pitch > -90.0
            && self.pitch <= 90.0
            && self.roll.is_finite()
            && self.roll > -180.0
            && self.roll <= 180.0
            && self.field_of_view.is_finite()
            && self.field_of_view > 0.0
            && self.field_of_view < 180.0
    }
}

/// Video track properties (`libvlc_video_track_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcVideoTrack {
    /// Video height in pixels (`i_height`).
    pub height: u32,
    /// Video width in pixels (`i_width`).
    pub width: u32,
    /// Sample aspect ratio numerator (`i_sar_num`).
    pub sar_num: u32,
    /// Sample aspect ratio denominator (`i_sar_den`).
    pub sar_den: u32,
    /// Frame rate numerator (`i_frame_rate_num`).
    pub frame_rate_num: u32,
    /// Frame rate denominator (`i_frame_rate_den`).
    pub frame_rate_den: u32,
    /// Display orientation (`i_orientation`).
    pub orientation: LibvlcVideoOrient,
    /// Spherical/planar projection (`i_projection`).
    pub projection: LibvlcVideoProjection,
    /// Initial view point (`pose`).
    pub pose: LibvlcVideoViewpoint,
    /// Stereoscopic multiview layout (`i_multiview`).
    pub multiview: LibvlcVideoMultiview,
}

impl LibvlcVideoTrack {
    /// Sample aspect ratio as a [`VlcRational`].
    pub const fn sar(&self) -> VlcRational {
        VlcRational::new(self.sar_num, self.sar_den)
    }

    /// Frame rate as a [`VlcRational`].
    pub const fn frame_rate(&self) -> VlcRational {
        VlcRational::new(self.frame_rate_num, self.frame_rate_den)
    }
}

/// Subtitle / text track properties (`libvlc_subtitle_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcSubtitleTrack {
    /// Character encoding name (`psz_encoding`), if specified.
    pub encoding: Option<String>,
}

impl LibvlcSubtitleTrack {
    /// Create a new subtitle track descriptor.
    pub fn new(encoding: Option<impl Into<String>>) -> Self {
        Self {
            encoding: encoding.map(Into::into),
        }
    }
}

/// Type-safe representation of the `union libvlc_media_track_data` payload.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LibvlcMediaTrackData {
    /// No type-specific payload (`libvlc_track_unknown`).
    #[default]
    None,
    /// Audio track payload (`libvlc_track_audio`).
    Audio(LibvlcAudioTrack),
    /// Video track payload (`libvlc_track_video`).
    Video(LibvlcVideoTrack),
    /// Subtitle track payload (`libvlc_track_text`).
    Subtitle(LibvlcSubtitleTrack),
}

impl LibvlcMediaTrackData {
    /// Return the corresponding [`LibvlcTrackType`] for this payload variant.
    pub const fn track_type(&self) -> LibvlcTrackType {
        match self {
            Self::None => LibvlcTrackType::Unknown,
            Self::Audio(_) => LibvlcTrackType::Audio,
            Self::Video(_) => LibvlcTrackType::Video,
            Self::Subtitle(_) => LibvlcTrackType::Text,
        }
    }
}

/// Abstract representation of a media track (`libvlc_media_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcMediaTrack {
    /// Codec FourCC (`i_codec`).
    pub codec: VlcFourcc,
    /// Original stream FourCC (`i_original_fourcc`).
    pub original_fourcc: VlcFourcc,
    /// Legacy integer track identifier (`i_id`, deprecated: prefer `str_id`).
    pub id: i32,
    /// Track category (`i_type`).
    pub track_type: LibvlcTrackType,
    /// Codec-specific profile (`i_profile`).
    pub profile: i32,
    /// Codec-specific level (`i_level`).
    pub level: i32,
    /// Type-specific track payload (`u`).
    pub data: LibvlcMediaTrackData,
    /// Bitrate in bits per second (`i_bitrate`).
    pub bitrate: u32,
    /// Track language tag (`psz_language`).
    pub language: Option<String>,
    /// Human-readable track description (`psz_description`).
    pub description: Option<String>,
    /// String identifier usable across LibVLC runs (`psz_id`).
    pub str_id: Option<String>,
    /// Whether `str_id` is certified stable across playback instances (`id_stable`).
    pub id_stable: bool,
    /// Track display name, valid when fetched from a media player (`psz_name`).
    pub name: Option<String>,
    /// Whether the track is selected, valid when fetched from a media player (`selected`).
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

impl LibvlcMediaTrack {
    /// Construct a new [`LibvlcMediaTrack`] whose `track_type` matches `data`.
    pub fn with_data(codec: VlcFourcc, data: LibvlcMediaTrackData) -> Self {
        let track_type = data.track_type();
        Self {
            codec,
            original_fourcc: codec,
            track_type,
            data,
            ..Self::default()
        }
    }

    /// Construct an audio track.
    pub fn new_audio(codec: VlcFourcc, audio: LibvlcAudioTrack) -> Self {
        Self::with_data(codec, LibvlcMediaTrackData::Audio(audio))
    }

    /// Construct a video track.
    pub fn new_video(codec: VlcFourcc, video: LibvlcVideoTrack) -> Self {
        Self::with_data(codec, LibvlcMediaTrackData::Video(video))
    }

    /// Construct a subtitle/text track.
    pub fn new_subtitle(codec: VlcFourcc, subtitle: LibvlcSubtitleTrack) -> Self {
        Self::with_data(codec, LibvlcMediaTrackData::Subtitle(subtitle))
    }

    /// Borrow the audio payload if this is an audio track with consistent payload.
    pub fn audio(&self) -> Option<&LibvlcAudioTrack> {
        match (&self.track_type, &self.data) {
            (LibvlcTrackType::Audio, LibvlcMediaTrackData::Audio(a)) => Some(a),
            _ => None,
        }
    }

    /// Borrow the video payload if this is a video track with consistent payload.
    pub fn video(&self) -> Option<&LibvlcVideoTrack> {
        match (&self.track_type, &self.data) {
            (LibvlcTrackType::Video, LibvlcMediaTrackData::Video(v)) => Some(v),
            _ => None,
        }
    }

    /// Borrow the subtitle payload if this is a text track with consistent payload.
    pub fn subtitle(&self) -> Option<&LibvlcSubtitleTrack> {
        match (&self.track_type, &self.data) {
            (LibvlcTrackType::Text, LibvlcMediaTrackData::Subtitle(s)) => Some(s),
            _ => None,
        }
    }
}

/// Reference-counted handle to a [`LibvlcMediaTrack`].
///
/// Mirrors the atomic reference count inside `libvlc_media_trackpriv_t` so a
/// track held via [`libvlc_media_track_retain`] can safely outlive its
/// [`LibvlcMediaTracklist`].
pub type LibvlcMediaTrackRef = Arc<LibvlcMediaTrack>;

/// List of media tracks (`libvlc_media_tracklist_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibvlcMediaTracklist {
    tracks: Vec<LibvlcMediaTrackRef>,
}

impl LibvlcMediaTracklist {
    /// Create an empty tracklist.
    pub fn new() -> Self {
        Self { tracks: Vec::new() }
    }

    /// Create a tracklist from pre-built reference-counted track handles.
    pub fn from_refs(tracks: Vec<LibvlcMediaTrackRef>) -> Self {
        Self { tracks }
    }

    /// Create a tracklist from owned [`LibvlcMediaTrack`] values.
    pub fn from_tracks(tracks: impl IntoIterator<Item = LibvlcMediaTrack>) -> Self {
        Self {
            tracks: tracks.into_iter().map(Arc::new).collect(),
        }
    }

    /// Append a track handle to the list.
    pub fn push(&mut self, track: LibvlcMediaTrackRef) {
        self.tracks.push(track);
    }

    /// Number of tracks in the list.
    pub fn count(&self) -> usize {
        self.tracks.len()
    }

    /// Returns `true` if the tracklist contains no tracks.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Get a borrowed reference to the track at `index`, if in bounds.
    pub fn at(&self, index: usize) -> Option<&LibvlcMediaTrack> {
        self.tracks.get(index).map(Arc::as_ref)
    }

    /// Retain and return a reference-counted handle to the track at `index`.
    pub fn retain_at(&self, index: usize) -> Option<LibvlcMediaTrackRef> {
        self.tracks.get(index).map(Arc::clone)
    }

    /// Iterate over all tracks in the list.
    pub fn iter(&self) -> impl Iterator<Item = &LibvlcMediaTrack> {
        self.tracks.iter().map(Arc::as_ref)
    }
}

/// Get the number of tracks in a tracklist (`libvlc_media_tracklist_count`).
pub fn libvlc_media_tracklist_count(list: &LibvlcMediaTracklist) -> usize {
    list.count()
}

/// Get a track at a specific index (`libvlc_media_tracklist_at`).
///
/// Unlike the C API (where an out-of-range index is undefined behavior), this
/// pure-Rust port returns `Err(VlcError::InvalidArg(_))` if `index >= count`.
pub fn libvlc_media_tracklist_at(
    list: &LibvlcMediaTracklist,
    index: usize,
) -> VlcResult<&LibvlcMediaTrack> {
    list.at(index).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "tracklist index {index} out of bounds (count = {})",
            list.count()
        ))
    })
}

/// Release a tracklist (`libvlc_media_tracklist_delete`).
///
/// Any tracks individually retained via [`libvlc_media_track_retain`] remain
/// alive until their own handles are released.
pub fn libvlc_media_tracklist_delete(list: LibvlcMediaTracklist) {
    drop(list);
}

/// Hold a single track reference (`libvlc_media_track_retain`).
///
/// The returned handle keeps the track alive independently of its parent
/// [`LibvlcMediaTracklist`] until passed to [`libvlc_media_track_release`] or
/// dropped.
pub fn libvlc_media_track_retain(track: &LibvlcMediaTrackRef) -> LibvlcMediaTrackRef {
    Arc::clone(track)
}

/// Release a single track reference (`libvlc_media_track_release`).
pub fn libvlc_media_track_release(track: LibvlcMediaTrackRef) {
    drop(track);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_type_and_video_enum_conversions() {
        assert_eq!(LibvlcTrackType::Unknown.as_raw(), -1);
        assert_eq!(LibvlcTrackType::Audio.as_raw(), 0);
        assert_eq!(LibvlcTrackType::Video.as_raw(), 1);
        assert_eq!(LibvlcTrackType::Text.as_raw(), 2);

        assert_eq!(LibvlcTrackType::from_raw(2), Some(LibvlcTrackType::Text));
        assert!(LibvlcTrackType::try_from(99).is_err());

        assert_eq!(
            LibvlcTrackType::from_es_category(EsCategory::Spu),
            LibvlcTrackType::Text
        );
        assert_eq!(
            LibvlcTrackType::from_es_category(EsCategory::Data),
            LibvlcTrackType::Unknown
        );
        assert_eq!(LibvlcTrackType::Video.to_es_category(), EsCategory::Video);

        assert_eq!(
            LibvlcVideoProjection::from_raw(0x100),
            Some(LibvlcVideoProjection::CubemapLayoutStandard)
        );
        assert!(LibvlcVideoOrient::try_from(8).is_err());
        assert_eq!(
            LibvlcVideoMultiview::try_from(6),
            Ok(LibvlcVideoMultiview::StereoCheckerboard)
        );
    }

    #[test]
    fn video_viewpoint_defaults_and_range_validation() {
        let default_pose = LibvlcVideoViewpoint::new();
        assert_eq!(default_pose.field_of_view, 80.0);
        assert!(default_pose.is_valid());

        let boundary_pose = LibvlcVideoViewpoint::with_angles(180.0, 90.0, 180.0, 120.0);
        assert!(boundary_pose.is_valid());

        // Exclusive lower bounds: -180 for yaw/roll, -90 for pitch, 0 and 180 for FOV.
        assert!(!LibvlcVideoViewpoint::with_angles(-180.0, 0.0, 0.0, 80.0).is_valid());
        assert!(!LibvlcVideoViewpoint::with_angles(0.0, -90.0, 0.0, 80.0).is_valid());
        assert!(!LibvlcVideoViewpoint::with_angles(0.0, 0.0, 0.0, 0.0).is_valid());
        assert!(!LibvlcVideoViewpoint::with_angles(0.0, 0.0, 0.0, 180.0).is_valid());
        assert!(!LibvlcVideoViewpoint::with_angles(f32::NAN, 0.0, 0.0, 80.0).is_valid());
    }

    #[test]
    fn tracklist_lifecycle_retain_and_bounds_check() {
        let audio = LibvlcMediaTrack::new_audio(
            VlcFourcc::from_bytes(*b"mp4a"),
            LibvlcAudioTrack::new(2, 48_000),
        );
        let video = LibvlcMediaTrack::new_video(
            VlcFourcc::from_bytes(*b"h264"),
            LibvlcVideoTrack {
                width: 1920,
                height: 1080,
                sar_num: 1,
                sar_den: 1,
                frame_rate_num: 60_000,
                frame_rate_den: 1001,
                ..LibvlcVideoTrack::default()
            },
        );
        let sub = LibvlcMediaTrack::new_subtitle(
            VlcFourcc::from_bytes(*b"subt"),
            LibvlcSubtitleTrack::new(Some("UTF-8")),
        );

        let list = LibvlcMediaTracklist::from_tracks([audio, video, sub]);
        assert_eq!(libvlc_media_tracklist_count(&list), 3);

        let v_track = libvlc_media_tracklist_at(&list, 1).expect("video track at index 1");
        assert_eq!(v_track.video().expect("video payload").width, 1920);
        assert_eq!(v_track.video().expect("video payload").sar(), VlcRational::new(1, 1));
        assert!(v_track.audio().is_none());

        assert!(libvlc_media_tracklist_at(&list, 3).is_err());

        // Retain track 0 so it outlives the deleted tracklist.
        let retained_ref = list.retain_at(0).expect("retain audio track");
        let retained_clone = libvlc_media_track_retain(&retained_ref);
        libvlc_media_tracklist_delete(list);

        assert_eq!(retained_clone.codec, VlcFourcc::from_bytes(*b"mp4a"));
        assert_eq!(retained_clone.audio().expect("audio payload").rate, 48_000);
        libvlc_media_track_release(retained_clone);
        libvlc_media_track_release(retained_ref);
    }
}
